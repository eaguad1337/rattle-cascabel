//! The smallest Cascabel app.

use cascabel::{App, Request, Response};

fn main() {
    let mut app = App::new();
    app.middleware(cascabel::logger);

    app.get("/", |_request: &Request, response: &mut Response| {
        response.send("Hello from Cascabel, a web framework for Rattle!");
    });

    app.get("/hello/:name", |request: &Request, response: &mut Response| {
        let name = request.param("name").unwrap_or("world");
        response.send(format!("Hello, {}!", name).as_str());
    });

    println!("listening on http://127.0.0.1:3000");
    match app.listen("127.0.0.1:3000") {
        Ok(()) => {}
        Err(error) => println!("server error: {}", error),
    }
}
