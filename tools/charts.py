"""charts: build 2-D charts for topic sections, with every curve computed from its formula.

    from charts import chart, line, points, bars, note, vline, hline, attach, sample
    c = chart("Sigmoid", "Squashes any input into (0, 1).",
              x=axis("z", -6, 6), y=axis("σ(z)", 0, 1),
              series=[line("σ(z)", sample(lambda z: 1 / (1 + math.exp(-z)), -6, 6))],
              notes=[note(0, 0.5, "σ(0) = 0.5")])
    attach("workspace/dl", "unit-1-topic-2", "The common activation functions", [c])

Graphs in the theory are drawn flat, under the section's paragraphs, never as 3-D figures.
A chart takes 1 to 4 series (categorical colours in a fixed order, validated for colour-vision
deficiency); give two or more series names that read well as end labels.
"""

from __future__ import annotations

import json
import math
from pathlib import Path


def sample(f, a: float, b: float, n: int = 121):
    """`n` points of y = f(x) for x from a to b (skips points where f is undefined)."""
    out = []
    for i in range(n):
        x = a + (b - a) * i / (n - 1)
        try:
            y = f(x)
        except (ValueError, ZeroDivisionError, OverflowError):
            continue
        if y is not None and math.isfinite(y):
            out.append([round(x, 4), round(y, 4)])
    return out


def axis(label: str, lo: float, hi: float, ticks=None, labels=None) -> dict:
    a = {"label": label, "min": lo, "max": hi}
    if ticks:
        a["ticks"] = list(ticks)
    if labels:
        a["tick_labels"] = list(labels)
    return a


def line(name: str, pts) -> dict:
    return {"name": name, "kind": "line", "points": [list(p) for p in pts]}


def points(name: str, pts) -> dict:
    return {"name": name, "kind": "points", "points": [list(p) for p in pts]}


def bars(name: str, pts) -> dict:
    return {"name": name, "kind": "bars", "points": [list(p) for p in pts]}


def note(x: float, y: float, text: str) -> dict:
    return {"kind": "point", "at": [x, y], "text": text}


def vline(x: float, text: str) -> dict:
    return {"kind": "vline", "at": [x, 0], "text": text}


def hline(y: float, text: str) -> dict:
    return {"kind": "hline", "at": [0, y], "text": text}


def chart(title: str, caption: str, x: dict, y: dict, series: list, notes=()) -> dict:
    c = {"title": title, "caption": caption, "x": x, "y": y, "series": series}
    if notes:
        c["notes"] = list(notes)
    return c


def attach(subject_dir, topic_id: str, heading: str, charts: list) -> None:
    """Sets the charts of one section (matched by heading) in `topics/<topic_id>.json`."""
    p = Path(subject_dir) / "topics" / f"{topic_id}.json"
    t = json.loads(p.read_text())
    for s in t["sections"]:
        if s["heading"] == heading:
            s["charts"] = charts
            break
    else:
        raise KeyError(f"{topic_id}: no section `{heading}`")
    p.write_text(json.dumps(t, indent=2, ensure_ascii=False) + "\n")
