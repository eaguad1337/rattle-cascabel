# cascabel_http: an HTTP/1.1 library for Rattle

An **HTTP request parser and response writer for the [Rattle](https://github.com/anthropics/rattle) programming language**. It does no IO: it turns bytes into a `Request` and a `Response` into bytes, so you can use it under any server, and it depends only on Rattle's `std`.

```rust
use cascabel_http::{parse_request, Limits, Parse, Response};

match parse_request(buffer, &Limits::new()) {
    Ok(Parse::Complete { request, consumed }) => {
        // request.method, request.path, request.header("host"), request.body
        // buffer[consumed..] is the next pipelined request
        let mut response = Response::new();
        response.send("hello");
        let bytes = response.to_bytes();
    }
    Ok(Parse::Partial) => { /* read more bytes and parse again */ }
    Err(error) => { /* answer with error.status(), such as 400 or 413 */ }
}
```

## What it covers

- **Incremental parsing**: call it again as bytes arrive, and it tells you how much it consumed.
- **Strict by design**: it refuses the shapes behind HTTP request smuggling, namely `Transfer-Encoding`, conflicting `Content-Length` values, folded headers, bare line feeds and whitespace before a header's colon.
- **Limits** on header size, header count and body size, with the right status code for each (`431`, `413`).
- **Headers** as an ordered, case-insensitive list. It is a vector and not a hash map, so no key that a client picks can slow it down.
- **URL handling**: percent-decoding and query string parsing.
- **Response writing** that computes `Content-Length` and drops any header that could split the response.

## Install

```sh
coil add github:eaguad1337/rattle-cascabel/packages/http --name cascabel_http
```

## Status

An exploration, not a product. It passes its tests under `cargo test`, but it has not been compiled with the Rattle compiler yet and nothing is proved. See the [main README](../../README.md#status-and-honest-limits).

## Credits

Created by **Eduardo Aguad** as part of [Cascabel](../../README.md), a web framework for the Rattle programming language. [MIT](../../LICENSE) licensed.
