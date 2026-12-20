#!/bin/sh
# Pack an app for updates and sign it (ADR 0020):
#   scripts/pack-update.sh <path of the .app> <version> <folder>
# Needs GZRE_UPDATE_SIGNING_KEY, see release-macos.sh. Both files go on the release page.
set -eu
APP="$1" VERSION="$2" OUT="$3"
TAURI="$(cd "$(dirname "$0")/.." && pwd)/ui/node_modules/.bin/tauri"

SAYS="$("$APP/Contents/MacOS/gzre-desktop" --version)"
[ "$SAYS" = "$VERSION" ] || { echo "The app says it is version $SAYS, not $VERSION" >&2; exit 1; }

# The signature covers this name, and the app refuses any other name for this version.
FILE="$OUT/Reading-Engine-$VERSION-mac-arm64.app.tar.gz"
COPYFILE_DISABLE=1 tar -czf "$FILE" -C "$(dirname "$APP")" "$(basename "$APP")"
"$TAURI" signer sign -f "$GZRE_UPDATE_SIGNING_KEY" "$FILE" > /dev/null
ls -l "$FILE" "$FILE.sig"
