use std::time::Instant;

use cascabel_http::{Request, Response};

use crate::app::Next;

/// Prints one line per request: the method, the path, the status and the time
/// that the rest of the chain took.
///
/// ```
/// let mut app = cascabel::App::new();
/// app.middleware(cascabel::logger);
/// ```
pub fn logger(request: &mut Request, response: &mut Response, next: Next) {
    let started = Instant::now();
    let method = request.method.as_str();
    let target = request.target.clone();
    next.run(request, response);
    let micros = started.elapsed().as_micros();
    println!("{} {} {} {}us", method, target, response.status_code(), micros);
}
