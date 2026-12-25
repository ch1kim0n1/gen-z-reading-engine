#!/bin/sh
# Fetch the pinned sherpa-onnx static library that the voice code links.
# Without this, the sherpa-onnx-sys build script downloads it and checks nothing.
# Then build with SHERPA_ONNX_ARCHIVE_DIR="<this checkout>/vendor/sherpa".
set -eu

VERSION="1.13.8" # the version of the sherpa-onnx crate in crates/desktop/Cargo.toml
ROOT="$(cd "$(dirname "$0")/.." && pwd)"

case "$(uname -s)-$(uname -m)" in
    Darwin-arm64)
        ASSET="sherpa-onnx-v$VERSION-osx-arm64-static-lib.tar.bz2"
        EXPECTED_SHA256="9091bf160dc7fdacedbc906b212badf53c2993f4e5277a0e03998e96c31d60da" ;;
    MINGW*-x86_64|MSYS*-x86_64|CYGWIN*-x86_64)
        ASSET="sherpa-onnx-v$VERSION-win-x64-static-MT-Release-lib.tar.bz2"
        EXPECTED_SHA256="56ffcf3c454c1f14f7bc9887286cc8143e7e542dc632804e1c447d5f8d534eaf" ;;
    *) echo "sherpa-onnx sha256 not pinned for $(uname -s)-$(uname -m); update this script" >&2; exit 1 ;;
esac

grep -q "sherpa-onnx = \"=$VERSION\"" "$ROOT/crates/desktop/Cargo.toml" ||
    { echo "scripts/fetch-sherpa.sh is pinned to $VERSION, the crate is not" >&2; exit 1; }

FILE="$ROOT/vendor/sherpa/$ASSET"
sha256() {
    if command -v shasum >/dev/null 2>&1; then shasum -a 256 "$1"; else sha256sum "$1"; fi | awk '{print $1}'
}

if [ -f "$FILE" ] && [ "$(sha256 "$FILE")" = "$EXPECTED_SHA256" ]; then
    echo "sherpa-onnx already present and verified"
    exit 0
fi

mkdir -p "$ROOT/vendor/sherpa"
TMP="$FILE.download"
trap 'rm -f "$TMP"' EXIT
curl -fsSL -o "$TMP" "https://github.com/k2-fsa/sherpa-onnx/releases/download/v$VERSION/$ASSET"
ACTUAL="$(sha256 "$TMP")"
if [ "$ACTUAL" != "$EXPECTED_SHA256" ]; then
    echo "sherpa-onnx sha256 mismatch: got $ACTUAL expected $EXPECTED_SHA256" >&2
    exit 1
fi
mv "$TMP" "$FILE"
trap - EXIT
echo "sherpa-onnx $VERSION verified at $FILE"
