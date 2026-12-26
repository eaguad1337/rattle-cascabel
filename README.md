# Cascabel: a web framework for the Rattle programming language

[![CI](https://github.com/eaguad1337/rattle-cascabel/actions/workflows/ci.yml/badge.svg)](https://github.com/eaguad1337/rattle-cascabel/actions/workflows/ci.yml) [![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

**Cascabel** is a minimal, Express-style **web framework and HTTP library for [Rattle](https://github.com/anthropics/rattle)**, the Rust-like, dependently-typed language from Anthropic. It gives Rattle an HTTP/1.1 server, a request parser, a router, middleware and JSON, with no dependency outside Rattle's standard library.

> [!WARNING]
> **This is an exploration, not a product.** Cascabel was written to find out what web development in Rattle could look like. Rattle itself is a research preview that asks not to be used in production, and the same goes for everything here. See [Status](#status-and-honest-limits) for what has and hasn't been checked.

*Cascabel* is Spanish for "rattle", and for the rattlesnake that carries one.

```rust
use cascabel::{App, Request, Response};

fn main() {
    let mut app = App::new();
    app.middleware(cascabel::logger);

    app.get("/", |_request: &Request, response: &mut Response| {
        response.send("Hello from Rattle!");
    });

    app.get("/hello/:name", |request: &Request, response: &mut Response| {
        let name = request.param("name").unwrap_or("world");
        response.send(format!("Hello, {}!", name).as_str());
    });

    app.listen("127.0.0.1:3000").unwrap();
}
```

## Contents

- [Why a web framework for Rattle](#why-a-web-framework-for-rattle)
- [Packages](#packages)
- [Quick start](#quick-start)
- [Guide](#guide): routing, requests, responses, middleware, JSON, testing
- [Benchmarks](#benchmarks)
- [Status and honest limits](#status-and-honest-limits)
- [Roadmap](#roadmap)
- [FAQ](#faq)
- [Credits](#credits)

## Why a web framework for Rattle

Rattle can prove programs correct down to the bytes of the executable, and it ships a standard library with sockets and threads, but it has no web or HTTP layer. Cascabel is a small one, built to answer three questions:

1. **Can you write an HTTP server in Rattle today?** Yes, on `std::net::TcpListener` and one thread per connection.
2. **How small can a useful framework be?** Under 3,000 lines across five packages, tests included, in the spirit of Express for Node.js.
3. **Which parts are worth proving first?** The request parser. It is pure, it faces hostile input, and its classic bugs (request smuggling, buffer overreads) are exactly what Rattle's contracts can rule out.

## Packages

Rattle has no package registry, so Cascabel is a monorepo of small crates. Each has a `coil.toml` for [Coil](https://github.com/eaguad1337/rattle-coil), a package manager for Rattle, and a `BUILD.bazel` for Rattle's own Bazel rules.

| Package | Crate | What it is |
|---|---|---|
| [`packages/cascabel`](packages/cascabel) | `cascabel` | The framework: `App`, routes, middleware, `listen` |
| [`packages/http`](packages/http) | `cascabel_http` | HTTP/1.1 request parser, response writer, headers, URL decoding. No IO. |
| [`packages/router`](packages/router) | `cascabel_router` | Path router with `:params` and `*wildcards` |
| [`packages/json`](packages/json) | `cascabel_json` | JSON value, parser and writer (RFC 8259) |
| [`packages/server`](packages/server) | `cascabel_server` | Blocking HTTP server with keep-alive, pipelining, timeouts and limits |

Each package works alone. If you only want an **HTTP parser for Rattle** or a **JSON library for Rattle**, depend on that crate.

## Quick start

You need a built Rattle toolchain. [Building Rattle from source](https://github.com/anthropics/rattle/tree/main/rattle#building-from-source) takes hours and 32 GiB of memory, so do that first.

### With Coil

```sh
coil init my_app && cd my_app
coil add github:eaguad1337/rattle-cascabel/packages/cascabel
# write src/main.rs as in the example above
export RATTLE_HOME=/path/to/rattle/rattle
coil run
```

### With Bazel

Clone this repository beside your Rattle checkout, set the path in [`MODULE.bazel`](MODULE.bazel), and run an example:

```sh
bazel run //examples/hello
curl localhost:3000/hello/rattle
```

### The demo

[`examples/demo`](examples/demo) is a link shortener in about 170 lines: a web page, a JSON API and redirects, all served by Cascabel.

```sh
cargo run -p demo          # or `coil run` in examples/demo, with a Rattle toolchain
# open http://localhost:3000
```

It shows routes with parameters, middleware, JSON in and out, HTML, redirects and input validation. The other examples are [`hello`](examples/hello), the smallest app, and [`api`](examples/api), a JSON API.

### Without Rattle

The sources are in Rattle's [Rust dialect](https://github.com/anthropics/rattle/blob/main/rattle/tests/dialect/README.md), which is why the files end in `.rs`. Until you have a Rattle compiler, Cargo can run them:

```sh
cargo test --workspace
cargo run -p api
```

## Guide

### Routing

```rust
app.get("/users", list_users);
app.post("/users", create_user);
app.put("/users/:id", replace_user);
app.patch("/users/:id", update_user);
app.delete("/users/:id", delete_user);
app.all("/health", health);                 // every method
app.get("/files/*path", serve_file);        // the rest of the path
```

Routes are tried in the order that you add them, and the first match wins. A trailing slash is ignored. A path with no route gets `404`, a path that exists under another method gets `405` with an `Allow` header, and `HEAD` falls back to the `GET` route with the body left out.

### Requests

```rust
request.method              // Method::Get, Method::Post, ...
request.path                // "/users/7", percent-decoded
request.param("id")         // route parameter       -> Option<&str>
request.query("page")       // query string value    -> Option<&str>
request.header("accept")    // case-insensitive      -> Option<&str>
request.body                // Vec<u8>
request.text()              // body as UTF-8         -> Option<&str>
request.json()              // body as JSON          -> Result<Value, JsonError>
```

### Responses

```rust
response.send("plain text");
response.html("<h1>Hi</h1>");
response.json(&Value::object().with("ok", Value::Bool(true)));
response.status(201).set("Location", "/users/7").send("created");
response.redirect("/login");
```

`Content-Length` and `Connection` are computed for you. A header with a line break in its value is dropped, so user input can't split a response.

### Middleware

Middleware wraps the rest of the chain. Call `next.run` to continue, or return without it to answer early.

```rust
use cascabel::{Next, Request, Response};

app.middleware(|request: &mut Request, response: &mut Response, next: Next| {
    if request.header("authorization").is_none() {
        response.status(401).send("no token");
        return;
    }
    next.run(request, response);
    response.set("X-Powered-By", "Cascabel");
});
```

Express calls this `app.use`. In Rattle, as in Rust, `use` is a keyword.

### JSON

```rust
use cascabel::{JsonRequest, JsonResponse, Value};

app.post("/notes", |request: &Request, response: &mut Response| {
    match request.json() {
        Ok(body) => {
            let text = body.get("text").and_then(|value| value.as_str()).unwrap_or("");
            response.status(201).json(&Value::object().with("text", Value::string(text)));
        }
        Err(error) => {
            response.status(400).send(error.message);
        }
    }
});
```

### Testing without sockets

`App::handle` runs a request through middleware and routes in memory.

```rust
let response = app.handle(Request::new(Method::Get, "/users/7"));
assert_eq!(response.status_code(), 200);
```

### Configuration

```rust
let mut config = cascabel::ServerConfig::new();
config.limits.max_body_bytes = 8 * 1024 * 1024;
config.max_connections = 1024;
app.configure(config);
```

The defaults are 16 KiB of headers, a 1 MiB body, 30 second timeouts, 100 requests per connection and 256 open connections.

## Benchmarks

![Requests per second by server: Cascabel 130,080, Go 90,590, Java 53,975, Fastify 43,369, FastAPI 17,833, Express 14,110, PHP 14,008, Flask 8,620](benchmarks/chart.svg)

On a text route with one parameter, Cascabel served about 130,000 requests per second on a 2 vCPU machine, ahead of Go's `net/http` (91,000), Fastify (43,000) and Express (14,000).

**These are not Rattle's numbers.** The sources were compiled with rustc for this run, so the chart shows that the design is lean, not how fast the Rattle compiler's output is. The method, the full table and the caveats are in [`benchmarks/`](benchmarks).

## Status and honest limits

| | |
|---|---|
| Logic | 45 tests pass under `cargo test` on Linux, on every push, including real sockets, pipelining, slow clients and timeouts |
| Rattle build | **Not yet compiled with the Rattle compiler.** Bootstrapping it needs 32 GiB of memory, which the machine this was written on doesn't have. |
| Proofs | None yet. The Bazel rules say `proved = False`. |

The code was written against the source of Rattle's standard library, uses only APIs that exist there, and stays in the conservative middle of the Rust dialect. Even so, the dialect [differs from Rust in method lookup](https://github.com/anthropics/rattle/blob/main/rattle/tests/dialect/README.md#gotchas-in-lookup) and a few other places, so expect some fixes on the first real Rattle build. If you have a built toolchain, an issue with the compiler's output is the most useful contribution you can make.

Known limits of the design:

- **HTTP/1.1 only.** No TLS, HTTP/2 or WebSockets. Put a reverse proxy in front.
- **No chunked request bodies.** A request with `Transfer-Encoding` gets `501`. Responses always have a `Content-Length`, so there is no streaming.
- **One thread per connection**, capped by `max_connections`. Rattle has `async`, but this doesn't use it.
- **A panic aborts the process** in Rattle's Rust dialect, so a handler that panics takes the server down. Return an error response instead.
- **No static files, cookies or sessions yet.**

## Roadmap

1. Compile with Rattle, fix what the dialect refuses, and run the test suite there.
2. Turn on proofs for `cascabel_http`. In the Rust dialect, Rattle can often prove memory safety with no manual work.
3. Move the parser to plain Rattle and give it contracts: it never reads outside the buffer, `consumed` never exceeds the input, and a parsed request re-serializes to an equivalent one.
4. Static files, cookies, chunked encoding.

## FAQ

**Does Rattle have a web framework?**
Not officially. Rattle's repository has no HTTP or web code. Cascabel is a community exploration of one.

**How do I make an HTTP server in Rattle?**
Rattle's `std::net` has `TcpListener` and `TcpStream`, as Rust's does. [`cascabel_server`](packages/server/src/lib.rs) is a complete example in about 200 lines: accept, read, parse, respond, keep alive.

**Is there an HTTP library or JSON parser for Rattle?**
[`cascabel_http`](packages/http) and [`cascabel_json`](packages/json) are standalone crates with no dependency beyond `std`.

**Is there a package manager for Rattle?**
Rattle has none and expects a Bazel monorepo. [Coil](https://github.com/eaguad1337/rattle-coil) is a companion exploration that fetches Rattle packages from git and drives the compiler.

**Is Cascabel formally verified?**
No. Nothing here is proved yet. Verification is the reason to try this in Rattle, and the roadmap starts with the parser.

**Should I use this in production?**
No. Rattle's authors ask that Rattle not be used in production, and Cascabel is younger and less tested than Rattle.

**Is this an Anthropic project?**
No. Cascabel is independent and isn't affiliated with or endorsed by Anthropic. Rattle is Anthropic's.

## Credits

Created by **Eduardo Aguad** ([@eaguad](https://instagram.com/eaguad) on Instagram, [@eduaguad](https://tiktok.com/@eduaguad) on TikTok), Core Maintainer of the [Masonite](https://github.com/MasoniteFramework/masonite) Python web framework. GitHub: [@eaguad1337](https://github.com/eaguad1337).

Thanks to the Rattle team at Anthropic for the language, and to Express for the API that this borrows.

## Contributing

Issues and pull requests are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

[MIT](LICENSE) © 2026 Eduardo Aguad. Use it, change it and ship it, as long as the copyright notice stays.
