# ADR 0015: The code is licensed under AGPL-3.0

Date: 2026-12-19
Status: Accepted by the owner on 2026-12-19 (answer "AGPL-3.0" to the question which license the first release carries).
Related: issue #64 (DEC01), open decision O02, GOVERNANCE.md

[ADR 0026](0026-mitnc-license.md) supersedes this decision for current source as of 2026-12-25.

## Problem

The repository was public without a license, so nobody could legally reuse the code. The owner had approved copyleft and left the exact license open.

## Choice

AGPL-3.0, version 3 only (`AGPL-3.0-only`), for all first-party code. The text is in `LICENSE`.

## Alternatives

- **GPL-3.0.** The same terms for distributed copies. A company could run a changed version as a web service and keep the changes. Hosted services are in this project's plans, so that case matters.
- **No license until 1.0.** The beta could be downloaded but not legally changed or shared.

## Dependencies

Checked on 2026-12-19 with `cargo metadata` and `ui/package-lock.json`:

- The linked libraries are under MIT, Apache-2.0, BSD, ISC, Zlib, MPL-2.0, Unicode-3.0, CC0, 0BSD, Unlicense, CDLA-Permissive-2.0 or a choice that includes one of them.
- The prebuilt voice library contains espeak-ng, which is GPL-3.0 or later. Section 13 of both licenses allows the two to be combined. The GPL text and links to its source ship with the app.
- SQLCipher is BSD-3-Clause. Its C code comes in through a build dependency, so the notices script names such crates too.
- PDFium is BSD-3-Clause with permissive parts inside.
- `scripts/third-party-notices.py` writes every license into `THIRD-PARTY-NOTICES.txt`, which ships inside the app with `LICENSE`.

This is an engineering check, not legal advice.

## Consequences

- Anyone who distributes a changed version, or runs one as a service, must offer its source.
- Apple's App Store terms conflict with GPL-family licenses for code whose copyright is held by others. A store release (R02) needs its own review.
- Books, generated lessons and model weights keep their own terms. The code license gives no rights over them.
- A new dependency must be compatible with AGPL-3.0. Run the notices script after adding one.
