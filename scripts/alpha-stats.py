#!/usr/bin/env python3
"""Merge the alpha testers' saved reports into one stats page (ADR 0021).

Each tester saves a report from Settings, Test and report, and sends the file.
Put the files in one folder, then:
    python3 scripts/alpha-stats.py REPORT_FOLDER [OUT.html]
The page names testers by number only, in file-name order. Nothing is sent.
    python3 scripts/alpha-stats.py --check    runs the self-check.
"""
import html
import json
import pathlib
import statistics
import sys

MARK = "Stats as data (the same, for the summary script):"
COUNTS = [
    ("sessions", "Sessions"),
    ("minutes", "Active minutes"),
    ("lessons", "Lessons opened"),
    ("finished", "Read to the end"),
    ("citations", "Citations opened"),
    ("questions", "Questions asked"),
    ("right", "Quiz right, first try"),
    ("wrong", "Quiz wrong, first try"),
]


def read(text):
    """The header facts and the stats data of one report, or None without stats."""
    lines = text.splitlines()
    if MARK not in lines:
        return None
    try:
        data = json.loads(lines[lines.index(MARK) + 1])
    except (IndexError, ValueError):
        # The tester can edit the report before saving it.
        return None
    if not valid(data):
        return None
    facts = {}
    for line in lines[: lines.index(MARK)]:
        key, sep, value = line.partition(": ")
        if sep and key in ("Version", "System", "AI"):
            facts[key] = value
    return {"facts": facts, "stats": data}


def valid(data):
    """The shape the app writes, so an edited report is left out instead of crashing the page."""
    num = (int, float)
    try:
        return (
            all(isinstance(v, num) and not isinstance(v, bool) for v in data["total"].values())
            and all(isinstance(d, list) and len(d) == 2 for d in data["days"])
            and all(isinstance(j["step"], str) and isinstance(j["label"], str)
                    and (j["minutes"] is None or isinstance(j["minutes"], int)) for j in data["journey"])
            and all(isinstance(a["label"], str) and isinstance(a["model"], str) and isinstance(a["local"], bool)
                    and isinstance(a["runs"], int) and isinstance(a["seconds"], num)
                    and (a["tokens_per_second"] is None or isinstance(a["tokens_per_second"], num))
                    and (a["memory_mb"] is None or isinstance(a["memory_mb"], int)) for a in data["ai"])
        )
    except (KeyError, TypeError, AttributeError):
        return False


def middle(values):
    values = [v for v in values if v is not None]
    return statistics.median(values) if values else None


def percentile(values, p):
    values = sorted(v for v in values if v is not None)
    if not values:
        return None
    rank = p * (len(values) - 1)
    lo, hi = int(rank), min(len(values) - 1, int(rank) + 1)
    return values[lo] + (values[hi] - values[lo]) * (rank - lo)


def size_text(value):
    if value is None:
        return "-"
    return f"{value / 1_048_576:.1f} MB" if value < 1_073_741_824 else f"{value / 1_073_741_824:.1f} GB"


def visual_text(values):
    if not values:
        return "-"
    return f"p50 {percentile(values, 0.5):.2f} s, p95 {percentile(values, 0.95):.2f} s"


def fmt(value, unit=""):
    if value is None:
        return "-"
    if isinstance(value, float):
        value = round(value, 1)
    return f"{value}{unit}"


def bar(value, top):
    """A plain bar for a table cell, scaled to the largest value in its column."""
    if not value or not top:
        return ""
    width = max(2, round(value / top * 120))
    return f'<svg width="124" height="10" aria-hidden="true"><rect width="{width}" height="10" rx="2"/></svg>'


