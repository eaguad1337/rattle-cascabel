//! HTTP/1.1 types, request parser and response writer for Cascabel.
//!
//! This crate does no input or output. It turns bytes into a [`Request`] and a
//! [`Response`] into bytes, which keeps it easy to test and, later, to specify
//! with Rattle contracts.

mod ascii;
mod headers;
mod method;
mod parse;
mod request;
mod response;
mod status;
mod url;

pub use headers::Headers;
pub use method::Method;
pub use parse::{parse_request, Limits, Parse, ParseError};
pub use request::Request;
pub use response::Response;
pub use status::reason_phrase;
pub use url::{parse_query, percent_decode};
