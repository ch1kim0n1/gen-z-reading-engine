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
VOICE_VERSION = "2.0.4"
VOICE = """Local speech uses sherpa-onnx VERSION.
  sherpa-onnx, kaldi-native-fbank, kaldi-native-io, kaldi-hmm-gmm, kaldi-decoder, kaldifst, OpenFst, simple-sentencepiece: Apache-2.0
  https://github.com/k2-fsa/sherpa-onnx/tree/vVERSION
  ONNX Runtime: MIT, https://github.com/microsoft/onnxruntime
  Kiss FFT: BSD-3-Clause, https://github.com/mborgerding/kissfft
  utf8proc: MIT and Unicode data terms, https://github.com/JuliaStrings/utf8proc
  English pronunciation uses text-to-phonemes and the CMU Pronouncing Dictionary. See their notices below.
Voice models downloaded separately keep their publishers' terms.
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
    # Upstream versions from Sherpa's cmake files for the pinned native build.
    for name in ("onnxruntime", "kissfft", "utf8proc"):
        notice = (ROOT / "scripts/licenses" / f"{name}.txt").read_text().strip()
        shared.setdefault(notice, []).append(name)
    pdfium = ROOT / "vendor/pdfium/licenses"
    for f in sorted(pdfium.iterdir()):
        shared.setdefault(f.read_text(errors="replace").strip(), []).append(f"pdfium ({f.stem})")
    out.append("PDFium, https://pdfium.googlesource.com/pdfium. Its license and those of the code inside it are below.")
    for text, users in shared.items():
        out += ["", "=" * 80, "Used by: " + ", ".join(users), "=" * 80, "", text]
    result = "\n".join(out) + "\n"
    for must in ("ZETETIC", "Carnegie Mellon University", "Mark Borgerding", "Public Software Group", "PDFium"):
        assert must in result, f"no license for {must}"
    (ROOT / "THIRD-PARTY-NOTICES.txt").write_text(result)
    print(f"{len(entries)} libraries, {len(shared)} license texts")


main()
