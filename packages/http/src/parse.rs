use crate::ascii;
use crate::headers::Headers;
use crate::method::Method;
use crate::request::Request;
use crate::url::{parse_query, percent_decode};

/// The sizes that the parser accepts.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// The request line and headers together, in bytes.
    pub max_head_bytes: usize,
    pub max_body_bytes: usize,
    pub max_headers: usize,
}

impl Limits {
    /// 16 KiB of headers, a 1 MiB body and 100 header fields.
    pub fn new() -> Limits {
        Limits { max_head_bytes: 16 * 1024, max_body_bytes: 1024 * 1024, max_headers: 100 }
    }
}

impl Default for Limits {
    fn default() -> Limits {
        Limits::new()
    }
}

/// What the buffer holds so far.
#[derive(Debug)]
pub enum Parse {
    /// A whole request, and how many bytes of the buffer it used.
    Complete { request: Request, consumed: usize },
    /// The request isn't all here yet, so read more and parse again.
    Partial,
}

/// Why a request was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParseError {
    BadRequest(&'static str),
    HeadTooLarge,
    BodyTooLarge,
    UnsupportedVersion,
    NotImplemented(&'static str),
}

impl ParseError {
    /// The status code to answer with.
    pub fn status(&self) -> u16 {
        match self {
            ParseError::BadRequest(_) => 400,
            ParseError::HeadTooLarge => 431,
            ParseError::BodyTooLarge => 413,
            ParseError::UnsupportedVersion => 505,
            ParseError::NotImplemented(_) => 501,
        }
    }

    pub fn message(&self) -> &'static str {
        match self {
            ParseError::BadRequest(why) => why,
            ParseError::HeadTooLarge => "request headers are too large",
            ParseError::BodyTooLarge => "request body is too large",
            ParseError::UnsupportedVersion => "only HTTP/1.0 and HTTP/1.1 are supported",
            ParseError::NotImplemented(why) => why,
        }
    }
}

fn parse_length(value: &[u8]) -> Option<usize> {
    if value.is_empty() || value.len() > 18 {
        return None;
    }
    let mut total: usize = 0;
    let mut i = 0;
    while i < value.len() {
        let byte = value[i];
        if byte < b'0' || byte > b'9' {
            return None;
        }
        total = total * 10 + (byte - b'0') as usize;
        i += 1;
    }
    Some(total)
}

fn has_control_or_space(bytes: &[u8]) -> bool {
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] <= 0x20 || bytes[i] >= 0x7f {
            return true;
        }
        i += 1;
    }
    false
}

/// Splits `GET /path HTTP/1.1` at its two single spaces.
fn split_request_line(line: &[u8]) -> Option<(&[u8], &[u8], &[u8])> {
    let first = match ascii::find(line, " ".as_bytes(), 0) {
        Some(at) => at,
        None => return None,
    };
    let second = match ascii::find(line, " ".as_bytes(), first + 1) {
        Some(at) => at,
        None => return None,
    };
    Some((&line[..first], &line[first + 1..second], &line[second + 1..]))
}

fn parse_version(version: &[u8]) -> Result<u8, ParseError> {
    if ascii::eq(version, "HTTP/1.1".as_bytes()) {
        Ok(1)
    } else if ascii::eq(version, "HTTP/1.0".as_bytes()) {
        Ok(0)
    } else if version.len() == 8
        && ascii::eq(&version[..5], "HTTP/".as_bytes())
        && !has_control_or_space(version)
    {
        Err(ParseError::UnsupportedVersion)
    } else {
        Err(ParseError::BadRequest("malformed request line"))
    }
}

fn parse_header_line(line: &[u8]) -> Result<(String, String), ParseError> {
    if line[0] == b' ' || line[0] == b'\t' {
        return Err(ParseError::BadRequest("folded header lines are not allowed"));
    }
    let colon = match ascii::find(line, ":".as_bytes(), 0) {
        Some(at) => at,
        None => return Err(ParseError::BadRequest("header line has no colon")),
    };
    let name = &line[..colon];
    if !ascii::is_token(name) {
        return Err(ParseError::BadRequest("invalid header name"));
    }
    let value = ascii::trim(&line[colon + 1..]);
    if !ascii::is_field_value(value) {
        return Err(ParseError::BadRequest("invalid header value"));
    }
    // Both are ASCII by the checks above, so these conversions can't fail.
    let name = match String::from_utf8(name.to_vec()) {
        Ok(text) => text,
        Err(_) => return Err(ParseError::BadRequest("invalid header name")),
    };
    let value = match String::from_utf8(value.to_vec()) {
        Ok(text) => text,
        Err(_) => return Err(ParseError::BadRequest("invalid header value")),
    };
    Ok((name, value))
}

