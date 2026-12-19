"""Builds the brand kit from one drawing: logo SVGs, app icon PNGs, Windows .ico,
macOS .icns, the macOS installer picture and the UI sounds.

    python brand/build.py

Needs Pillow and the Tauri CLI already in ui/node_modules (npm install in ui/).
The installer picture also needs rsvg-convert (brew install librsvg) and a Mac.
Everything in brand/logo, brand/png, brand/dmg, brand/sounds and crates/desktop/icons is
generated: change this file, not the outputs.
"""
import math
import shutil
import struct
import subprocess
import sys
import tempfile
import wave
from pathlib import Path

from PIL import Image

HERE = Path(__file__).parent
ROOT = HERE.parent
LOGO, PNG, SOUNDS = HERE / "logo", HERE / "png", HERE / "sounds"
ICONS = ROOT / "crates" / "desktop" / "icons"
UI_PUBLIC = ROOT / "ui" / "public"
UI_ASSETS = ROOT / "ui" / "src" / "assets" / "brand"

# Palette, see README.md.
NIGHT_TOP, NIGHT_BOTTOM = "#2E2470", "#120E2E"  # app icon background
PAPER = "#F6F2FF"  # the book on dark
INK = "#1E1650"  # the book on light
AMBER_DARK, AMBER_LIGHT = "#FFC56B", "#E08A0B"  # orbit, ribbon, planet
AMBER_TOP, AMBER_BOTTOM = "#FFE29A", "#FFB547"  # orbit gradient on the icon

TILT = "rotate(-22 50 50)"


def mark(book, ring, small=False, uid="m"):
    """The mark on a 100 x 100 grid: a book, its ribbon, an orbit that passes
    behind the book at the top and in front at the bottom, and a planet.
    `small` is the 16 to 32 px cut: no spine groove or ribbon, a heavier orbit."""
    ry, width, gap = (14, 9, 18) if small else (13, 5.5, 12)
    orbit = f'<ellipse cx="50" cy="50" rx="44" ry="{ry}" fill="none" stroke="{{c}}" stroke-width="{{w}}" transform="{TILT}"/>'
    front = f'<g clip-path="url(#{uid}-front)">{{}}</g>'
    if small:
        body = f'<rect x="30" y="12" width="40" height="76" rx="8" fill="{book}"/>'
        planet = ""
    else:
        body = (
            f'<path fill-rule="evenodd" fill="{book}" d="M38 16 H62 A6 6 0 0 1 68 22 V78 A6 6 0 0 1 62 84 H38 '
            'A6 6 0 0 1 32 78 V22 A6 6 0 0 1 38 16 Z M38.5 16 V84 H40.5 V16 Z"/>'
            f'<path fill="{ring}" d="M55 84 H62 V93 L58.5 90 L55 93 Z"/>'
        )
        planet = f'<circle cx="90.5" cy="33.5" r="6.5" fill="{ring}"/>'
    return (
        f'<defs><clipPath id="{uid}-front"><rect x="-30" y="50" width="160" height="80" transform="{TILT}"/></clipPath>'
        f'<mask id="{uid}-gap" maskUnits="userSpaceOnUse" x="0" y="0" width="100" height="100">'
        '<rect width="100" height="100" fill="#fff"/>'
        + front.format(orbit.format(c="#000", w=gap))
        + "</mask></defs>"
        + orbit.format(c=ring, w=width)
        + f'<g mask="url(#{uid}-gap)">{body}</g>'
        + front.format(orbit.format(c=ring, w=width))
        + planet
    )


def svg(inner, size=100):
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {size} {size}">{inner}</svg>\n'


def app_icon(small=False):
    """1024 canvas, 824 body with Apple's grid inset of 100 and a rounded corner."""
    grad = (
        f'<defs><linearGradient id="bg" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{NIGHT_TOP}"/>'
        f'<stop offset="1" stop-color="{NIGHT_BOTTOM}"/></linearGradient>'
        f'<linearGradient id="amber" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{AMBER_TOP}"/>'
        f'<stop offset="1" stop-color="{AMBER_BOTTOM}"/></linearGradient></defs>'
    )
    # Small sizes fill more of the tile so the mark stays readable.
    inset, side, pad = (40, 944, 150) if small else (100, 824, 212)
    radius = side * 0.2247
    tile = (
        f'<rect x="{inset}" y="{inset}" width="{side}" height="{side}" rx="{radius:.0f}" fill="url(#bg)"/>'
        f'<rect x="{inset + 1.5}" y="{inset + 1.5}" width="{side - 3}" height="{side - 3}" rx="{radius:.0f}" '
        'fill="none" stroke="#fff" stroke-opacity="0.14" stroke-width="3"/>'
    )
    s = 1024 - 2 * pad
    inner = f'<g transform="translate({pad} {pad}) scale({s / 100})">{mark(PAPER, "url(#amber)", small)}</g>'
    return svg(grad + tile + inner, 1024)


