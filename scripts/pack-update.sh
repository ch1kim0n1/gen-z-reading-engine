#!/bin/sh
# Pack an app for updates and sign it (ADR 0020):
#   scripts/pack-update.sh <path of the .app or installed app folder> <version> <folder>
# Needs GZRE_UPDATE_SIGNING_KEY, see release-macos.sh. Both files go on the release page.
set -eu
APP="$1" VERSION="$2" OUT="$3"
TAURI="$(cd "$(dirname "$0")/.." && pwd)/ui/node_modules/.bin/tauri"

case "$(uname -s)" in
    MINGW*|MSYS*|CYGWIN*) WINDOWS=1 ;;
    *) WINDOWS= ;;
esac

if [ -n "$WINDOWS" ]; then
    APP="$(cygpath -u "$APP")"
    OUT="$(cygpath -u "$OUT")"
    SAYS="$("$APP/gzre-desktop.exe" --version)"
else
    SAYS="$("$APP/Contents/MacOS/gzre-desktop" --version)"
fi
[ "$SAYS" = "$VERSION" ] || { echo "The app says it is version $SAYS, not $VERSION" >&2; exit 1; }

# The signature covers this name, and the app refuses any other name for this version.
if [ -n "$WINDOWS" ]; then
    FILE="$OUT/Reading-Engine-$VERSION-windows-x64.app.tar.gz"
    NAME="$(basename "$APP")"
    case "$NAME" in
        *.app) ;;
        *) NAME="$NAME.app" ;;
    esac
    TAR=C:/Windows/System32/tar.exe
    WORK="$(mktemp -d)"
    trap 'rm -rf "$WORK"' EXIT
    mkdir "$WORK/$NAME"
    cp -R "$APP/." "$WORK/$NAME/"
    rm -f "$WORK/$NAME/uninstall.exe"
    "$TAR" -czf "$(cygpath -w "$FILE")" -C "$(cygpath -w "$WORK")" "$NAME"
    rm -rf "$WORK"
else
    FILE="$OUT/Reading-Engine-$VERSION-mac-arm64.app.tar.gz"
    COPYFILE_DISABLE=1 tar -czf "$FILE" -C "$(dirname "$APP")" "$(basename "$APP")"
fi
"$TAURI" signer sign -f "$GZRE_UPDATE_SIGNING_KEY" "$FILE" > /dev/null
ls -l "$FILE" "$FILE.sig"
