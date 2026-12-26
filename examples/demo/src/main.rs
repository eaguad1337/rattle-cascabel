//! A link shortener: one web page, a JSON API and redirects.
//!
//! ```sh
//! curl -X POST localhost:3000/api/links -d '{"url":"https://github.com/anthropics/rattle"}'
//! curl -i localhost:3000/1        # 302 to the address
//! curl localhost:3000/api/links   # every link, with its visits
//! ```
//!
//! Then open http://localhost:3000 in a browser.

use std::sync::{Arc, Mutex};

use cascabel::{App, JsonRequest, JsonResponse, Next, Request, Response, Value};

const PAGE: &str = include_str!("page.html");
const MAX_LINKS: usize = 1000;
const MAX_URL_BYTES: usize = 2048;

struct Link {
    code: String,
    url: String,
    visits: u64,
}

struct Store {
    links: Vec<Link>,
}

/// The number as base 36, so codes stay short: 1, 2, ... z, 10, 11.
fn code_for(number: usize) -> String {
    let digits = "0123456789abcdefghijklmnopqrstuvwxyz".as_bytes();
    let mut reversed = Vec::new();
    let mut rest = number;
    loop {
        reversed.push(digits[rest % 36]);
        rest /= 36;
        if rest == 0 {
            break;
        }
    }
    let mut code = String::new();
    let mut i = reversed.len();
    while i > 0 {
        i -= 1;
        code.push(reversed[i] as char);
    }
    code
}

/// Only web addresses are accepted. Anything else, such as a `javascript:`
/// address, would turn the redirect into a way to attack a visitor.
fn is_web_address(url: &str) -> bool {
    let bytes = url.as_bytes();
    if bytes.len() > MAX_URL_BYTES {
        return false;
    }
    let rest = if url.starts_with("https://") {
        &bytes[8..]
    } else if url.starts_with("http://") {
        &bytes[7..]
    } else {
        return false;
    };
    if rest.is_empty() {
        return false;
    }
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] <= 0x20 || bytes[i] >= 0x7f {
            return false;
        }
        i += 1;
    }
    true
}

fn link_json(link: &Link) -> Value {
    Value::object()
        .with("code", Value::string(link.code.as_str()))
        .with("url", Value::string(link.url.as_str()))
        .with("visits", Value::number(link.visits as f64))
}

fn error_json(message: &str) -> Value {
    Value::object().with("error", Value::string(message))
}

fn main() {
    let store = Arc::new(Mutex::new(Store { links: Vec::new() }));
    let mut app = App::new();
    app.middleware(cascabel::logger);

    // The page embeds no third-party content, and this header keeps it that way.
    app.middleware(|request: &mut Request, response: &mut Response, next: Next| {
        next.run(request, response);
        response.set("X-Content-Type-Options", "nosniff");
        response.set("Cache-Control", "no-store");
    });

    app.get("/", |_request: &Request, response: &mut Response| {
        response.html(PAGE);
    });

    let links = store.clone();
    app.get("/api/links", move |_request: &Request, response: &mut Response| {
        let store = links.lock().unwrap();
        let mut list = Value::array();
        let mut i = store.links.len();
        while i > 0 {
            i -= 1;
            list = list.push(link_json(&store.links[i]));
        }
        response.json(&list);
    });

    let links = store.clone();
    app.post("/api/links", move |request: &Request, response: &mut Response| {
        let body = match request.json() {
            Ok(body) => body,
            Err(_) => {
                response.status(400).json(&error_json("Send JSON such as {\"url\": \"https://example.com\"}."));
                return;
            }
        };
        let url = match body.get("url") {
            Some(value) => match value.as_str() {
                Some(text) => String::from(text),
                None => String::new(),
            },
            None => String::new(),
        };
        if !is_web_address(url.as_str()) {
            response.status(422).json(&error_json("The address must start with http:// or https:// and have no spaces."));
            return;
        }
        let mut store = links.lock().unwrap();
        if store.links.len() >= MAX_LINKS {
            response.status(507).json(&error_json("This demo keeps at most 1000 links. Restart it to clear them."));
            return;
        }
        let link = Link { code: code_for(store.links.len() + 1), url, visits: 0 };
        response.status(201).json(&link_json(&link));
        store.links.push(link);
    });

    let links = store.clone();
    app.get("/:code", move |request: &Request, response: &mut Response| {
        let code = request.param("code").unwrap_or("");
        let mut store = links.lock().unwrap();
        let mut i = 0;
        while i < store.links.len() {
            if store.links[i].code.as_str() == code {
                store.links[i].visits += 1;
                response.redirect(store.links[i].url.as_str());
                return;
            }
            i += 1;
        }
        response.status(404).send("No such link.");
    });

    println!("listening on http://127.0.0.1:3000");
    match app.listen("127.0.0.1:3000") {
        Ok(()) => {}
        Err(error) => println!("server error: {}", error),
    }
}