def logos():
    LOGO.mkdir(exist_ok=True)
    for name, book, ring in [
        ("mark-on-dark", PAPER, AMBER_DARK),
        ("mark-on-light", INK, AMBER_LIGHT),
        ("mark-mono-white", "#FFFFFF", "#FFFFFF"),
        ("mark-mono-black", "#000000", "#000000"),
    ]:
        (LOGO / f"{name}.svg").write_text(svg(mark(book, ring)), encoding="utf-8")
        (LOGO / f"{name}-small.svg").write_text(svg(mark(book, ring, small=True)), encoding="utf-8")
    # For the app: the book follows the text color, so it fits dark and light covers.
    UI_ASSETS.mkdir(parents=True, exist_ok=True)
    (UI_ASSETS / "mark.svg").write_text(svg(mark("currentColor", "var(--brand-amber, #FFC56B)", uid="brand")), encoding="utf-8")
    (LOGO / "app-icon.svg").write_text(app_icon(), encoding="utf-8")
    (LOGO / "app-icon-small.svg").write_text(app_icon(small=True), encoding="utf-8")


def tauri_icon(source, out, sizes=None):
    """Renders SVG to PNG with the Tauri CLI (resvg inside)."""
    cmd = ["npx", "tauri", "icon", str(source), "-o", str(out)] + (["-p", ",".join(map(str, sizes))] if sizes else [])
    subprocess.run(cmd, cwd=ROOT / "ui", check=True, shell=sys.platform == "win32", stdout=subprocess.DEVNULL)