def page(reports):
    e = html.escape
    out = [
        "<!DOCTYPE html><html lang=en><meta charset=utf-8><title>Alpha stats</title>",
        "<style>body{font:15px/1.5 system-ui,sans-serif;margin:32px auto;max-width:1040px;padding:0 16px;color:#1d2330}"
        "table{border-collapse:collapse;width:100%;margin:8px 0 32px;font-variant-numeric:tabular-nums}"
        "th,td{text-align:left;padding:6px 12px 6px 0;border-bottom:1px solid #d6dae2;vertical-align:middle}"
        "th{font-weight:600;color:#4a5263}rect{fill:#3f6fb5}.muted{color:#5d6574}</style>",
        "<h1>Alpha stats</h1>",
        f'<p class=muted>{len(reports)} report{"" if len(reports) == 1 else "s"}. Testers are numbered by file name. Counts are as the app kept them on each computer.</p>',
    ]

    out.append("<h2>Usage</h2><table><tr><th>Tester</th><th>Version</th><th>AI</th><th>Days used</th>")
    out += [f"<th>{e(label)}</th>" for _, label in COUNTS]
    out.append("</tr>")
    for n, r in enumerate(reports, 1):
        t = r["stats"]["total"]
        out.append(
            f"<tr><td>{n}</td><td>{e(r['facts'].get('Version', '-'))}</td><td>{e(r['facts'].get('AI', '-'))}</td>"
            f"<td>{len(r['stats']['days'])}</td>"
        )
        out += [f"<td>{e(fmt(t.get(key, 0)))}</td>" for key, _ in COUNTS]
        out.append("</tr>")
    out.append("</table>")

    steps = reports[0]["stats"]["journey"] if reports else []
    out.append("<h2>Minutes from the first start</h2><table><tr><th>Step</th><th>Reached</th><th>Middle</th><th></th>")
    out += [f"<th>Tester {n}</th>" for n in range(1, len(reports) + 1)]
    out.append("</tr>")
    rows = []
    for step in steps:
        times = [next((j["minutes"] for j in r["stats"]["journey"] if j["step"] == step["step"]), None) for r in reports]
        rows.append((step["label"], times, middle(times)))
    top = max([m for _, _, m in rows if m is not None], default=0)
    for label, times, mid in rows:
        reached = sum(t is not None for t in times)
        out.append(
            f"<tr><td>{e(label)}</td><td>{reached} of {len(times)}</td><td>{e(fmt(mid))}</td><td>{bar(mid, top)}</td>"
        )
        out += [f"<td>{e(fmt(t))}</td>" for t in times]
        out.append("</tr>")
    out.append("</table>")

    groups = {}
    for n, r in enumerate(reports, 1):
        for a in r["stats"]["ai"]:
            key = (a["label"], a["model"], a["local"])
            groups.setdefault(key, []).append((n, a))
    out.append(
        "<h2>AI</h2><p class=muted>p50 and p95 seconds per answer, failed calls, estimated cloud cost and the middle across testers. Memory is the most seen.</p>"
        "<table><tr><th>Work</th><th>Model</th><th>Where</th><th>Testers</th><th>Runs</th><th>Failed</th>"
        "<th>p50 s</th><th>p95 s</th><th>Cost</th><th>Tokens a second</th><th>Memory</th></tr>"
    )
    rows = []
    for (label, model, local), items in sorted(groups.items()):
        secs = middle([a["seconds"] for _, a in items])
        p95 = middle([a.get("p95_seconds", a["seconds"]) for _, a in items])
        failed = sum(a.get("failed", 0) for _, a in items)
        cost = sum(a.get("cost_microusd", 0) for _, a in items)
        speed = middle([a["tokens_per_second"] for _, a in items])
        mem = max([a["memory_mb"] for _, a in items if a["memory_mb"] is not None], default=None)
        rows.append((label, model, local, len(items), sum(a["runs"] for _, a in items), failed, secs, p95, cost, speed, mem))
    top = max([r[6] for r in rows if r[6] is not None], default=0)
    for label, model, local, testers, runs, failed, secs, p95, cost, speed, mem in rows:
        where = "this computer" if local else "cloud"
        memory = "-" if mem is None else f"{mem / 1024:.1f} GB"
        out.append(
            f"<tr><td>{e(label)}</td><td>{e(model)}</td><td>{where}</td><td>{testers}</td><td>{runs}</td>"
            f"<td>{failed}</td><td>{e(fmt(secs))}</td><td>{e(fmt(p95))}</td><td>${cost / 1e6:.4f}</td>"
            f"<td>{e(fmt(speed))}</td><td>{memory}</td></tr>"
        )
    out.append("</table>")

    out.append(
        "<h2>A03 measurements</h2><p class=muted>Counted on each tester's Mac. Visual profile switching is the time into and out of a book's look (VD01).</p>"
        "<table><tr><th>Tester</th><th>Chip</th><th>Memory</th><th>Library on disk</th><th>Peak engine memory</th>"
        "<th>First lesson</th><th>Visual in</th><th>Visual out</th></tr>"
    )
    for n, r in enumerate(reports, 1):
        st = r["stats"]
        hw = st.get("hardware") or {}
        first = st.get("first_lesson_seconds")
        peak = st.get("peak_memory_mb")
        out.append(
            f"<tr><td>{n}</td><td>{e(str(hw.get('chip', '-')))}</td>"
            f"<td>{e(fmt(hw.get('memory_gb'), ' GB'))}</td>"
            f"<td>{e(size_text(st.get('library_bytes')))}</td>"
            f"<td>{e('-' if peak is None else f'{peak / 1024:.1f} GB')}</td>"
            f"<td>{e('-' if first is None else f'{first} s')}</td>"
            f"<td>{e(visual_text(st.get('visual_in') or []))}</td>"
            f"<td>{e(visual_text(st.get('visual_out') or []))}</td></tr>"
        )
    out.append("</table>")
    return "\n".join(out) + "\n"


