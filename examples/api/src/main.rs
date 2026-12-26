//! A JSON API with an in-memory list of notes.
//!
//! ```sh
//! curl localhost:3000/notes
//! curl -X POST localhost:3000/notes -d '{"text":"prove the parser"}'
//! curl localhost:3000/notes/1
//! curl -X DELETE localhost:3000/notes/1
//! ```

use std::sync::{Arc, Mutex};

use cascabel::{App, JsonRequest, JsonResponse, Next, Request, Response, Value};

struct Note {
    id: u64,
    text: String,
}

struct Store {
    next_id: u64,
    notes: Vec<Note>,
}

fn note_json(note: &Note) -> Value {
    Value::object()
        .with("id", Value::number(note.id as f64))
        .with("text", Value::string(note.text.as_str()))
}

fn error_json(message: &str) -> Value {
    Value::object().with("error", Value::string(message))
}

fn parse_id(request: &Request) -> Option<u64> {
    match request.param("id") {
        Some(text) => match text.parse::<u64>() {
            Ok(id) => Some(id),
            Err(_) => None,
        },
        None => None,
    }
}

fn main() {
    let store = Arc::new(Mutex::new(Store { next_id: 1, notes: Vec::new() }));
    let mut app = App::new();
    app.middleware(cascabel::logger);

    // Middleware runs around every route. This one adds a header on the way out.
    app.middleware(|request: &mut Request, response: &mut Response, next: Next| {
        next.run(request, response);
        response.set("X-Powered-By", "Cascabel");
    });

    let notes = store.clone();
    app.get("/notes", move |_request: &Request, response: &mut Response| {
        let store = notes.lock().unwrap();
        let mut list = Value::array();
        let mut i = 0;
        while i < store.notes.len() {
            list = list.push(note_json(&store.notes[i]));
            i += 1;
        }
        response.json(&list);
    });

    let notes = store.clone();
    app.post("/notes", move |request: &Request, response: &mut Response| {
        let body = match request.json() {
            Ok(body) => body,
            Err(error) => {
                response.status(400).json(&error_json(error.message));
                return;
            }
        };
        let text = match body.get("text") {
            Some(value) => match value.as_str() {
                Some(text) => String::from(text),
                None => String::new(),
            },
            None => String::new(),
        };
        if text.is_empty() {
            response.status(422).json(&error_json("`text` must be a non-empty string"));
            return;
        }
        let mut store = notes.lock().unwrap();
        let note = Note { id: store.next_id, text };
        store.next_id += 1;
        response.status(201).json(&note_json(&note));
        store.notes.push(note);
    });

    let notes = store.clone();
    app.get("/notes/:id", move |request: &Request, response: &mut Response| {
        let id = parse_id(request);
        let store = notes.lock().unwrap();
        let mut i = 0;
        while i < store.notes.len() {
            if Some(store.notes[i].id) == id {
                response.json(&note_json(&store.notes[i]));
                return;
            }
            i += 1;
        }
        response.status(404).json(&error_json("no such note"));
    });

    let notes = store.clone();
    app.delete("/notes/:id", move |request: &Request, response: &mut Response| {
        let id = parse_id(request);
        let mut store = notes.lock().unwrap();
        let mut i = 0;
        while i < store.notes.len() {
            if Some(store.notes[i].id) == id {
                store.notes.remove(i);
                response.status(204);
                return;
            }
            i += 1;
        }
        response.status(404).json(&error_json("no such note"));
    });

    println!("listening on http://127.0.0.1:3000");
    match app.listen("127.0.0.1:3000") {
        Ok(()) => {}
        Err(error) => println!("server error: {}", error),
    }
}