/// The declared body length. Several `Content-Length` fields have to agree.
fn body_length(headers: &Headers) -> Result<usize, ParseError> {
    let entries = headers.entries();
    let mut length: Option<usize> = None;
    let mut i = 0;
    while i < entries.len() {
        if ascii::eq_ignore_case(entries[i].0.as_bytes(), "content-length".as_bytes()) {
            let value = match parse_length(entries[i].1.as_bytes()) {
                Some(value) => value,
                None => return Err(ParseError::BadRequest("invalid Content-Length")),
            };
            match length {
                Some(earlier) => {
                    if earlier != value {
                        return Err(ParseError::BadRequest("conflicting Content-Length"));
                    }
                }
                None => length = Some(value),
            }
        }
        i += 1;
    }
    match length {
        Some(value) => Ok(value),
        None => Ok(0),
    }
}

/// Parses one request from the start of `buffer`.
///
/// Call it again with more bytes after `Parse::Partial`. Bytes after the
/// request, such as a pipelined one, are left alone, and `consumed` says where
/// they start.
///
/// The parser is strict where leniency has caused request smuggling: it refuses
/// `Transfer-Encoding`, conflicting lengths, folded headers, bare line feeds in
/// the head and whitespace before a header's colon.
pub fn parse_request(buffer: &[u8], limits: &Limits) -> Result<Parse, ParseError> {
    let head_end = match ascii::find(buffer, "\r\n\r\n".as_bytes(), 0) {
        Some(at) => at,
        None => {
            if buffer.len() > limits.max_head_bytes {
                return Err(ParseError::HeadTooLarge);
            }
            return Ok(Parse::Partial);
        }
    };
    if head_end > limits.max_head_bytes {
        return Err(ParseError::HeadTooLarge);
    }
    let head = &buffer[..head_end];
    let body_start = head_end + 4;

    let mut line_start = 0;
    let mut is_first = true;
    let mut method = Method::Get;
    let mut target = String::new();
    let mut version_minor = 1;
    let mut headers = Headers::new();

    while line_start <= head.len() {
        let line_end = match ascii::find(head, "\r\n".as_bytes(), line_start) {
            Some(at) => at,
            None => head.len(),
        };
        let line = &head[line_start..line_end];
        if ascii::find(line, "\n".as_bytes(), 0).is_some() {
            return Err(ParseError::BadRequest("bare line feed in the request head"));
        }
        if is_first {
            let (method_token, target_bytes, version) = match split_request_line(line) {
                Some(parts) => parts,
                None => return Err(ParseError::BadRequest("malformed request line")),
            };
            version_minor = parse_version(version)?;
            if !ascii::is_token(method_token) {
                return Err(ParseError::BadRequest("malformed request line"));
            }
            method = match Method::from_bytes(method_token) {
                Some(method) => method,
                None => return Err(ParseError::NotImplemented("unsupported method")),
            };
            if target_bytes.is_empty() || has_control_or_space(target_bytes) {
                return Err(ParseError::BadRequest("invalid request target"));
            }
            target = match String::from_utf8(target_bytes.to_vec()) {
                Ok(text) => text,
                Err(_) => return Err(ParseError::BadRequest("invalid request target")),
            };
            is_first = false;
        } else {
            if line.is_empty() {
                return Err(ParseError::BadRequest("empty header line"));
            }
            if headers.len() >= limits.max_headers {
                return Err(ParseError::HeadTooLarge);
            }
            let (name, value) = parse_header_line(line)?;
            headers.append(name.as_str(), value.as_str());
        }
        line_start = line_end + 2;
    }

    if headers.contains("transfer-encoding") {
        return Err(ParseError::NotImplemented("Transfer-Encoding is not supported"));
    }
    if version_minor >= 1 && !headers.contains("host") {
        return Err(ParseError::BadRequest("missing Host header"));
    }

    let length = body_length(&headers)?;
    if length > limits.max_body_bytes {
        return Err(ParseError::BodyTooLarge);
    }
    if buffer.len() - body_start < length {
        return Ok(Parse::Partial);
    }
    let body = buffer[body_start..body_start + length].to_vec();

    let target_bytes = target.as_bytes();
    let is_asterisk = method == Method::Options && ascii::eq(target_bytes, "*".as_bytes());
    if target_bytes[0] != b'/' && !is_asterisk {
        return Err(ParseError::BadRequest("request target must start with a slash"));
    }
    let query_start = match ascii::find(target_bytes, "?".as_bytes(), 0) {
        Some(at) => at,
        None => target_bytes.len(),
    };
    let path = match String::from_utf8(percent_decode(&target_bytes[..query_start], false)) {
        Ok(text) => text,
        Err(_) => return Err(ParseError::BadRequest("request path is not UTF-8")),
    };
    if ascii::find(path.as_bytes(), &[0u8], 0).is_some() {
        return Err(ParseError::BadRequest("request path has a NUL byte"));
    }
    let query_pairs = if query_start < target_bytes.len() {
        parse_query(&target.as_str()[query_start + 1..])
    } else {
        Vec::new()
    };

    let request = Request {
        method,
        target,
        path,
        query_pairs,
        version_minor,
        headers,
        body,
        params: Vec::new(),
    };
    Ok(Parse::Complete { request, consumed: body_start + length })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn complete(text: &str) -> (Request, usize) {
        match parse_request(text.as_bytes(), &Limits::new()) {
            Ok(Parse::Complete { request, consumed }) => (request, consumed),
            other => panic!("expected a complete request, got {:?}", other),
        }
    }

    fn error(text: &str) -> ParseError {
        match parse_request(text.as_bytes(), &Limits::new()) {
            Err(error) => error,
            other => panic!("expected an error, got {:?}", other),
        }
    }

    fn is_partial(text: &str) -> bool {
        match parse_request(text.as_bytes(), &Limits::new()) {
            Ok(Parse::Partial) => true,
            _ => false,
        }
    }

    #[test]
    fn parses_a_get() {
        let text = "GET /users/7?full=1&q=a+b HTTP/1.1\r\nHost: x\r\nX-Trace:  abc \r\n\r\n";
        let (request, consumed) = complete(text);
        assert_eq!(request.method, Method::Get);
        assert_eq!(request.path.as_str(), "/users/7");
        assert_eq!(request.target.as_str(), "/users/7?full=1&q=a+b");
        assert_eq!(request.query("full"), Some("1"));
        assert_eq!(request.query("q"), Some("a b"));
        assert_eq!(request.header("x-trace"), Some("abc"));
        assert_eq!(request.header("HOST"), Some("x"));
        assert!(request.keep_alive());
        assert_eq!(consumed, text.len());
    }

    #[test]
    fn parses_a_body_and_leaves_the_next_request() {
        let first = "POST /echo HTTP/1.1\r\nHost: x\r\nContent-Length: 5\r\n\r\nhello";
        let both = format!("{}GET / HTTP/1.1\r\nHost: x\r\n\r\n", first);
        let (request, consumed) = complete(both.as_str());
        assert_eq!(request.method, Method::Post);
        assert_eq!(request.text(), Some("hello"));
        assert_eq!(consumed, first.len());
        let (next, _) = complete(&both.as_str()[consumed..]);
        assert_eq!(next.path.as_str(), "/");
    }

    #[test]
    fn waits_for_more_bytes() {
        assert!(is_partial(""));
        assert!(is_partial("GET / HT"));
        assert!(is_partial("GET / HTTP/1.1\r\nHost: x\r\n"));
        assert!(is_partial("POST / HTTP/1.1\r\nHost: x\r\nContent-Length: 5\r\n\r\nhel"));
    }

    #[test]
    fn decodes_the_path() {
        let (request, _) = complete("GET /caf%C3%A9/a%20b HTTP/1.1\r\nHost: x\r\n\r\n");
        assert_eq!(request.path.as_str(), "/café/a b");
    }

    #[test]
    fn http_10_needs_no_host_and_closes() {
        let (request, _) = complete("GET / HTTP/1.0\r\n\r\n");
        assert_eq!(request.version_minor, 0);
        assert!(!request.keep_alive());
        let (request, _) = complete("GET / HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n");
        assert!(!request.keep_alive());
    }

    #[test]
    fn refuses_bad_request_lines() {
        assert_eq!(error("GET /\r\n\r\n").status(), 400);
        assert_eq!(error("GET  / HTTP/1.1\r\nHost: x\r\n\r\n").status(), 400);
        assert_eq!(error("GET / HTTP/1.1 extra\r\nHost: x\r\n\r\n").status(), 400);
        assert_eq!(error("GET relative HTTP/1.1\r\nHost: x\r\n\r\n").status(), 400);
        assert_eq!(error("GET http://x/ HTTP/1.1\r\nHost: x\r\n\r\n").status(), 400);
        assert_eq!(error("GET / HTTP/2.0\r\nHost: x\r\n\r\n").status(), 505);
        assert_eq!(error("BREW / HTTP/1.1\r\nHost: x\r\n\r\n").status(), 501);
        assert_eq!(error("get / HTTP/1.1\r\nHost: x\r\n\r\n").status(), 501);
        assert_eq!(error("GET /%ff HTTP/1.1\r\nHost: x\r\n\r\n").status(), 400);
        assert_eq!(error("GET /a%00b HTTP/1.1\r\nHost: x\r\n\r\n").status(), 400);
    }

    #[test]
    fn refuses_bad_headers() {
        assert_eq!(error("GET / HTTP/1.1\r\n\r\n").status(), 400);
        assert_eq!(error("GET / HTTP/1.1\r\nHost : x\r\n\r\n").status(), 400);
        assert_eq!(error("GET / HTTP/1.1\r\nHost: x\r\n folded\r\n\r\n").status(), 400);
        assert_eq!(error("GET / HTTP/1.1\r\nHost: x\r\nNoColon\r\n\r\n").status(), 400);
        assert_eq!(error("GET / HTTP/1.1\r\nHost: x\nX: y\r\n\r\n").status(), 400);
        assert_eq!(error("GET / HTTP/1.1\r\nHost: x\r\nX: a\u{1}b\r\n\r\n").status(), 400);
    }

    #[test]
    fn refuses_smuggling_shapes() {
        let chunked = "POST / HTTP/1.1\r\nHost: x\r\nTransfer-Encoding: chunked\r\n\r\n";
        assert_eq!(error(chunked).status(), 501);
        let conflicting =
            "POST / HTTP/1.1\r\nHost: x\r\nContent-Length: 1\r\nContent-Length: 2\r\n\r\nab";
        assert_eq!(error(conflicting).status(), 400);
        assert_eq!(error("POST / HTTP/1.1\r\nHost: x\r\nContent-Length: +1\r\n\r\na").status(), 400);
        assert_eq!(error("POST / HTTP/1.1\r\nHost: x\r\nContent-Length: 1,1\r\n\r\na").status(), 400);
        let agreeing = "POST / HTTP/1.1\r\nHost: x\r\nContent-Length: 2\r\nContent-Length: 2\r\n\r\nab";
        assert_eq!(complete(agreeing).0.text(), Some("ab"));
    }

    #[test]
    fn enforces_limits() {
        let limits = Limits { max_head_bytes: 64, max_body_bytes: 4, max_headers: 2 };
        let long = format!("GET /{} HTTP/1.1\r\nHost: x\r\n\r\n", "a".repeat(100));
        assert_eq!(parse_request(long.as_bytes(), &limits).unwrap_err(), ParseError::HeadTooLarge);
        let endless = "a".repeat(100);
        assert_eq!(parse_request(endless.as_bytes(), &limits).unwrap_err(), ParseError::HeadTooLarge);
        let big = "POST / HTTP/1.1\r\nHost: x\r\nContent-Length: 5\r\n\r\n";
        assert_eq!(parse_request(big.as_bytes(), &limits).unwrap_err(), ParseError::BodyTooLarge);
        let many = "GET / HTTP/1.1\r\nHost: x\r\nA: 1\r\nB: 2\r\n\r\n";
        assert_eq!(parse_request(many.as_bytes(), &limits).unwrap_err(), ParseError::HeadTooLarge);
    }

    #[test]
    fn accepts_the_asterisk_for_options() {
        let (request, _) = complete("OPTIONS * HTTP/1.1\r\nHost: x\r\n\r\n");
        assert_eq!(request.path.as_str(), "*");
    }
}
