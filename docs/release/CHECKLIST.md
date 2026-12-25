# Release readiness checklist

Date: 2026-12-20. Use this with `docs/release/SIGNING.md` before publishing a macOS release. No private keys or credentials belong in this repository.

## Build inputs

- [ ] Verify the pinned voice archive and run `scripts/check-voice-link.sh` on the bundled macOS executable. Check downloaded model terms separately under #57. See [ADR 0027](../adr/0027-local-speech.md).

- [ ] Owner supplies or installs the Developer ID Application identity.
- [ ] Owner stores the notarization profile with `xcrun notarytool store-credentials`.
- [ ] Owner generates the production update key and keeps the private key outside the repository.
- [ ] Version is updated in `Cargo.toml`, `ui/package.json`, `site/index.html` and the Windows config where applicable.
- [ ] Release notes state supported Macs, signing status, what leaves the computer, known limits and license.
- [ ] `THIRD-PARTY-NOTICES.txt` is current when dependencies changed.

## Build and signing

- [ ] `GZRE_UPDATE_KEY`, `GZRE_UPDATE_SIGNING_KEY`, `APPLE_SIGNING_IDENTITY` and `APPLE_NOTARY_PROFILE` are set in the release shell only.
- [ ] `./scripts/release-macos.sh` completes and writes the DMG, SHA-256, update archive and signature.
- [ ] App signature passes `codesign --verify --deep --strict`.
- [ ] Gatekeeper accepts the app with `spctl --assess --type execute`.
- [ ] Disk image notarization and stapling pass `stapler validate`.
- [ ] Gatekeeper accepts the disk image with `spctl --assess --type open --context context:primary-signature`.

## Clean Mac and update checks

- [ ] Download the exact release asset in a browser on a clean Apple silicon Mac without developer tools.
- [ ] Keep quarantine intact, drag to Applications and launch as a standard user without a manual override.
- [ ] Repeat on macOS 13.3 and a current supported version.
- [ ] Import a scanned PDF, open an EPUB, allow and deny microphone access, quit and reopen offline.
- [ ] Test an upgrade from beta 1 separately from a clean install.
- [ ] Confirm the signed update checks in #193 and the clean-install checks in #60.

## Publish

- [ ] Owner approves publication.
- [ ] Upload DMG, SHA-256, update archive and `.sig` to the release page.
- [ ] Tag the release `v<version>` and publish notes before or with the assets.
- [ ] Record commands, results, artifact hashes and unresolved risks in the release evidence.
