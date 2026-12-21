# Release signing and update key setup

Date: 2026-12-20. Owner chose the signed release path and asked for a setup guide. Private keys and Apple credentials stay outside the repository, out of CI logs and out of public issues.

This guide prepares the files for #51, #60 and #61. `scripts/release-macos.sh` supports Developer ID signing and optional notarization through the environment variables below. It has not been run with real Apple credentials yet.

## 1. Apple Developer ID

1. In the Apple Developer account, create a Developer ID Application certificate for the team.
2. Install the certificate and its private key in the login keychain on the release Mac.
3. Confirm the identity name:

```sh
security find-identity -v -p codesigning
```

Use the exact identity name, for example `Developer ID Application: Name (TEAMID)`.

4. Store notarization credentials in the keychain profile, not in the repository:

```sh
xcrun notarytool store-credentials gzre-notary \
  --apple-id "APPLE_ID" \
  --team-id "TEAMID" \
  --password "APP_SPECIFIC_PASSWORD"
```

## 2. Production update key

ADR 0020 needs a minisign key pair. The public key is built into the app through `GZRE_UPDATE_KEY`. The private key signs the update archive and must never be committed.

```sh
ui/node_modules/.bin/tauri signer generate -w "$HOME/secure/gzre-update.key"
```

Keep `$HOME/secure/gzre-update.key` and its `.pub` file in a private location with a backup. Losing the private key means installed apps stop accepting updates. If it leaks, remove the old public key in a new release.

The password for the private key is read from `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, or asked for by the signer. Do not write it into a file in the repository.

## 3. Build with the keys

Set the variables in the release shell only:

```sh
export APPLE_SIGNING_IDENTITY="Developer ID Application: Name (TEAMID)"
export APPLE_NOTARY_PROFILE="gzre-notary"
export GZRE_UPDATE_KEY="$(cat "$HOME/secure/gzre-update.key.pub")"
export GZRE_UPDATE_SIGNING_KEY="$HOME/secure/gzre-update.key"
./scripts/release-macos.sh
```

The script builds the app and disk image, verifies the app signature, and, when both update variables are set, creates `Reading-Engine-<version>-mac-arm64.app.tar.gz` and its `.sig` through `scripts/pack-update.sh`. With `APPLE_NOTARY_PROFILE` set, it requires a Developer ID signed app, notarizes and staples the disk image, and checks Gatekeeper acceptance. The SHA-256 file is written after notarization and stapling. Do not rename the signed archive after signing.

## 4. Verify the signed artifact

The script runs these checks when `APPLE_NOTARY_PROFILE` is set. They can also be run by hand on the built app:

```sh
codesign --verify --deep --strict --verbose=2 "PATH_TO_APP"
spctl --assess --type execute -vv "PATH_TO_APP"
xcrun stapler validate "release/Reading-Engine-<version>-mac-arm64.dmg"
spctl --assess --type open --context context:primary-signature -vv "release/Reading-Engine-<version>-mac-arm64.dmg"
```

## 5. Release files

Upload the disk image, its SHA-256 file, the signed `.app.tar.gz` and `.sig`, and release notes that state the supported Macs, unsigned or signed status, what leaves the computer, known limits and license. Keep the public update key only in the build environment and the app binary, never in release notes.

## 6. Checks before calling release ready

- Download the exact release asset in a browser on a clean Apple silicon Mac without developer tools.
- Keep quarantine intact, drag to Applications, launch as a standard user without a manual override.
- Repeat on macOS 13.3 and the current supported version.
- Test an upgrade from beta 1 separately from a clean install.
- Confirm the signed update checks in #193 and the clean-install checks in #60.

## Not done yet

- Apple Developer ID certificate, notarization profile and production update key are not available.
- `scripts/release-macos.sh` has not been run with real Apple credentials.
- Clean-Mac, browser-download and beta 1 upgrade checks are not run.
