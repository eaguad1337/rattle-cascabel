# cascabel: an Express-style web framework for Rattle

The main package of [Cascabel](../../README.md), a minimal **web framework for the [Rattle](https://github.com/anthropics/rattle) programming language**: routes, middleware, JSON and a server in one import.

```rust
use cascabel::{App, Request, Response};

fn main() {
    let mut app = App::new();
    app.middleware(cascabel::logger);
    app.get("/hello/:name", |request: &Request, response: &mut Response| {
        let name = request.param("name").unwrap_or("world");
        response.send(format!("Hello, {}!", name).as_str());
    });
    app.listen("127.0.0.1:3000").unwrap();
}
```

The [guide](../../README.md#guide) covers routing, requests, responses, middleware, JSON and testing.

## Install

```sh
coil add github:eaguad1337/rattle-cascabel/packages/cascabel
```

## Status

An exploration, not a product. It passes its tests under `cargo test`, but it has not been compiled with the Rattle compiler yet and nothing is proved. See the [main README](../../README.md#status-and-honest-limits).

## Credits

Created by **Eduardo Aguad** as part of [Cascabel](../../README.md), a web framework for the Rattle programming language. [MIT](../../LICENSE) licensed.
