#!/bin/sh
# Verify a macOS executable before distribution. A stripped or unreadable
# symbol table cannot establish that the intended voice code was linked.
set -eu
binary=${1:?expected the path to gzre-desktop}
symbols=$(mktemp)
trap 'rm -f "$symbols"' EXIT
nm -g "$binary" > "$symbols"
otool -L "$binary" >> "$symbols"
if grep -Ei 'espeak(_|ng|-ng)|piper[_-]?phonemize' "$symbols"; then
    echo "Found a legacy speech dependency in $binary" >&2
    exit 1
fi
for symbol in SherpaOnnxOfflineTtsGenerateWithConfig SherpaOnnxDecodeOfflineStream; do
    grep -q " T _${symbol}$" "$symbols" || {
        echo "Could not verify $symbol in $binary" >&2
        exit 1
    }
done
echo "Verified speech synthesis and recognition without eSpeak NG in $binary"
