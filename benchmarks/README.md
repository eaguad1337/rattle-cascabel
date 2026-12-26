# Benchmarks: Cascabel next to Express, Fastify, Go and others

How fast is a web framework written for Rattle? This folder holds the same two-route server in eight stacks, a script that loads each one the same way, and the numbers from one run.

![Requests per second by server: Cascabel 130,080, Go 90,590, Java 53,975, Fastify 43,369, FastAPI 17,833, Express 14,110, PHP 14,008, Flask 8,620](chart.svg)

> [!IMPORTANT]
> **These are not Rattle's numbers.** Cascabel's sources were compiled here with rustc, as a cross-check, since the Rattle compiler could not be built on this machine. The figures show that the framework's design is lean. What the Rattle compiler makes of the same sources is still unmeasured, and it could be faster or slower.

## Results

| Server | Text route, req/s | p50 | p99 | JSON route, req/s | p50 | p99 |
|---|---:|---:|---:|---:|---:|---:|
| **Cascabel** (built with rustc 1.97) | 130,080 | 0.40 ms | 1.97 ms | 136,120 | 0.39 ms | 1.87 ms |
| Go 1.24 `net/http` | 90,590 | 0.72 ms | 9.06 ms | 83,569 | 0.72 ms | 9.01 ms |
| Java 21 `HttpServer` (JDK, virtual threads) | 53,975 | 1.10 ms | 3.09 ms | 58,402 | 1.01 ms | 2.36 ms |
| Fastify 5.12 (Node.js 22) | 43,369 | 1.46 ms | 2.23 ms | 43,960 | 1.46 ms | 1.84 ms |
| FastAPI 0.168 + Uvicorn (2 workers) | 17,833 | 3.63 ms | 6.77 ms | 18,710 | 3.35 ms | 7.11 ms |
| Express 5.3 (Node.js 22) | 14,110 | 3.98 ms | 9.71 ms | 13,837 | 4.04 ms | 9.68 ms |
| PHP 8.3 built-in server, no framework (2 workers) | 14,008 | 2.02 ms | 26.29 ms | 13,953 | 2.23 ms | 10.37 ms |
| Flask 3.1 + Gunicorn (2 workers, 8 threads) | 8,620 | 8.05 ms | 20.29 ms | 8,299 | 9.90 ms | 46.69 ms |

Median of 3 runs of 10 seconds per route, after a 3 second warm-up, over 64 keep-alive connections.

## What was measured

Every server answers the same two requests with the same bodies, and the script checks that before it measures:

- `GET /hello/:name` returns `Hello, <name>!` as text, which exercises routing with a parameter.
- `GET /json` returns `{"message":"Hello, World!"}`, which exercises JSON encoding.

The load generator is [wrk](https://github.com/wg/wrk) 4.2.0 with 2 threads.

## Read these numbers with care

- **One small machine.** A 2 vCPU virtual machine (Intel Xeon, 2.1 GHz, Linux 6.18), with the load generator on the same two cores. On real hardware every figure changes, and the order might too.
- **A hello-world measures overhead, not an application.** Once a handler touches a database, the framework's share of the time shrinks to very little.
- **Cascabel does less.** It has no TLS, no HTTP/2, no chunked encoding and no streaming. Less work per request is part of why it is fast.
- **Each stack runs as its quick start suggests.** Node.js runs one process and so uses one core; its cluster mode would raise Express and Fastify. The Python servers get one worker per core.
- **Laravel and Tomcat are missing.** Their packages could not be downloaded in the environment where this ran. Plain PHP on its built-in server and the JDK's own `HttpServer` stand in for those languages, and neither says how Laravel or Tomcat would do.
- **The JDK server runs with `-Dsun.net.httpserver.nodelay=true`.** Without it, a known interaction with delayed acknowledgements holds it near 1,400 requests per second, which says nothing about Java.
- **Run it yourself.** One run on one machine is a data point.

## Run it

You need Rust, Go, Node.js, Java 21, Python 3, PHP and wrk.

```sh
cargo build --release -p bench_cascabel
(cd benchmarks/go && go build -o bench_go .)
(cd benchmarks/express && npm install) && (cd benchmarks/fastify && npm install)
javac -d benchmarks/java/out benchmarks/java/Main.java
pip install flask gunicorn fastapi "uvicorn[standard]"

benchmarks/run.sh            # every server, or name some: benchmarks/run.sh cascabel go
python3 benchmarks/chart.py  # redraw chart.svg from results.tsv
```

`CONNECTIONS`, `SECONDS_PER_RUN` and `RUNS` change the load. To add a server, make it listen on `127.0.0.1:3000`, answer the two routes, and add its start command to `run.sh` and its label to `chart.py`.
