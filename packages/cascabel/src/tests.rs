use std::io::{Read, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;

use crate::{App, JsonRequest, JsonResponse, Method, Next, Request, Response, Server, ServerConfig, Value};

fn sample() -> App {
    let mut app = App::new();
    app.get("/", |_request: &Request, response: &mut Response| {
        response.send("home");
    });
    app.get("/users/:id", |request: &Request, response: &mut Response| {
        let id = request.param("id").unwrap_or("");
        let value = Value::object().with("id", Value::string(id));
        response.json(&value);
    });
    app.post("/users", |request: &Request, response: &mut Response| match request.json() {
        Ok(body) => {
            let name = match body.get("name") {
                Some(name) => name.clone(),
                None => Value::Null,
            };
            response.status(201).json(&Value::object().with("created", name));
        }
        Err(error) => {
            response.status(400).send(error.message);
        }
    });
    app.all("/health", |_request: &Request, response: &mut Response| {
        response.send("ok");
    });
    app
}

fn body_of(response: &Response) -> String {
    String::from_utf8(response.body().to_vec()).unwrap()
}

#[test]
fn routes_by_method_and_path() {
    let app = sample();
    let response = app.handle(Request::new(Method::Get, "/"));
    assert_eq!(response.status_code(), 200);
    assert_eq!(body_of(&response), "home");

    let response = app.handle(Request::new(Method::Get, "/users/42"));
    assert_eq!(response.header("content-type"), Some("application/json"));
    assert_eq!(body_of(&response), "{\"id\":\"42\"}");

    let response = app.handle(Request::new(Method::Delete, "/health"));
    assert_eq!(body_of(&response), "ok");
}

#[test]
fn answers_404_and_405() {
    let app = sample();
    let response = app.handle(Request::new(Method::Get, "/nothing"));
    assert_eq!(response.status_code(), 404);

    let response = app.handle(Request::new(Method::Put, "/users/1"));
    assert_eq!(response.status_code(), 405);
    assert_eq!(response.header("allow"), Some("GET"));
}

#[test]
fn head_uses_the_get_route() {
    let app = sample();
    let response = app.handle(Request::new(Method::Head, "/"));
    assert_eq!(response.status_code(), 200);
}

#[test]
fn reads_json_bodies() {
    let app = sample();
    let mut request = Request::new(Method::Post, "/users");
    request.body = "{\"name\":\"Ana\"}".as_bytes().to_vec();
    let response = app.handle(request);
    assert_eq!(response.status_code(), 201);
    assert_eq!(body_of(&response), "{\"created\":\"Ana\"}");

    let mut request = Request::new(Method::Post, "/users");
    request.body = "{broken".as_bytes().to_vec();
    assert_eq!(app.handle(request).status_code(), 400);
}

#[test]
fn middleware_wraps_the_route_in_order() {
    let mut app = sample();
    app.middleware(|request: &mut Request, response: &mut Response, next: Next| {
        next.run(request, response);
        response.append("X-Trail", "outer");
    });
    app.middleware(|request: &mut Request, response: &mut Response, next: Next| {
        response.append("X-Trail", "inner-before");
        next.run(request, response);
    });
    let response = app.handle(Request::new(Method::Get, "/"));
    let entries = response.headers().entries();
    let mut trail = Vec::new();
    let mut i = 0;
    while i < entries.len() {
        if entries[i].0.as_str() == "X-Trail" {
            trail.push(entries[i].1.as_str());
        }
        i += 1;
    }
    assert_eq!(trail, vec!["inner-before", "outer"]);
    assert_eq!(body_of(&response), "home");
}

#[test]
fn middleware_can_answer_by_itself() {
    let mut app = sample();
    let seen = Arc::new(AtomicUsize::new(0));
    let counter = seen.clone();
    app.middleware(move |request: &mut Request, response: &mut Response, next: Next| {
        counter.fetch_add(1, Ordering::SeqCst);
        if request.header("authorization").is_none() {
            response.status(401).send("no token");
            return;
        }
        next.run(request, response);
    });
    let response = app.handle(Request::new(Method::Get, "/"));
    assert_eq!(response.status_code(), 401);

    let mut request = Request::new(Method::Get, "/");
    request.headers.set("Authorization", "Bearer x");
    assert_eq!(app.handle(request).status_code(), 200);
    assert_eq!(seen.load(Ordering::SeqCst), 2);
}

#[test]
#[should_panic(expected = "invalid route")]
fn a_bad_pattern_stops_at_startup() {
    let mut app = App::new();
    app.get("no-slash", |_request: &Request, _response: &mut Response| {});
}

#[test]
fn serves_over_a_socket() {
    let server = Server::bind("127.0.0.1:0", ServerConfig::new()).unwrap();
    let address = server.local_addr().unwrap();
    thread::spawn(move || {
        let _ = sample().serve(server);
    });

    let mut stream = TcpStream::connect(address).unwrap();
    let requests = "GET /users/7?x=1 HTTP/1.1\r\nHost: x\r\n\r\n\
                    POST /users HTTP/1.1\r\nHost: x\r\nContent-Length: 14\r\nConnection: close\r\n\r\n{\"name\":\"Ana\"}";
    stream.write_all(requests.as_bytes()).unwrap();
    stream.shutdown(Shutdown::Write).unwrap();
    let mut text = String::new();
    stream.read_to_string(&mut text).unwrap();
    assert!(text.starts_with("HTTP/1.1 200 OK\r\n"), "{}", text);
    assert!(text.contains("{\"id\":\"7\"}"), "{}", text);
    assert!(text.contains("HTTP/1.1 201 Created\r\n"), "{}", text);
    assert!(text.ends_with("{\"created\":\"Ana\"}"), "{}", text);
}
