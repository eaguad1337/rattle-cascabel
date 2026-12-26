# cascabel_json: a JSON parser and writer for Rattle

A small **JSON library for the [Rattle](https://github.com/anthropics/rattle) programming language**: a `Value` type, an RFC 8259 parser and a compact writer. It depends only on Rattle's `std`.

```rust
use cascabel_json::{parse, Value};

let value = parse("{\"name\": \"Ana\", \"tags\": [\"a\", \"b\"]}").unwrap();
let name = value.get("name").and_then(|name| name.as_str());   // Some("Ana")

let reply = Value::object()
    .with("ok", Value::Bool(true))
    .with("count", Value::number(2.0))
    .with("items", Value::array().push(Value::string("a")));
reply.to_json();   // {"ok":true,"count":2,"items":["a"]}
```

## Notes

- Objects keep their keys in insertion order, and a repeated key keeps its last value.
- Parsing stops at 64 levels of nesting, so hostile input can't overflow the stack.
- Errors carry a byte position and a message.
- Escapes are handled in full, including `\u` surrogate pairs.
- A number that isn't finite is written as `null`.

## Install

```sh
coil add github:eaguad1337/rattle-cascabel/packages/json --name cascabel_json
```

## Status

An exploration, not a product. It passes its tests under `cargo test`, but it has not been compiled with the Rattle compiler yet and nothing is proved. See the [main README](../../README.md#status-and-honest-limits).

## Credits

Created by **Eduardo Aguad** as part of [Cascabel](../../README.md), a web framework for the Rattle programming language. [MIT](../../LICENSE) licensed.
