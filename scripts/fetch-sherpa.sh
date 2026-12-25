#!/bin/sh
# Fetch the pinned sherpa-onnx static library that the voice code links.
# Without this, the sherpa-onnx-sys build script downloads it and checks nothing.
# Then build with SHERPA_ONNX_ARCHIVE_DIR="<this checkout>/vendor/sherpa".
set -eu

VERSION="2.0.4" # the version of the sherpa-onnx crate in crates/desktop/Cargo.toml
ROOT="$(cd "$(dirname "$0")/.." && pwd)"

case "$(uname -s)-$(uname -m)" in
    Darwin-arm64)
        ASSET="sherpa-onnx-v$VERSION-osx-arm64-static-lib.tar.bz2"
        EXPECTED_SHA256="9ad41dac6b0dec78a6750a494eb596c9eadce91e0f232bfe1b361b1ced7cd25e" ;;
    Darwin-x86_64)
        ASSET="sherpa-onnx-v$VERSION-osx-x64-static-lib.tar.bz2"
        EXPECTED_SHA256="70a47de34c8a1708d80720940b3f197fefef690fd6837e1cbb1772527041a9a2" ;;
    MINGW*-x86_64|MSYS*-x86_64|CYGWIN*-x86_64)
        ASSET="sherpa-onnx-v$VERSION-win-x64-static-MT-Release-lib.tar.bz2"
        EXPECTED_SHA256="e20324f24f74efd6977b7b17bd21f0304e019c49f57f03fc81b40302c29a2be3" ;;
    *) echo "sherpa-onnx sha256 not pinned for $(uname -s)-$(uname -m); update this script" >&2; exit 1 ;;
esac

grep -q "sherpa-onnx = \"=$VERSION\"" "$ROOT/crates/desktop/Cargo.toml" ||
    { echo "scripts/fetch-sherpa.sh is pinned to $VERSION, the crate is not" >&2; exit 1; }

FILE="$ROOT/vendor/sherpa/$ASSET"
sha256() {
    if command -v shasum >/dev/null 2>&1; then shasum -a 256 "$1"; else sha256sum "$1"; fi | awk '{print $1}'
}

# The crate prefers SHERPA_ONNX_LIB_DIR even when a checked archive is present.
if [ "${SHERPA_ONNX_LIB_DIR+x}" = x ]; then
    echo "Unset SHERPA_ONNX_LIB_DIR before using the pinned archive." >&2
    exit 1
fi

if [ ! -f "$FILE" ] || [ "$(sha256 "$FILE")" != "$EXPECTED_SHA256" ]; then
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
fi

# The Rust dependency list cannot see libraries inside the native archive.
members=$(tar -tf "$FILE")
if printf '%s\n' "$members" | grep -Ei 'espeak|piper[_-]?phonemize'; then
    echo "Unexpected voice library in $ASSET" >&2
    exit 1
fi
echo "sherpa-onnx $VERSION verified at $FILE"
