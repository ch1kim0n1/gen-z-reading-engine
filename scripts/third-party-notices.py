#!/usr/bin/env python3
"""Write THIRD-PARTY-NOTICES.txt: the license of every library inside the app.

Run after changing dependencies, with ui/node_modules installed and pdfium fetched:
    python3 scripts/third-party-notices.py
"""
import json
import pathlib
import subprocess

ROOT = pathlib.Path(__file__).resolve().parent.parent
NAMES = ("LICENSE", "LICENCE", "COPYING", "NOTICE", "UNLICENSE", "COPYRIGHT")
# Libraries inside the prebuilt sherpa-onnx archive, which carries no license files of its own.
VOICE = """The voice features link a prebuilt sherpa-onnx library. It contains:
  sherpa-onnx, kaldi-native-fbank, kaldi-decoder, kaldifst, OpenFst, simple-sentencepiece: Apache-2.0, https://github.com/k2-fsa/sherpa-onnx
  ONNX Runtime: MIT, Copyright (c) Microsoft Corporation, https://github.com/microsoft/onnxruntime
  espeak-ng: GPL-3.0-or-later, https://github.com/espeak-ng/espeak-ng
  piper-phonemize: MIT, Copyright (c) 2023 Michael Hansen, https://github.com/rhasspy/piper-phonemize
The GPL-3.0 text is at https://www.gnu.org/licenses/gpl-3.0.txt. Section 13 of the AGPL-3.0,
the license of this app (LICENSE.txt), allows the two to be combined.
"""


def texts(folder):
    found = [f for f in sorted(folder.iterdir()) if f.is_file() and f.name.upper().startswith(NAMES)]
    return [f.read_text(errors="replace").strip() for f in found]


def crates():
    """Crates linked into the desktop app on any platform; build and test tools are left out."""
    meta = json.loads(subprocess.check_output(["cargo", "metadata", "--format-version", "1", "--locked"], cwd=ROOT))
    packages = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    todo, seen = [i for i, p in packages.items() if p["name"] == "gzre-desktop"], set()
    while todo:
        at = todo.pop()
        if at not in seen:
            seen.add(at)
            todo += [d["pkg"] for d in nodes[at]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
    for p in (packages[i] for i in seen):
        if p["source"]:
            by = ", ".join(p["authors"])
            yield f"{p['name']} {p['version']}", p["license"], p["repository"] or "", by, texts(pathlib.Path(p["manifest_path"]).parent)


def npm():
    lock = json.loads((ROOT / "ui/package-lock.json").read_text())
    for path, p in lock["packages"].items():
        if path and not p.get("dev") and not p.get("optional"):
            name = path.split("node_modules/")[-1]
            yield f"{name} {p['version']}", p.get("license"), f"https://www.npmjs.com/package/{name}", "", texts(ROOT / "ui" / path)


def main():
    entries = sorted([*crates(), *npm()])
    assert len(entries) > 300, "dependencies are missing: install ui/node_modules and fetch crates first"
    shared = {}  # license text -> the libraries that use it, so each text appears once
    out = ["Third-party software in Gen Z Reading Engine", "", "Libraries and their licenses", ""]
    for name, kind, url, by, found in entries:
        out.append(f"{name}: {kind}. {url}" + (f" By {by}." if by and not found else ""))
        for text in found:
            shared.setdefault(text, []).append(name)
    out += ["", "Voice", "", VOICE, "PDF rendering", ""]
    pdfium = ROOT / "vendor/pdfium/licenses"
    for f in sorted(pdfium.iterdir()):
        shared.setdefault(f.read_text(errors="replace").strip(), []).append(f"pdfium ({f.stem})")
    out.append("PDFium, https://pdfium.googlesource.com/pdfium. Its license and those of the code inside it are below.")
    for text, users in shared.items():
        out += ["", "=" * 80, "Used by: " + ", ".join(users), "=" * 80, "", text]
    (ROOT / "THIRD-PARTY-NOTICES.txt").write_text("\n".join(out) + "\n")
    print(f"{len(entries)} libraries, {len(shared)} license texts")


main()
