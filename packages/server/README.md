# cascabel_server: an HTTP server for Rattle

A blocking **HTTP/1.1 server for the [Rattle](https://github.com/anthropics/rattle) programming language**, built on `std::net::TcpListener` with one thread per connection. Give it a function from a request to a response.

```rust
use cascabel_http::{Request, Response};
use cascabel_server::{Server, ServerConfig};

fn main() -> std::io::Result<()> {
    let server = Server::bind("127.0.0.1:3000", ServerConfig::new())?;
    server.serve(|request: Request| {
        let mut response = Response::new();
        response.send(format!("you asked for {}", request.path).as_str());
        response
    })
}
```

## What it covers

- **Keep-alive and pipelining**, with a cap on requests per connection.
- **Timeouts**: a stalled request gets `408`, and an idle connection is closed.
- **Backpressure**: connections past `max_connections` get `503`, so threads are bounded.
- **`HEAD`** answered with headers only.
- **Parse errors** answered with the right status, and the connection closed.

It has no TLS, HTTP/2 or chunked encoding. Put it behind a reverse proxy.

If you want routes and middleware on top, use the [`cascabel`](../cascabel) package.

## Install

```sh
coil add github:eaguad1337/rattle-cascabel/packages/server --name cascabel_server
```

## Status

An exploration, not a product. It passes its tests under `cargo test`, but it has not been compiled with the Rattle compiler yet and nothing is proved. See the [main README](../../README.md#status-and-honest-limits).

## Credits

Created by **Eduardo Aguad** as part of [Cascabel](../../README.md), a web framework for the Rattle programming language. [MIT](../../LICENSE) licensed.
