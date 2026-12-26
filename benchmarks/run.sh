#!/usr/bin/env bash
# Runs every server in this folder under the same load and writes results.tsv.
#
#   WRK=/path/to/wrk ./run.sh [server ...]
#
# Each server listens on 127.0.0.1:3000 and answers GET /hello/:name with text
# and GET /json with JSON. Each route gets a warm-up and then RUNS measured runs
# of SECONDS seconds over CONNECTIONS keep-alive connections; the median counts.
set -euo pipefail
cd "$(dirname "$0")"

WRK=${WRK:-wrk}
CONNECTIONS=${CONNECTIONS:-64}
SECONDS_PER_RUN=${SECONDS_PER_RUN:-10}
RUNS=${RUNS:-3}
CORES=$(nproc)

declare -A START=(
  [cascabel]="../target/release/bench_cascabel"
  [go]="./go/bench_go"
  [fastify]="env NODE_ENV=production node fastify/server.js"
  [express]="env NODE_ENV=production node express/server.js"
  [fastapi]="python3 -m uvicorn app:app --app-dir fastapi --host 127.0.0.1 --port 3000 --workers $CORES --log-level error --no-access-log"
  [flask]="python3 -m gunicorn --chdir flask app:app --bind 127.0.0.1:3000 --workers $CORES --threads 8 --worker-class gthread --keep-alive 60 --log-level error"
  [java]="java -Dsun.net.httpserver.nodelay=true -cp java/out Main"
  [php]="env PHP_CLI_SERVER_WORKERS=$CORES php -d opcache.enable_cli=1 -S 127.0.0.1:3000 php/index.php"
)
ORDER=(cascabel go java fastify express fastapi flask php)
if [ "$#" -gt 0 ]; then ORDER=("$@"); fi

measure() { # url -> "requests_per_second p50_ms p99_ms"
  "$WRK" -t2 -c"$CONNECTIONS" -d"${SECONDS_PER_RUN}s" --latency "$1" | awk '
    function ms(v) { if (v ~ /us$/) return v / 1000; if (v ~ /ms$/) return v + 0; return v * 1000 }
    $1 == "50%" { p50 = ms($2) } $1 == "99%" { p99 = ms($2) }
    $1 == "Requests/sec:" { rps = $2 }
    /Non-2xx/ { bad = 1 }
    END { if (bad) rps = 0; printf "%.0f %.2f %.2f\n", rps, p50, p99 }'
}

: > results.tsv
for name in "${ORDER[@]}"; do
  [ -n "${START[$name]:-}" ] || { echo "unknown server: $name" >&2; exit 1; }
  setsid ${START[$name]} > "/tmp/bench-$name.log" 2>&1 &
  pid=$!
  for attempt in $(seq 1 60); do
    curl --silent --fail --output /dev/null http://127.0.0.1:3000/json && break
    sleep 0.5
  done
  # Every server has to give the same answers, or the comparison means nothing.
  test "$(curl --silent http://127.0.0.1:3000/hello/rattle)" = "Hello, rattle!"
  curl --silent http://127.0.0.1:3000/json | tr -d ' \n' | grep -qx '{"message":"Hello,World!"}'

  for route in hello/rattle json; do
    "$WRK" -t2 -c"$CONNECTIONS" -d3s "http://127.0.0.1:3000/$route" > /dev/null
    runs=()
    for run in $(seq 1 "$RUNS"); do runs+=("$(measure "http://127.0.0.1:3000/$route")"); done
    median=$(printf '%s\n' "${runs[@]}" | sort -n | sed -n "$(( (RUNS + 1) / 2 ))p")
    printf '%s\t%s\t%s\n' "$name" "${route%%/*}" "$(echo "$median" | tr ' ' '\t')" | tee -a results.tsv
  done
  kill -- -"$pid" 2> /dev/null || true
  wait "$pid" 2> /dev/null || true
  sleep 1
done
