#!/usr/bin/env python3
"""Merge the alpha testers' saved reports into one stats page (ADR 0021, ADR 0022).

Each tester saves a report from Settings, Test and report, and sends the file.
Put the files in one folder, then:
    python3 scripts/alpha-stats.py REPORT_FOLDER [OUT.html]
The page names testers by number only, in file-name order. Nothing is sent.
It also writes blind-answers.json and blind-answer-key.json beside the output:
the written answers without their condition, in a shuffled order, and the key
apart. Fill each score in blind-answers.json and run again to join the scores.
    python3 scripts/alpha-stats.py --check    runs the self-check.
"""
import hashlib
import html
import json
import pathlib
import random
import statistics
import sys
import tempfile

MARK = "Stats as data (the same, for the summary script):"
STUDY_MARK = "Study as data (the same, for the summary script):"
CONDITIONS = [("reading", "Reading"), ("summary", "Summary"), ("lesson", "Lesson")]
PHASES = {"locked", "before", "studying", "after", "waiting", "later", "complete", "missed"}
STUDY_PATH = pathlib.Path(__file__).resolve().parent.parent / "crates/desktop/study/art-of-war.json"
BOOTSTRAP_SEED = 20261220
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
    """The header facts, stats data and study data of one report, or None."""
    # Not splitlines(): a pasted answer may hold U+2028, which JSON leaves as it is.
    lines = [line.rstrip("\r") for line in text.split("\n")]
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
    study, rejected = None, False
    if STUDY_MARK in lines:
        try:
            study = json.loads(lines[lines.index(STUDY_MARK) + 1])
        except (IndexError, ValueError):
            study = None
        if study is not None and not valid_study(study):
            study = None
        rejected = study is None
    return {"facts": facts, "stats": data, "study": study, "rejected": rejected}


