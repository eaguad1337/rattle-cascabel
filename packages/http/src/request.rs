use crate::ascii;
use crate::headers::Headers;
use crate::method::Method;

/// A parsed request.
#[derive(Clone, Debug)]
pub struct Request {
    pub method: Method,
    /// The request target as it was sent, such as `/users/7?full=1`.
    pub target: String,
    /// The decoded path, without the query.
    pub path: String,
    /// The decoded query pairs, in order.
    pub query_pairs: Vec<(String, String)>,
    /// 0 for HTTP/1.0 and 1 for HTTP/1.1.
    pub version_minor: u8,
    pub headers: Headers,
    pub body: Vec<u8>,
    /// The route's parameters, which the router fills in.
    pub params: Vec<(String, String)>,
}

fn lookup<'a>(pairs: &'a [(String, String)], name: &str) -> Option<&'a str> {
    let mut i = 0;
    while i < pairs.len() {
        if pairs[i].0.as_str() == name {
            return Some(pairs[i].1.as_str());
        }
        i += 1;
    }
    None
}

impl Request {
    /// A request with no headers or body, mostly for tests.
    pub fn new(method: Method, path: &str) -> Request {
        Request {
            method,
            target: String::from(path),
            path: String::from(path),
            query_pairs: Vec::new(),
            version_minor: 1,
            headers: Headers::new(),
            body: Vec::new(),
            params: Vec::new(),
        }
    }

    /// A header's first value. Names are case-insensitive.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name)
    }

    /// A route parameter, such as `id` for the route `/users/:id`.
    pub fn param(&self, name: &str) -> Option<&str> {
        lookup(self.params.as_slice(), name)
    }

    /// The first value of a query key.
    pub fn query(&self, name: &str) -> Option<&str> {
        lookup(self.query_pairs.as_slice(), name)
    }

    /// The body as text, if it is UTF-8.
    pub fn text(&self) -> Option<&str> {
        match std::str::from_utf8(self.body.as_slice()) {
            Ok(text) => Some(text),
            Err(_) => None,
        }
    }

    /// Whether the client wants the connection kept open after this request.
    pub fn keep_alive(&self) -> bool {
        match self.headers.get("connection") {
            Some(value) => {
                if ascii::eq_ignore_case(value.as_bytes(), "close".as_bytes()) {
                    false
                } else if ascii::eq_ignore_case(value.as_bytes(), "keep-alive".as_bytes()) {
                    true
                } else {
                    self.version_minor >= 1
                }
            }
            None => self.version_minor >= 1,
        }
    }
}
