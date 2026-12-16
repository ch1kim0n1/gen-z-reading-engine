#!/bin/sh
# Fetch the pinned pdfium dynamic library for local development and CI.
# pdfium is BSD-3 licensed (Google/Chromium). The binary is never committed;
# the sha256 is pinned here for supply-chain integrity.
set -eu

VERSION="chromium/8206"
DEST="$(cd "$(dirname "$0")/.." && pwd)/vendor/pdfium"

sha256() {
    if command -v shasum >/dev/null 2>&1; then shasum -a 256 "$1"; else sha256sum "$1"; fi | awk '{print $1}'
}

case "$(uname -s)-$(uname -m)" in
    Darwin-arm64)
        ASSET="pdfium-mac-arm64.tgz"
        LIB="$DEST/lib/libpdfium.dylib"
        EXPECTED_SHA256="ab4c61ce931c799d9c53e88ab950c5f324f731a89abb6f65aa38493c56e54447" ;;
    Darwin-x86_64) echo "x86_64 sha256 not pinned; update script" >&2; exit 1 ;;
    MINGW*-x86_64|MSYS*-x86_64|CYGWIN*-x86_64)
        ASSET="pdfium-win-x64.tgz"
        LIB="$DEST/bin/pdfium.dll"
        EXPECTED_SHA256="6cf559f7cfc9b780802a2416494b3b3043f67be8e09b08037a3b35e6a7002f8b" ;;
    *) echo "unsupported platform for pinned pdfium fetch: $(uname -s)-$(uname -m)" >&2; exit 1 ;;
esac

if [ -f "$LIB" ] && [ "$(sha256 "$LIB")" = "$EXPECTED_SHA256" ]; then
    echo "pdfium already present and verified"
    exit 0
fi

mkdir -p "$DEST"
TMP="$DEST/download.tgz"
trap 'rm -f "$TMP"' EXIT
curl -fsSL -o "$TMP" "https://github.com/bblanchon/pdfium-binaries/releases/download/$VERSION/$ASSET"
(cd "$DEST" && tar xzf download.tgz)
ACTUAL="$(sha256 "$LIB")"
if [ "$ACTUAL" != "$EXPECTED_SHA256" ]; then
    echo "pdfium sha256 mismatch: got $ACTUAL expected $EXPECTED_SHA256" >&2
    rm -rf "$DEST"
    exit 1
fi
echo "pdfium $VERSION verified at $LIB"
