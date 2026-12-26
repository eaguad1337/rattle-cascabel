//! The benchmark's Cascabel server: one text route with a parameter, one JSON route.

use cascabel::{App, JsonResponse, Request, Response, ServerConfig, Value};

fn main() {
    let mut app = App::new();
    let mut config = ServerConfig::new();
    // The load generator keeps its connections open for the whole run.
    config.max_requests_per_connection = usize::MAX;
    config.max_connections = 4096;
    app.configure(config);

    app.get("/hello/:name", |request: &Request, response: &mut Response| {
        let name = request.param("name").unwrap_or("world");
        response.send(format!("Hello, {}!", name).as_str());
    });

    app.get("/json", |_request: &Request, response: &mut Response| {
        response.json(&Value::object().with("message", Value::string("Hello, World!")));
    });

    match app.listen("127.0.0.1:3000") {
        Ok(()) => {}
        Err(error) => println!("server error: {}", error),
    }
}
