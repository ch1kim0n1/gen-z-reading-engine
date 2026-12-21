# Release readiness script support (issue #234)

2026-12-20, branch agent/234-release-readiness. Adds optional notarization and signed artifact checks to the macOS release script without changing the unsigned beta path.

## What changed

- `scripts/release-macos.sh` rejects an ad hoc app when `APPLE_SIGNING_IDENTITY` is set.
- With `APPLE_NOTARY_PROFILE` set, the script requires `APPLE_SIGNING_IDENTITY`, notarizes the disk image, staples it, validates the ticket and checks Gatekeeper acceptance before writing the SHA-256 file.
- Existing unsigned builds keep the same behavior when signing variables are absent.
- `docs/release/SIGNING.md` matches the script.
- `docs/release/CHECKLIST.md` lists build, signing, clean-Mac and publish checks.

## Checks run

- `sh -n scripts/release-macos.sh`

## Not run

- A real Developer ID signed build.
- Real notarization and stapling.
- Clean Mac, browser download and beta 1 upgrade checks.
- Production update key build and update drill.
