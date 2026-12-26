use crate::ascii;

/// The request methods that Cascabel routes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Get,
    Head,
    Post,
    Put,
    Patch,
    Delete,
    Options,
}

impl Method {
    /// Methods are case-sensitive, so `get` is not `GET`.
    pub fn from_bytes(token: &[u8]) -> Option<Method> {
        let all = [
            Method::Get,
            Method::Head,
            Method::Post,
            Method::Put,
            Method::Patch,
            Method::Delete,
            Method::Options,
        ];
        let mut i = 0;
        while i < all.len() {
            if ascii::eq(token, all[i].as_str().as_bytes()) {
                return Some(all[i]);
            }
            i += 1;
        }
        None
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Method::Get => "GET",
            Method::Head => "HEAD",
            Method::Post => "POST",
            Method::Put => "PUT",
            Method::Patch => "PATCH",
            Method::Delete => "DELETE",
            Method::Options => "OPTIONS",
        }
    }
}
