#!/usr/bin/env python3
"""Builds the alpha study's copy of The Art of War (ADR 0022).

Usage: python3 -I scripts/study-book.py GUTENBERG_132.epub OUT.epub

Takes the Project Gutenberg EPUB of eBook 132 and keeps only Lionel Giles's
own pages: his preface, the introduction and the thirteen chapters. The
Gutenberg header, licence, producer's preface, cover and every mention of
the name are left out, as the Gutenberg licence asks of a copy that is not
distributed under its name. The translation itself is public domain.
"""

import re
import sys
import zipfile
from html import escape

# Giles's preface (2), the introduction (3 to 8) and Chapters I to XIII (9 to 21).
KEEP = range(2, 22)
STYLE = "book.css"


def pages(src):
    names = {int(m.group(1)): n for n in src.namelist() if (m := re.search(r"-h-(\d+)\.htm\.xhtml$", n))}
    for i in KEEP:
        body = src.read(names[i]).decode("utf-8")
        body = re.sub(r'\s*<meta name="generator"[^>]*/>', "", body)
        body = re.sub(r'href="[^"]*\.css"', f'href="{STYLE}"', body)
        # One stylesheet link is enough.
        body = re.sub(rf'(<link[^>]*href="{STYLE}"[^>]*/>)(\s*<link[^>]*href="{STYLE}"[^>]*/>)+', r"\1", body)
        body = re.sub(r'\s*<link href="[^"]*cover[^"]*"[^>]*/>', "", body)
        # The eBook's note about its cover, which is not shipped.
        body = re.sub(r'<div style="[^"]*">\s*<div[^>]*><b>Transcriber’s Notes</b></div>.*?</ul>\s*</div>', "", body, flags=re.S)
        title = re.sub(r"<[^>]+>|\s+", " ", re.search(r"<h[12][^>]*>(.*?)</h[12]>", body, re.S).group(1)).strip()
        yield f"p{i:02d}.xhtml", title, body


def build(src_path, out_path):
    src = zipfile.ZipFile(src_path)
    css = src.read("OEBPS/1.css")
    kept = list(pages(src))
    nav = "\n".join(f'<li><a href="{n}">{escape(t)}</a></li>' for n, t, _ in kept)
    manifest = "\n".join(
        f'<item id="p{i}" href="{n}" media-type="application/xhtml+xml"/>' for i, (n, _, _) in enumerate(kept)
    )
    spine = "\n".join(f'<itemref idref="p{i}"/>' for i in range(len(kept)))
    opf = f"""<?xml version="1.0" encoding="utf-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id">
<metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
<dc:identifier id="id">urn:gen-z-reading-engine:alpha-study:art-of-war</dc:identifier>
<dc:title>The Art of War</dc:title>
<dc:creator>Sun Tzu</dc:creator>
<dc:contributor>Lionel Giles</dc:contributor>
<dc:language>en</dc:language>
<dc:rights>Public domain. Translation by Lionel Giles, 1910.</dc:rights>
<meta property="dcterms:modified">2026-12-20T00:00:00Z</meta>
</metadata>
<manifest>
<item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>
<item id="css" href="{STYLE}" media-type="text/css"/>
{manifest}
</manifest>
<spine>
{spine}
</spine>
</package>
"""
    nav_doc = f"""<?xml version="1.0" encoding="utf-8"?>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops" lang="en">
<head><title>The Art of War</title></head>
<body><nav epub:type="toc"><ol>
{nav}
</ol></nav></body>
</html>
"""
    container = """<?xml version="1.0"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
<rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles>
</container>
"""
    with zipfile.ZipFile(out_path, "w") as out:
        # The mimetype entry comes first and is stored, as EPUB requires.
        out.writestr("mimetype", "application/epub+zip", compress_type=zipfile.ZIP_STORED)
        put = lambda name, data: out.writestr(name, data, compress_type=zipfile.ZIP_DEFLATED)
        put("META-INF/container.xml", container)
        put("OEBPS/content.opf", opf)
        put("OEBPS/nav.xhtml", nav_doc)
        put(f"OEBPS/{STYLE}", css)
        for name, _, body in kept:
            put(f"OEBPS/{name}", body)
    return kept


def check(out_path):
    book = zipfile.ZipFile(out_path)
    for name in book.namelist():
        assert b"gutenberg" not in book.read(name).lower(), name
        assert "transcriber" not in book.read(name).decode("utf-8").lower(), name
    nav = book.read("OEBPS/nav.xhtml").decode("utf-8")
    chapters = re.findall(r">Chapter ([IVX]+)\.", nav)
    assert chapters == "I II III IV V VI VII VIII IX X XI XII XIII".split(), chapters


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    kept = build(sys.argv[1], sys.argv[2])
    check(sys.argv[2])
    print(f"{len(kept)} pages, no Gutenberg marks: {sys.argv[2]}")
