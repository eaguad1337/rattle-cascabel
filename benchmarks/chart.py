#!/usr/bin/env python3
"""Draws chart.svg from results.tsv: requests per second on the text route."""

import csv
from pathlib import Path

HERE = Path(__file__).parent
LABELS = {
    "cascabel": "Cascabel (built with rustc)",
    "go": "Go net/http",
    "java": "Java HttpServer (JDK 21)",
    "fastify": "Fastify (Node.js)",
    "fastapi": "FastAPI + Uvicorn (Python)",
    "express": "Express (Node.js)",
    "php": "PHP built-in server, no framework",
    "flask": "Flask + Gunicorn (Python)",
}
SURFACE, INK, MUTED, GRID = "#ffffff", "#191919", "#666666", "#e6e6e6"
FOCUS, OTHERS = "#257de0", "#84b9f3"

rows = [row for row in csv.reader((HERE / "results.tsv").open(), delimiter="\t") if row[1] == "hello"]
rows.sort(key=lambda row: -int(row[2]))

width, left, right, top, bar, gap = 860, 250, 110, 96, 26, 14
plot = width - left - right
height = top + len(rows) * (bar + gap) + 64
largest = int(rows[0][2])
step = 25000
ticks = range(0, largest + step, step)
scale = plot / ticks[-1]

font = "ui-sans-serif, system-ui, -apple-system, 'Segoe UI', Helvetica, Arial, sans-serif"
out = [
    f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}" width="{width}" height="{height}" '
    f'font-family="{font}" role="img" aria-labelledby="title desc">',
    '<title id="title">Requests per second, by server</title>',
    '<desc id="desc">' + "; ".join(f"{LABELS[name]}: {int(rps):,}" for name, _, rps, *_ in rows) + "</desc>",
    f'<rect width="{width}" height="{height}" fill="{SURFACE}"/>',
    f'<text x="24" y="38" font-size="19" font-weight="700" fill="{INK}">Requests per second on a text route with one parameter</text>',
    f'<text x="24" y="62" font-size="13" fill="{MUTED}">GET /hello/:name, 64 keep-alive connections, 2 vCPUs, median of 3 runs of 10 s. Higher is better.</text>',
]
for tick in ticks:
    x = left + tick * scale
    out.append(f'<line x1="{x:.1f}" y1="{top - 8}" x2="{x:.1f}" y2="{height - 56}" stroke="{GRID}" stroke-width="1"/>')
    label = "0" if tick == 0 else f"{tick // 1000}k"
    out.append(f'<text x="{x:.1f}" y="{height - 38}" font-size="12" fill="{MUTED}" text-anchor="middle">{label}</text>')
for index, (name, _, rps, *_rest) in enumerate(rows):
    y = top + index * (bar + gap)
    length = max(int(rps) * scale, 4)
    is_focus = name == "cascabel"
    weight = "700" if is_focus else "400"
    out.append(f'<text x="{left - 12}" y="{y + bar / 2 + 4.5}" font-size="13" font-weight="{weight}" fill="{INK}" text-anchor="end">{LABELS[name]}</text>')
    # Square at the baseline, rounded at the data end.
    out.append(
        f'<path d="M{left},{y} h{length - 4:.1f} a4,4 0 0 1 4,4 v{bar - 8} a4,4 0 0 1 -4,4 h-{length - 4:.1f} z" '
        f'fill="{FOCUS if is_focus else OTHERS}"/>'
    )
    out.append(f'<text x="{left + length + 8:.1f}" y="{y + bar / 2 + 4.5}" font-size="13" font-weight="{weight}" fill="{INK}">{int(rps):,}</text>')
out.append(
    f'<text x="24" y="{height - 14}" font-size="12" fill="{MUTED}">Cascabel was compiled with rustc as a cross-check, not with the Rattle compiler. '
    "Load generator on the same machine.</text>"
)
out.append("</svg>")
(HERE / "chart.svg").write_text("\n".join(out) + "\n")
