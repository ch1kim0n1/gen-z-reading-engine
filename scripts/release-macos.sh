#!/bin/sh
# Build the macOS installer: release/Reading-Engine-<version>-mac-arm64.dmg and its checksum.
# Needs a Mac with Apple silicon, Rust, Node and Xcode's command line tools. macOS asks once
# to let the terminal control Finder: that is how the installer window gets its layout.
#
# With both of these set, it also makes the signed file that installed apps update from (ADR 0020):
#   GZRE_UPDATE_KEY          the public key, built into the app: the text of the .pub file
#   GZRE_UPDATE_SIGNING_KEY  the path of the private key. Keep it out of this folder.
# The password of the key is read from TAURI_SIGNING_PRIVATE_KEY_PASSWORD, or asked for.
#
# With APPLE_NOTARY_PROFILE set, the script requires a Developer ID signed app,
# notarizes and staples the disk image, and checks Gatekeeper acceptance.
set -eu
cd "$(dirname "$0")/.."
ROOT="$PWD"

[ "$(uname -s)-$(uname -m)" = "Darwin-arm64" ] || { echo "This needs a Mac with Apple silicon." >&2; exit 1; }
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"

./scripts/fetch-pdfium.sh
./scripts/fetch-sherpa.sh
export SHERPA_ONNX_ARCHIVE_DIR="$ROOT/vendor/sherpa"
[ -d ui/node_modules ] || npm --prefix ui ci
npm --prefix ui ls > /dev/null || { echo "ui/node_modules is out of date: run npm --prefix ui ci" >&2; exit 1; }

# The bundle carries these; write them again so an old copy never ships.
python3 -I scripts/third-party-notices.py

# The compiler writes source paths into the app; keep the builder's home folder out of it.
case "$ROOT$HOME" in *" "*) echo "The folder path contains a space, which the build flags below cannot carry." >&2; exit 1 ;; esac
MAP="$ROOT=/src $HOME=/home"
for m in $MAP; do
    RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$m"
    CFLAGS="${CFLAGS:-} -ffile-prefix-map=$m"
done
export RUSTFLAGS CFLAGS CXXFLAGS="$CFLAGS"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/target}"

# The voice library's build script reuses what an earlier build downloaded, unchecked.
# Remove it, so this build unpacks the archive fetch-sherpa.sh checked.
rm -rf "$CARGO_TARGET_DIR/sherpa-onnx-prebuilt"
cargo clean --release -p sherpa-onnx-sys

(cd crates/desktop && ../../ui/node_modules/.bin/tauri build --bundles app,dmg)

BUNDLE="$CARGO_TARGET_DIR/release/bundle"
APP="$BUNDLE/macos/Gen Z Reading Engine.app"
./scripts/check-voice-link.sh "$APP/Contents/MacOS/gzre-desktop"
codesign --verify --deep --strict "$APP"
if [ -n "${APPLE_SIGNING_IDENTITY:-}" ] && codesign -dv --verbose=4 "$APP" 2>&1 | grep -q "Signature=adhoc"; then
    echo "APPLE_SIGNING_IDENTITY is set but the app is ad hoc signed." >&2
    exit 1
fi
if [ -n "${APPLE_NOTARY_PROFILE:-}" ] && [ -z "${APPLE_SIGNING_IDENTITY:-}" ]; then
    echo "APPLE_NOTARY_PROFILE needs APPLE_SIGNING_IDENTITY." >&2
    exit 1
fi
for f in libpdfium.dylib LICENSE.txt THIRD-PARTY-NOTICES.txt; do
    [ -f "$APP/Contents/Resources/$f" ] || { echo "$f is missing from the app" >&2; exit 1; }
done
if LC_ALL=C grep -aqF "$HOME" "$APP/Contents/MacOS/gzre-desktop"; then
    echo "The app still contains the path of your home folder" >&2
    exit 1
fi

mkdir -p release
NAME="Reading-Engine-$VERSION-mac-arm64.dmg"
cp "$BUNDLE/dmg/Gen Z Reading Engine_${VERSION}_aarch64.dmg" "release/$NAME"
if [ -n "${APPLE_NOTARY_PROFILE:-}" ]; then
    xcrun notarytool submit "release/$NAME" --keychain-profile "$APPLE_NOTARY_PROFILE" --wait
    xcrun stapler staple "release/$NAME"
    xcrun stapler validate "release/$NAME"
    spctl --assess --type open --context context:primary-signature -vv "release/$NAME"
fi
(cd release && shasum -a 256 "$NAME" > "$NAME.sha256" && cat "$NAME.sha256")
ls -l "release/$NAME"

[ -n "${GZRE_UPDATE_KEY:-}" ] && [ -n "${GZRE_UPDATE_SIGNING_KEY:-}" ] || exit 0
./scripts/pack-update.sh "$APP" "$VERSION" release
