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
# The two commits are in its cmake folder; check them when the version changes.
VOICE_VERSION = "1.13.8"
VOICE = """The voice features link a prebuilt sherpa-onnx library. It contains:
  sherpa-onnx, kaldi-native-fbank, kaldi-decoder, kaldifst, OpenFst, simple-sentencepiece: Apache-2.0, https://github.com/k2-fsa/sherpa-onnx
  ONNX Runtime: MIT, Copyright (c) Microsoft Corporation, https://github.com/microsoft/onnxruntime
  espeak-ng: GPL-3.0-or-later, https://github.com/espeak-ng/espeak-ng
  piper-phonemize: MIT, Copyright (c) 2023 Michael Hansen, https://github.com/rhasspy/piper-phonemize
Section 13 of the AGPL-3.0, the license of this app (LICENSE.txt), allows it to be combined with
GPL-3.0 code. The GPL-3.0 text is below. The source that sherpa-onnx VERSION builds from:
  https://github.com/k2-fsa/sherpa-onnx/tree/vVERSION
  https://github.com/csukuangfj/espeak-ng/tree/ed530aa113046142eb5115cf2fc9157854d0ffe1
  https://github.com/csukuangfj/piper-phonemize/tree/f3ff95afc03640bc1399e113e83361192a2fafb4
Source of this app: https://github.com/ch1kim0n1/gen-z-reading-engine
"""


FONT = "XCharter 1.26, an extension of Bitstream Charter, https://ctan.org/pkg/xcharter. Its license is below."


def texts(folder):
    found = [f for f in sorted(folder.iterdir()) if f.is_file() and f.name.upper().startswith(NAMES)]
    return [f.read_text(errors="replace").strip() for f in found]


def linked(dep, name):
    """A normal dependency, or a -src crate: its C code is compiled in, though Cargo calls it a build tool."""
    return any(k["kind"] is None or (k["kind"] == "build" and name.endswith("-src")) for k in dep["dep_kinds"])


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
            todo += [d["pkg"] for d in nodes[at]["deps"] if linked(d, packages[d["pkg"]]["name"])]
    for p in (packages[i] for i in seen):
        if p["source"]:
            by, folder = ", ".join(p["authors"]), pathlib.Path(p["manifest_path"]).parent
            found = texts(folder)
            if p["name"].endswith("-src"):
                found += [t for inner in sorted(folder.iterdir()) if inner.is_dir() for t in texts(inner)]
            yield f"{p['name']} {p['version']}", p["license"], p["repository"] or "", by, found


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
    assert any(name == f"sherpa-onnx-sys {VOICE_VERSION}" for name, *_ in entries), "sherpa-onnx changed: check VOICE"
    out += ["", "Voice", "", VOICE.replace("VERSION", VOICE_VERSION), "Font", "", FONT, "", "PDF rendering", ""]
    shared.setdefault((ROOT / "ui/src/fonts/LICENSE.txt").read_text().strip(), []).append("XCharter")
    shared.setdefault((ROOT / "scripts/licenses/GPL-3.0.txt").read_text().strip(), []).append("espeak-ng (GPL-3.0-or-later)")
    pdfium = ROOT / "vendor/pdfium/licenses"
    for f in sorted(pdfium.iterdir()):
        shared.setdefault(f.read_text(errors="replace").strip(), []).append(f"pdfium ({f.stem})")
    out.append("PDFium, https://pdfium.googlesource.com/pdfium. Its license and those of the code inside it are below.")
    for text, users in shared.items():
        out += ["", "=" * 80, "Used by: " + ", ".join(users), "=" * 80, "", text]
    result = "\n".join(out) + "\n"
    for must in ("ZETETIC", "espeak-ng", "PDFium"):
        assert must in result, f"no license for {must}"
    (ROOT / "THIRD-PARTY-NOTICES.txt").write_text(result)
    print(f"{len(entries)} libraries, {len(shared)} license texts")


main()
