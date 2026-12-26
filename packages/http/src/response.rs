use crate::ascii;
use crate::headers::Headers;
use crate::status::reason_phrase;

/// A response under construction. Handlers fill it in and the server writes it.
#[derive(Clone, Debug)]
pub struct Response {
    status: u16,
    headers: Headers,
    body: Vec<u8>,
}

impl Response {
    /// An empty `200 OK`.
    pub fn new() -> Response {
        Response { status: 200, headers: Headers::new(), body: Vec::new() }
    }

    /// A plain text response with this status, for errors and quick answers.
    pub fn text(status: u16, body: &str) -> Response {
        let mut response = Response::new();
        response.status(status).send(body);
        response
    }

    /// Sets the status code. It returns the response so calls can chain.
    pub fn status(&mut self, code: u16) -> &mut Response {
        self.status = code;
        self
    }

    /// Sets a header, replacing any earlier value.
    pub fn set(&mut self, name: &str, value: &str) -> &mut Response {
        self.headers.set(name, value);
        self
    }

    /// Adds a header and keeps earlier values, as `Set-Cookie` needs.
    pub fn append(&mut self, name: &str, value: &str) -> &mut Response {
        self.headers.append(name, value);
        self
    }

    fn default_type(&mut self, value: &str) {
        if !self.headers.contains("content-type") {
            self.headers.set("Content-Type", value);
        }
    }

    /// Sends text. The content type defaults to `text/plain`.
    pub fn send(&mut self, body: &str) -> &mut Response {
        self.default_type("text/plain; charset=utf-8");
        self.body = body.as_bytes().to_vec();
        self
    }

    /// Sends HTML.
    pub fn html(&mut self, body: &str) -> &mut Response {
        self.headers.set("Content-Type", "text/html; charset=utf-8");
        self.body = body.as_bytes().to_vec();
        self
    }

    /// Sends text that is already JSON.
    pub fn json_text(&mut self, body: &str) -> &mut Response {
        self.headers.set("Content-Type", "application/json");
        self.body = body.as_bytes().to_vec();
        self
    }

    /// Sends bytes. The content type defaults to `application/octet-stream`.
    pub fn send_bytes(&mut self, body: Vec<u8>) -> &mut Response {
        self.default_type("application/octet-stream");
        self.body = body;
        self
    }

    /// Redirects with `302 Found`.
    pub fn redirect(&mut self, location: &str) -> &mut Response {
        self.status = 302;
        self.headers.set("Location", location);
        self.body = Vec::new();
        self
    }

    pub fn status_code(&self) -> u16 {
        self.status
    }

    pub fn headers(&self) -> &Headers {
        &self.headers
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name)
    }

    pub fn body(&self) -> &[u8] {
        self.body.as_slice()
    }

    fn allows_body(&self) -> bool {
        !(self.status < 200 || self.status == 204 || self.status == 304)
    }

    /// Appends the response's bytes to `out`.
    ///
    /// `Content-Length` and `Connection` are always computed here, so values
    /// that a handler set for them are ignored. A header whose name isn't a
    /// token, or whose value has a control byte, is dropped, so a handler can't
    /// be tricked into splitting the response. With `head_only`, the body is
    /// left out but its length is still declared.
    pub fn write_to(&self, out: &mut Vec<u8>, head_only: bool, keep_alive: bool) {
        out.extend_from_slice("HTTP/1.1 ".as_bytes());
        ascii::push_decimal(out, self.status as usize);
        out.push(b' ');
        out.extend_from_slice(reason_phrase(self.status).as_bytes());
        out.extend_from_slice("\r\n".as_bytes());

        let entries = self.headers.entries();
        let mut i = 0;
        while i < entries.len() {
            let name = entries[i].0.as_bytes();
            let value = entries[i].1.as_bytes();
            let is_computed = ascii::eq_ignore_case(name, "content-length".as_bytes())
                || ascii::eq_ignore_case(name, "connection".as_bytes())
                || ascii::eq_ignore_case(name, "transfer-encoding".as_bytes());
            if !is_computed && ascii::is_token(name) && ascii::is_field_value(value) {
                out.extend_from_slice(name);
                out.extend_from_slice(": ".as_bytes());
                out.extend_from_slice(value);
                out.extend_from_slice("\r\n".as_bytes());
            }
            i += 1;
        }

        if self.allows_body() {
            out.extend_from_slice("Content-Length: ".as_bytes());
            ascii::push_decimal(out, self.body.len());
            out.extend_from_slice("\r\n".as_bytes());
        }
        if keep_alive {
            out.extend_from_slice("Connection: keep-alive\r\n\r\n".as_bytes());
        } else {
            out.extend_from_slice("Connection: close\r\n\r\n".as_bytes());
        }
        if self.allows_body() && !head_only {
            out.extend_from_slice(self.body.as_slice());
        }
    }

    /// The response's bytes, for a connection that stays open.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        self.write_to(&mut out, false, true);
        out
    }
}

impl Default for Response {
    fn default() -> Response {
        Response::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text_of(response: &Response, head_only: bool, keep_alive: bool) -> String {
        let mut out = Vec::new();
        response.write_to(&mut out, head_only, keep_alive);
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn writes_a_text_response() {
        let mut response = Response::new();
        response.status(201).send("hola");
        assert_eq!(
            text_of(&response, false, true),
            "HTTP/1.1 201 Created\r\nContent-Type: text/plain; charset=utf-8\r\n\
             Content-Length: 4\r\nConnection: keep-alive\r\n\r\nhola"
        );
    }

    #[test]
    fn head_keeps_the_length() {
        let mut response = Response::new();
        response.send("hola");
        let text = text_of(&response, true, false);
        assert!(text.contains("Content-Length: 4\r\n"));
        assert!(text.ends_with("Connection: close\r\n\r\n"));
    }

    #[test]
    fn drops_unsafe_headers() {
        let mut response = Response::new();
        response.set("X-Ok", "fine");
        response.set("X-Split", "a\r\nSet-Cookie: stolen=1");
        response.set("Bad Name", "x");
        response.set("Content-Length", "999");
        let text = text_of(&response, false, false);
        assert!(text.contains("X-Ok: fine\r\n"));
        assert!(!text.contains("stolen"));
        assert!(!text.contains("Bad Name"));
        assert!(!text.contains("999"));
        assert!(text.contains("Content-Length: 0\r\n"));
    }

    #[test]
    fn no_body_for_204() {
        let mut response = Response::new();
        response.status(204).send("ignored");
        let text = text_of(&response, false, true);
        assert!(!text.contains("Content-Length"));
        assert!(text.ends_with("\r\n\r\n"));
    }

    #[test]
    fn redirects() {
        let mut response = Response::new();
        response.redirect("/login");
        assert_eq!(response.status_code(), 302);
        assert_eq!(response.header("location"), Some("/login"));
    }
}