def icons():
    """App icons. Tauri makes the full set from the large drawing, then the .ico
    is rebuilt so 16 to 32 px use the small cut."""
    tauri_icon(LOGO / "app-icon.svg", ICONS)
    for extra in ["android", "ios"]:
        shutil.rmtree(ICONS / extra, ignore_errors=True)
    for f in ICONS.glob("Square*Logo.png"):
        f.unlink()
    (ICONS / "StoreLogo.png").unlink(missing_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        tauri_icon(LOGO / "app-icon-small.svg", tmp / "s", [16, 24, 32])
        tauri_icon(LOGO / "app-icon.svg", tmp / "l", [48, 64, 256])
        frames = [Image.open(tmp / "s" / f"{n}x{n}.png") for n in (16, 24, 32)]
        frames += [Image.open(tmp / "l" / f"{n}x{n}.png") for n in (48, 64, 256)]
        frames[-1].save(ICONS / "icon.ico", format="ICO", sizes=[f.size for f in frames], append_images=frames[:-1])
    PNG.mkdir(exist_ok=True)
    tauri_icon(LOGO / "app-icon.svg", PNG, [180, 512, 1024])
    for n in (180, 512, 1024):
        (PNG / f"{n}x{n}.png").replace(PNG / f"app-icon-{n}.png")
    tauri_icon(LOGO / "mark-on-dark.svg", PNG, [512])
    (PNG / "512x512.png").replace(PNG / "mark-on-dark-512.png")
    tauri_icon(LOGO / "mark-on-light.svg", PNG, [512])
    (PNG / "512x512.png").replace(PNG / "mark-on-light-512.png")
    UI_PUBLIC.mkdir(exist_ok=True)
    shutil.copy(LOGO / "app-icon-small.svg", UI_PUBLIC / "favicon.svg")


# ---------------------------------------------------------------- installer

def installer():
    """The macOS installer window (night chart colors, docs/design/DESIGN-SYSTEM.md).
    Finder draws the icons at (180, 190) and (480, 190), as set in
    crates/desktop/tauri.macos.conf.json, and writes their names in black or white
    by the system's appearance, so each name stands on a plate that fits both."""
    if sys.platform != "darwin":
        return  # tiffutil and the Charter typeface come with macOS
    dots = "".join(f'<circle cx="{278 + i * 18}" cy="{190 - 16 * math.sin(math.pi * i / 5):.1f}" r="3.5" fill="#F3BE55"/>' for i in range(5))
    stars = "".join(f'<circle cx="{x}" cy="{y}" r="{r}" fill="#B9BEC7" opacity="0.5"/>' for x, y, r in
                    [(40, 60, 1.2), (96, 120, .9), (590, 44, 1.4), (628, 150, 1), (330, 110, 1), (36, 300, 1), (618, 290, 1.3), (330, 268, .9), (560, 92, .8)])
    plates = "".join(f'<rect x="{x - 88}" y="259" width="176" height="25" rx="4" fill="#6B7688"/>' for x in (180, 480))
    art = f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 660 460">
<rect width="660" height="460" fill="#0C1421"/>
<g fill="none" stroke="#19202F">{"".join(f'<circle cx="520" cy="-120" r="{r}"/>' for r in (170, 290, 410, 530, 650))}</g>
{stars}{plates}{dots}<path d="M372 182l10 8l-10 8" fill="none" stroke="#F3BE55" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"/>
<text x="330" y="66" text-anchor="middle" font-family="Charter" font-weight="bold" font-size="26" fill="#EEF0F4">Drag the app onto Applications</text>
<path d="M60 318H600" stroke="#2F3745"/>
<g text-anchor="middle" font-family="Helvetica Neue" font-size="13.5" fill="#B9BEC7">
<text x="330" y="348">The first time you open it, macOS says it cannot check the app. Press Done or Cancel.</text>
<text x="330" y="370">Then go to System Settings, Privacy &amp; Security, and choose Open Anyway.</text></g></svg>'''
    out = HERE / "dmg"
    out.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        source = Path(tmp) / "background.svg"
        source.write_text(art, encoding="utf-8")
        sizes = []
        for scale in (1, 2):
            png, tiff = Path(tmp) / f"{scale}.png", Path(tmp) / f"{scale}.tiff"
            subprocess.run(["rsvg-convert", "-w", str(660 * scale), str(source), "-o", str(png)], check=True)
            Image.open(png).convert("RGB").save(tiff, dpi=(72 * scale, 72 * scale))
            sizes.append(str(tiff))
        # One file for both screens: Finder picks the sharp one on Retina.
        subprocess.run(["tiffutil", "-cathidpicheck", *sizes, "-out", str(out / "background.tiff")], check=True, stderr=subprocess.DEVNULL)


# ---------------------------------------------------------------- sounds

RATE = 44100


def tone(freq, start, length, gain, partials=((1, 1.0), (2, 0.25), (3, 0.08))):
    """A soft bell: a few partials, a 4 ms attack and an exponential decay."""
    out = []
    for i in range(int(length * RATE)):
        t = i / RATE
        env = min(1, t / 0.004) * math.exp(-t * 6 / length)
        out.append(gain * env * sum(a * math.sin(2 * math.pi * freq * k * t) for k, a in partials))
    return start, out


def write(name, notes, total):
    buf = [0.0] * int(total * RATE)
    for start, samples in notes:
        o = int(start * RATE)
        for i, v in enumerate(samples):
            if o + i < len(buf):
                buf[o + i] += v
    fade = int(0.01 * RATE)  # no click at the end
    for i in range(fade):
        buf[-1 - i] *= i / fade
    with wave.open(str(SOUNDS / f"{name}.wav"), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(RATE)
        w.writeframes(b"".join(struct.pack("<h", int(max(-1, min(1, v)) * 32767)) for v in buf))
    shutil.copy(SOUNDS / f"{name}.wav", UI_ASSETS / f"{name}.wav")


def sounds():
    """Three sounds, quiet and short, each with one meaning (see README)."""
    SOUNDS.mkdir(exist_ok=True)
    # done: a concept is complete. A rising fifth, E6 then B6.
    write("done", [tone(1318.5, 0, 0.5, 0.22), tone(1975.5, 0.09, 0.6, 0.18)], 0.75)
    # saved: a highlight, note or label is kept. One soft tick.
    write("saved", [tone(1760, 0, 0.12, 0.2, ((1, 1.0), (2, 0.1)))], 0.15)
    # ready: a long task finished (a book is read in, a map or lesson is ready). Two even notes, G5 and D6.
    write("ready", [tone(784, 0, 0.45, 0.2), tone(1174.7, 0.14, 0.55, 0.18)], 0.75)


if __name__ == "__main__":
    logos()
    icons()
    installer()
    sounds()
    print("brand kit built")
