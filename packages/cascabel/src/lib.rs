//! Cascabel, a minimal web framework for the Rattle programming language, in
//! the style of Express.
//!
//! ```
//! use cascabel::{App, Request, Response};
//!
//! let mut app = App::new();
//! app.get("/hello/:name", |request: &Request, response: &mut Response| {
//!     let name = request.param("name").unwrap_or("world");
//!     response.send(format!("Hello, {}!", name).as_str());
//! });
//! // app.listen("127.0.0.1:3000").unwrap();
//! ```

mod app;
mod json_support;
mod middleware;

pub use app::{App, Handler, Middleware, Next};
pub use json_support::{JsonRequest, JsonResponse};
pub use middleware::logger;

pub use cascabel_http::{Headers, Limits, Method, Request, Response};
pub use cascabel_json::{JsonError, Value};
pub use cascabel_server::{Server, ServerConfig};

/// The JSON package, for `json::parse`.
pub mod json {
    pub use cascabel_json::{parse, JsonError, Value, MAX_DEPTH};
}

#[cfg(test)]
mod tests;
