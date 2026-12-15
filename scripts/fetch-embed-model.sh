#!/bin/sh
# Fetch the pinned nomic-embed-text-v1.5 embedding model (GGUF, Q4_K_M).
# Apache-2.0 licensed (nomic-ai). The binary is never committed; sha256 pinned
# for supply-chain integrity, same contract as fetch-pdfium.sh.
set -eu

EXPECTED_SHA256="d4e388894e09cf3816e8b0896d81d265b55e7a9fff9ab03fe8bf4ef5e11295ac"
DEST="$(cd "$(dirname "$0")/.." && pwd)/vendor/embed-models"
MODEL="$DEST/nomic-embed-text-v1.5.Q4_K_M.gguf"

if [ -f "$MODEL" ] && [ "$(shasum -a 256 "$MODEL" | awk '{print $1}')" = "$EXPECTED_SHA256" ]; then
    echo "embedding model already present and verified"
    exit 0
fi

mkdir -p "$DEST"
TMP="$(mktemp /tmp/embed-model.XXXXXX.gguf)"
trap 'rm -f "$TMP"' EXIT
curl -fsSL -o "$TMP" "https://huggingface.co/nomic-ai/nomic-embed-text-v1.5-GGUF/resolve/main/nomic-embed-text-v1.5.Q4_K_M.gguf"
ACTUAL="$(shasum -a 256 "$TMP" | awk '{print $1}')"
if [ "$ACTUAL" != "$EXPECTED_SHA256" ]; then
    echo "embedding model sha256 mismatch: got $ACTUAL expected $EXPECTED_SHA256" >&2
    exit 1
fi
mv "$TMP" "$MODEL"
trap - EXIT
echo "embedding model verified at $MODEL"