def check():
    def report(minutes, speed):
        stats = {
            "testing": True,
            "journey": [{"step": "book", "label": "Added a book", "minutes": minutes}],
            "days": [["2026-12-20", {}]],
            "total": {"sessions": 2, "minutes": 30, "right": 3, "wrong": 1},
            "ai": [{"task": "lesson", "label": "Building a lesson", "local": True, "model": "Qwen3 4B Instruct",
                    "runs": 2, "seconds": 60.0, "p95_seconds": 90.0, "failed": 1, "cost_microusd": 1234,
                    "tokens_per_second": speed, "memory_mb": 3072}],
            "first_lesson_seconds": 12,
            "peak_memory_mb": 3072,
            "library_bytes": 2_097_152,
            "hardware": {"chip": "Apple M1", "memory_gb": 16.0},
            "visual_in": [0.1, 0.2],
            "visual_out": [0.3],
        }
        return f"Reading Engine problem report\n\nVersion: 1.0.0-alpha.1\nAI: on this computer\n\n{MARK}\n{json.dumps(stats)}\n"

    a, b = read(report(4, 20.0)), read(report(None, None))
    assert read("Version: 1\n") is None
    assert read(f"{MARK}\n{{edited") is None
    assert read(f"{MARK}\n[]") is None
    assert read(report(4, 20.0).replace('"seconds": 60.0', '"seconds": "x"')) is None
    assert a["facts"]["Version"] == "1.0.0-alpha.1"
    text = page([a, b])
    assert "<td>1 of 2</td><td>4</td>" in text, "one of two reached the step"
    assert "<td>2</td><td>4</td><td>2</td><td>60.0</td><td>90.0</td><td>$0.0025</td>" in text, "two testers, four runs"
    assert "<td>20.0</td><td>3.0 GB</td>" in text
    assert "A03 measurements" in text and "Apple M1" in text and "2.0 MB" in text
    assert "p50 0.15 s, p95 0.20 s" in text
    bad = read(report(1, 1.0).replace("Qwen3 4B Instruct", "<script>"))
    assert "<script>" not in page([bad])
    print("check ok")


def main(args):
    if args == ["--check"]:
        return check()
    if not args or len(args) > 2:
        sys.exit(__doc__)
    folder = pathlib.Path(args[0])
    out = pathlib.Path(args[1] if len(args) == 2 else "alpha-stats.html")
    reports, skipped = [], []
    for path in sorted(folder.glob("*.txt")):
        try:
            parsed = read(path.read_text(encoding="utf-8", errors="replace"))
        except OSError:
            parsed = None
        (reports if parsed else skipped).append(parsed or path.name)
    if skipped:
        print(f"{len(skipped)} file(s) have no stats section and were left out.")
    out.write_text(page(reports), encoding="utf-8")
    print(f"Wrote {out} from {len(reports)} report(s).")


if __name__ == "__main__":
    main(sys.argv[1:])
