#!/bin/sh
# Fetch the pinned pdfium dynamic library for local development and CI.
# pdfium is BSD-3 licensed (Google/Chromium). The binary is never committed;
# the sha256 is pinned here for supply-chain integrity.
set -eu

VERSION="chromium/8206"
EXPECTED_SHA256="ab4c61ce931c799d9c53e88ab950c5f324f731a89abb6f65aa38493c56e54447"
DEST="$(cd "$(dirname "$0")/.." && pwd)/vendor/pdfium"
LIB="$DEST/lib/libpdfium.dylib"

if [ -f "$LIB" ] && [ "$(shasum -a 256 "$LIB" | awk '{print $1}')" = "$EXPECTED_SHA256" ]; then
    echo "pdfium already present and verified"
    exit 0
fi

case "$(uname -s)-$(uname -m)" in
    Darwin-arm64) ASSET="pdfium-mac-arm64.tgz" ;;
    Darwin-x86_64) ASSET="pdfium-mac-x64.tgz"; echo "x86_64 sha256 not pinned; update script" >&2; exit 1 ;;
    *) echo "unsupported platform for pinned pdfium fetch: $(uname -s)-$(uname -m)" >&2; exit 1 ;;
esac

mkdir -p "$DEST"
TMP="$(mktemp /tmp/pdfium.XXXXXX.tgz)"
trap 'rm -f "$TMP"' EXIT
curl -fsSL -o "$TMP" "https://github.com/bblanchon/pdfium-binaries/releases/download/$VERSION/$ASSET"
tar xzf "$TMP" -C "$DEST"
ACTUAL="$(shasum -a 256 "$LIB" | awk '{print $1}')"
if [ "$ACTUAL" != "$EXPECTED_SHA256" ]; then
    echo "pdfium sha256 mismatch: got $ACTUAL expected $EXPECTED_SHA256" >&2
    rm -rf "$DEST"
    exit 1
fi
echo "pdfium $VERSION verified at $LIB"