def valid(data):
    """The shape the app writes, so an edited report is left out instead of crashing the page."""
    num = (int, float)
    def maybe(v):
        return v is None or isinstance(v, num)

    try:
        hardware = data.get("hardware") or {}
        return (
            maybe(hardware.get("memory_gb"))
            and all(maybe(data.get(k)) for k in ("first_lesson_seconds", "peak_memory_mb", "library_bytes"))
            and all(isinstance(v, num) for k in ("visual_in", "visual_out") for v in data.get(k) or [])
            and all(maybe(a.get("p95_seconds")) for a in data["ai"])
            and all(isinstance(a.get(k, 0), num) for a in data["ai"] for k in ("failed", "cost_microusd"))
            and all(isinstance(v, num) and not isinstance(v, bool) for v in data["total"].values())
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


def valid_study(data):
    """The study shape the app writes, with missing tests allowed."""
    try:
        if not isinstance(data, dict) or not isinstance(data.get("testing"), bool):
            return False
        if data.get("tester") is not None and not isinstance(data.get("tester"), int):
            return False
        if data.get("preference") is not None and not isinstance(data.get("preference"), str):
            return False
        runs = data.get("runs")
        if not isinstance(runs, list):
            return False
        for r in runs:
            if not isinstance(r, dict):
                return False
            if not isinstance(r.get("order"), int) or not isinstance(r.get("chapter"), str):
                return False
            if not isinstance(r.get("title"), str) or r.get("condition") not in {c for c, _ in CONDITIONS}:
                return False
            if r.get("phase") not in PHASES or not isinstance(r.get("minutes"), int):
                return False
            for name in ("before", "after", "later"):
                test = r.get(name)
                if test is None:
                    continue
                if not isinstance(test, dict) or not isinstance(test.get("items"), list) or not isinstance(test.get("written"), list):
                    return False
                if not all(v is None or (isinstance(v, int) and not isinstance(v, bool) and 0 <= v <= 2) for v in test["items"]):
                    return False
                for w in test["written"]:
                    if not isinstance(w, dict) or not isinstance(w.get("index"), int) or not isinstance(w.get("answer"), str):
                        return False
                    score = w.get("app_score")
                    if score is not None and not (isinstance(score, int) and not isinstance(score, bool) and 0 <= score <= 2):
                        return False
        return True
    except (AttributeError, TypeError):
        return False


def middle(values):
    values = [v for v in values if v is not None]
    return statistics.median(values) if values else None


def mean(values):
    values = [v for v in values if v is not None]
    return statistics.fmean(values) if values else None


def bootstrap_range(values):
    """A 95% bootstrap range of the mean, with a fixed seed for repeatable pages."""
    values = [v for v in values if v is not None]
    if not values:
        return None, None
    rng = random.Random(BOOTSTRAP_SEED)
    means = sorted(statistics.fmean(rng.choices(values, k=len(values))) for _ in range(1000))
    return means[25], means[974]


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


def mean_range(values):
    avg = mean(values)
    if avg is None:
        return "-"
    lo, hi = bootstrap_range(values)
    return f"{fmt(avg)} ({fmt(lo)} to {fmt(hi)})"


def bar(value, top):
    """A plain bar for a table cell, scaled to the largest value in its column."""
    if not value or not top:
        return ""
    width = max(2, round(value / top * 120))
    return f'<svg width="124" height="10" aria-hidden="true"><rect width="{width}" height="10" rx="2"/></svg>'


def study_content():
    try:
        return json.loads(STUDY_PATH.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return {}


def rubrics():
    """Written-question rubrics by chapter id and question index."""
    out = {}
    for ch in study_content().get("chapters", []):
        for name in ("after", "later"):
            for i, q in enumerate(ch.get(name, [])):
                if q.get("kind") in ("apply", "explain"):
                    out[(ch["id"], name, i)] = q.get("rubric", {})
    return out


def score_total(test, human, tester, chapter, name):
    """Total score for one test. Human blind scores win; the app score is second opinion."""
    if test is None:
        return None, None
    items = test["items"]
    written = {w["index"]: w for w in test["written"]}
    app_items = []
    human_items = []
    for i, item in enumerate(items):
        if i in written:
            app_items.append(written[i].get("app_score"))
            human_items.append(human.get((tester, chapter, name, i)))
        else:
            app_items.append(item)
            human_items.append(item)
    app = sum(app_items) if all(v is not None for v in app_items) else None
    human_score = sum(human_items) if all(v is not None for v in human_items) else None
    return human_score, app


def study_rows(reports, human):
    rows = []
    for report in reports:
        study = report.get("study")
        if not study or study.get("tester") is None:
            continue
        tester = study["tester"]
        for run in study["runs"]:
            chapter = run["chapter"]
            after_human, after_app = score_total(run.get("after"), human, tester, chapter, "after")
            later_human, later_app = score_total(run.get("later"), human, tester, chapter, "later")
            rows.append({
                "tester": tester,
                "chapter": chapter,
                "title": run["title"],
                "condition": run["condition"],
                "order": run["order"],
                "phase": run["phase"],
                "minutes": run["minutes"],
                "after_human": after_human,
                "later_human": later_human,
                "after_app": after_app,
                "later_app": later_app,
            })
    return rows


def study_table(rows, primary):
    """Mean scores, change and minutes per condition."""
    out = [
        "<table><tr><th>Condition</th><th>n right after</th><th>Right after mean (range)</th>"
        "<th>n 7-day</th><th>7-day mean (range)</th><th>n change</th><th>Change mean (range)</th>"
        "<th>Minutes mean (range)</th></tr>"
    ]
    after_key = "after_human" if primary else "after_app"
    later_key = "later_human" if primary else "later_app"
    for condition, label in CONDITIONS:
        runs = [r for r in rows if r["condition"] == condition]
        after = [r[after_key] for r in runs if r[after_key] is not None]
        later = [r[later_key] for r in runs if r[later_key] is not None]
        changes = [r[later_key] - r[after_key] for r in runs
                   if r[after_key] is not None and r[later_key] is not None]
        minutes = [r["minutes"] for r in runs]
        out.append(
            f"<tr><td>{html.escape(label)}</td><td>{len(after)}</td><td>{html.escape(mean_range(after))}</td>"
            f"<td>{len(later)}</td><td>{html.escape(mean_range(later))}</td>"
            f"<td>{len(changes)}</td><td>{html.escape(mean_range(changes))}</td>"
            f"<td>{html.escape(mean_range(minutes))}</td></tr>"
        )
    out.append("</table>")
    return "\n".join(out)


def dropouts(reports):
    out = ["<table><tr><th>Tester</th><th>Stopped at</th><th>Chapter</th><th>Condition</th></tr>"]
    for report in reports:
        study = report.get("study")
        if not study:
            continue
        tester = study.get("tester")
        if tester is None:
            continue
        runs = study.get("runs", [])
        if not runs:
            out.append(f"<tr><td>{tester}</td><td>not started</td><td>-</td><td>-</td></tr>")
            continue
        stopped = next((r for r in runs if r["phase"] != "complete"), None)
        if stopped is None:
            out.append(f"<tr><td>{tester}</td><td>complete</td><td>-</td><td>-</td></tr>")
        else:
            out.append(
                f"<tr><td>{tester}</td><td>{html.escape(stopped['phase'])}</td>"
                f"<td>{html.escape(stopped['chapter'])}</td><td>{html.escape(stopped['condition'])}</td></tr>"
            )
    out.append("</table>")
    return "\n".join(out)


def study_page(reports, human):
    rows = study_rows(reports, human)
    has_human = any(r["after_human"] is not None or r["later_human"] is not None for r in rows)
    out = ["<h2>Study</h2>"]
    out.append(
        "<p class=muted>Small alpha. Scores are points per chapter test (right after and 7 days later, 9 possible). "
        "Ranges are 95% bootstrap ranges of the mean. The blind score is the score; the app score is a second opinion.</p>"
    )
    out.append("<h3>Blind scores (primary)</h3>")
    if has_human:
        out.append(study_table(rows, primary=True))
    else:
        out.append("<p class=muted>No blind scores entered yet. Fill blind-answers.json and run again.</p>")
    out.append("<h3>App scores (second opinion)</h3>")
    out.append(study_table(rows, primary=False))
    out.append("<h3>Dropouts</h3>")
    out.append(dropouts(reports))
    return "\n".join(out)


def page(reports, human=None):
    human = human or {}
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
    if any(r.get("study") for r in reports):
        out.append(study_page(reports, human))
    return "\n".join(out) + "\n"


def blind_entries(reports):
    """Written answers without condition or tester, and the separate answer key."""
    rub = rubrics()
    entries, key = [], {}
    for report in reports:
        study = report.get("study")
        if not study or study.get("tester") is None:
            continue
        tester = study["tester"]
        for run in study["runs"]:
            for name in ("after", "later"):
                test = run.get(name)
                if not test:
                    continue
                for w in test["written"]:
                    idx = w["index"]
                    raw = f"{tester}|{run['chapter']}|{name}|{idx}".encode()
                    ident = hashlib.sha1(raw).hexdigest()[:12]
                    key[ident] = {
                        "tester": tester,
                        "chapter": run["chapter"],
                        "condition": run["condition"],
                        "test": name,
                        "index": idx,
                        "app_score": w.get("app_score"),
                    }
                    entries.append({
                        "id": ident,
                        "prompt": w.get("prompt", ""),
                        "answer": w["answer"],
                        "rubric": rub.get((run["chapter"], name, idx), {}),
                        "score": None,
                    })
    entries.sort(key=lambda x: x["id"])
    random.Random(BOOTSTRAP_SEED).shuffle(entries)
    return entries, key


def read_blind_scores(out_dir):
    """Join scores from blind-answers.json through blind-answer-key.json."""
    try:
        entries = json.loads((out_dir / "blind-answers.json").read_text(encoding="utf-8"))
        key = json.loads((out_dir / "blind-answer-key.json").read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return {}
    out = {}
    if not isinstance(entries, list) or not isinstance(key, dict):
        return out
    for entry in entries:
        if not isinstance(entry, dict):
            continue
        ident, score = entry.get("id"), entry.get("score")
        info = key.get(ident)
        if isinstance(info, dict) and isinstance(score, int) and not isinstance(score, bool) and 0 <= score <= 2:
            out[(info.get("tester"), info.get("chapter"), info.get("test"), info.get("index"))] = score
    return out


def one_study_each(named):
    """Keeps one study per tester, the one with the most tests taken, so nobody counts twice."""
    def taken(report):
        return sum(1 for r in report["study"]["runs"] for k in ("before", "after", "later") if r.get(k))

    best, dropped = {}, []
    for name, report in named:
        study = report.get("study")
        if not study or study.get("tester") is None:
            continue
        other = best.get(study["tester"])
        if other is None:
            best[study["tester"]] = (name, report)
            continue
        keep, drop = ((name, report), other) if taken(report) >= taken(other[1]) else (other, (name, report))
        best[study["tester"]] = keep
        drop[1]["study"] = None
        dropped.append(drop[0])
    return dropped


def old_scores(path):
    """Scores already typed in. Stops rather than overwrite a file it can't read."""
    if not path.exists():
        return {}
    try:
        entries = json.loads(path.read_text(encoding="utf-8"))
        scores = {e["id"]: e["score"] for e in entries}
    except (ValueError, KeyError, TypeError):
        sys.exit(f"{path} is not valid. Fix it first; nothing was written.")
    bad = [i for i, s in scores.items() if s is not None and not (type(s) is int and 0 <= s <= 2)]
    if bad:
        sys.exit(f"{path}: score must be 0, 1, 2 or null for {', '.join(bad)}. Nothing was written.")
    return scores


def write_blind(out_dir, reports, existing):
    entries, key = blind_entries(reports)
    lost = {i for i, s in existing.items() if s is not None} - {e["id"] for e in entries}
    if lost:
        sys.exit(f"{len(lost)} typed score(s) belong to a report that is missing or broken. "
                 "Put it back; the blind files were not changed.")
    for entry in entries:
        score = existing.get(entry["id"])
        if isinstance(score, int) and not isinstance(score, bool) and 0 <= score <= 2:
            entry["score"] = score
    (out_dir / "blind-answers.json").write_text(json.dumps(entries, indent=2) + "\n", encoding="utf-8")
    (out_dir / "blind-answer-key.json").write_text(json.dumps(key, indent=2) + "\n", encoding="utf-8")


def check():
    def report(minutes, speed, study=None):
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
        text = f"Reading Engine problem report\n\nVersion: 1.0.0-alpha.1\nAI: on this computer\n\n{MARK}\n{json.dumps(stats)}\n"
        if study is not None:
            text += f"{STUDY_MARK}\n{json.dumps(study)}\n"
        return text

    def run(chapter, condition, phase, after, later, minutes):
        return {
            "order": 1, "chapter": chapter, "title": "Laying Plans", "condition": condition,
            "phase": phase, "minutes": minutes, "studied": True,
            "dates": {"before": "2026-12-20", "finished": "2026-12-20", "later": "2026-12-27"},
            "before": {"items": [1, 1, 1], "written": []},
            "after": after, "later": later,
        }

    def test(items, answer):
        return {
            "items": items,
            "written": [{"index": 3, "kind": "apply", "prompt": "Apply it", "answer": answer, "app_score": 2},
                        {"index": 4, "kind": "apply", "prompt": "Apply it 2", "answer": answer, "app_score": 1},
                        {"index": 5, "kind": "explain", "prompt": "Explain", "answer": answer, "app_score": 0}],
        }

    study_a = {
        "testing": True, "tester": 1, "consented": "2026-12-20", "preference": "The lesson helped.",
        "runs": [run("I", "reading", "waiting", test([1, 1, 1, 2, 1, 0], "first answer"), None, 12)],
    }
    study_b = {
        "testing": True, "tester": 2, "consented": "2026-12-20", "preference": None,
        "runs": [run("II", "summary", "after", test([1, 1, 0, 1, 1, 1], "second answer"), None, 8)],
    }
    a, b = read(report(4, 20.0, study_a)), read(report(None, None, study_b))
    assert read("Version: 1\n") is None
    assert read(f"{MARK}\n{{edited") is None
    assert read(f"{MARK}\n[]") is None
    assert read(report(4, 20.0).replace('"seconds": 60.0', '"seconds": "x"')) is None
    assert a["facts"]["Version"] == "1.0.0-alpha.1"
    assert valid_study(study_a) and valid_study(study_b)
    assert not valid_study({"testing": True, "tester": 1, "runs": [{"order": 1}]})
    text = page([a, b])
    assert "<td>1 of 2</td><td>4</td>" in text, "one of two reached the step"
    assert "<td>2</td><td>4</td><td>2</td><td>60.0</td><td>90.0</td><td>$0.0025</td>" in text, "two testers, four runs"
    assert "<td>20.0</td><td>3.0 GB</td>" in text
    assert "Blind scores (primary)" in text and "App scores (second opinion)" in text
    assert "waiting" in text and "after" in text, "missing 7-day and stopped early are listed"
    assert "2.0" in text or "2" in text
    assert "A03 measurements" in text and "Apple M1" in text and "2.0 MB" in text
    assert "p50 0.15 s, p95 0.20 s" in text
    assert read(report(4, 20.0).replace('"failed": 1', '"failed": "x"')) is None
    split = study_a | {"preference": "one\u2028two"}
    text = report(4, 20.0, split).replace("\\u2028", "\u2028")
    assert read(text)["study"]["preference"] == "one\u2028two"
    twice = [("a.txt", read(report(4, 20.0, study_a))), ("b.txt", read(report(4, 20.0, study_a)))]
    assert one_study_each(twice) == ["a.txt"] and twice[0][1]["study"] is None
    with tempfile.TemporaryDirectory() as tmp:
        typed = pathlib.Path(tmp) / "blind-answers.json"
        for broken in ("[{,", '[{"id": "a", "score": "2"}]'):
            typed.write_text(broken, encoding="utf-8")
            try:
                old_scores(typed)
                raise AssertionError("must stop")
            except SystemExit:
                pass
    assert read(report(4, 20.0).replace('"cost_microusd": 1234', '"cost_microusd": null')) is None
    with tempfile.TemporaryDirectory() as tmp:
        try:
            write_blind(pathlib.Path(tmp), [a], {"gone": 2})
            raise AssertionError("must stop")
        except SystemExit:
            pass
    bad = read(report(1, 1.0).replace("Qwen3 4B Instruct", "<script>"))
    assert "<script>" not in page([bad])

    entries, key = blind_entries([a, b])
    assert len(entries) == 6 and len(key) == 6
    assert all("condition" not in e and "tester" not in e for e in entries), "blind file hides the condition"
    assert all("score" in e for e in entries)
    human = {(1, "I", "after", 3): 2, (1, "I", "after", 4): 1, (1, "I", "after", 5): 0}
    rows = study_rows([a], human)
    assert rows[0]["after_human"] == 6 and rows[0]["after_app"] == 6
    assert study_rows([a], {})[0]["after_human"] is None
    joined = page([a], human)
    assert "6" in joined
    with tempfile.TemporaryDirectory() as tmp:
        out_dir = pathlib.Path(tmp)
        write_blind(out_dir, [a, b], {})
        entries = json.loads((out_dir / "blind-answers.json").read_text(encoding="utf-8"))
        entries[0]["score"] = 2
        (out_dir / "blind-answers.json").write_text(json.dumps(entries), encoding="utf-8")
        joined = read_blind_scores(out_dir)
        assert len(joined) == 1 and next(iter(joined.values())) == 2
    print("check ok")


def main(args):
    if args == ["--check"]:
        return check()
    if not args or len(args) > 2:
        sys.exit(__doc__)
    folder = pathlib.Path(args[0])
    out = pathlib.Path(args[1] if len(args) == 2 else "alpha-stats.html")
    named, skipped = [], []
    for path in sorted(folder.glob("*.txt")):
        try:
            parsed = read(path.read_text(encoding="utf-8", errors="replace"))
        except OSError:
            parsed = None
        if parsed:
            named.append((path.name, parsed))
        else:
            skipped.append(path.name)
    if skipped:
        print(f"{len(skipped)} file(s) have no stats section and were left out.")
    for name, report in named:
        if report["rejected"]:
            print(f"{name}: the study data was edited or is broken and was left out.")
    for name in one_study_each(named):
        print(f"{name}: another report has the same tester number with more tests; its study was left out.")
    reports = [report for _, report in named]
    out_dir = out.parent
    existing = old_scores(out_dir / "blind-answers.json")
    human = read_blind_scores(out_dir)
    out.write_text(page(reports, human), encoding="utf-8")
    write_blind(out_dir, reports, existing)
    print(f"Wrote {out} from {len(reports)} report(s).")
    print(f"Wrote {out_dir / 'blind-answers.json'} and {out_dir / 'blind-answer-key.json'}.")


if __name__ == "__main__":
    main(sys.argv[1:])
