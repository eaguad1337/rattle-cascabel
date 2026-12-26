# cascabel_router: a path router for Rattle

An **Express-style URL router for the [Rattle](https://github.com/anthropics/rattle) programming language**, with named parameters and wildcards. It holds any value, knows nothing of HTTP beyond a method's name, and depends only on Rattle's `std`.

```rust
use cascabel_router::{Lookup, Router};

let mut router = Router::new();
router.add("GET", "/users/:id", "show user").unwrap();
router.add("GET", "/files/*path", "serve file").unwrap();
router.add_any("/health", "health check").unwrap();

match router.lookup("GET", "/users/42") {
    Lookup::Found { value, params } => { /* value = "show user", params = [("id", "42")] */ }
    Lookup::MethodNotAllowed { allowed } => { /* answer 405 with Allow */ }
    Lookup::NotFound => { /* answer 404 */ }
}
```

## Patterns

| Pattern | Matches | Parameters |
|---|---|---|
| `/about` | `/about`, `/about/` | |
| `/users/:id` | `/users/42` | `id = 42` |
| `/files/*path` | `/files/a/b.txt` | `path = a/b.txt` |
| `/*` | everything | `* = ` the whole path |

Routes are tried in the order added, and the first match wins.

## Install

```sh
coil add github:eaguad1337/rattle-cascabel/packages/router --name cascabel_router
```

## Status

An exploration, not a product. It passes its tests under `cargo test`, but it has not been compiled with the Rattle compiler yet and nothing is proved. See the [main README](../../README.md#status-and-honest-limits).

## Credits

Created by **Eduardo Aguad** as part of [Cascabel](../../README.md), a web framework for the Rattle programming language. [MIT](../../LICENSE) licensed.
