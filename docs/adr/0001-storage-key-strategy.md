# 0001 — Foundation storage key strategy

Status: approved for milestone 0.1 foundation scope
Date: 2026-12-13  
Linked issue: #13  
Decision IDs: 90–92,97

## Problem

Milestone 0.1 needs encrypted local persistence without exposing SQLCipher keys or provider credentials in application storage, logs, fixtures or the repository.

## Constraints

- OS-native credential management required.
- No hardcoded tokens or plaintext API keys.
- Key loss must be surfaced honestly; recovery design is not yet approved.
- Exact license remains unresolved, so dependency licenses still require release audit.
- This proposal covers the foundation device-local store only, not sync or backup recovery.

## Alternatives

1. SQLCipher database key in macOS Keychain: native protection, usable offline, but key recovery requires separate design.
2. Application-level field encryption only: portable implementation, but leaks schema/access patterns and is easier to misuse.
3. Unencrypted development database: simpler, but violates product invariants and would create migration risk.
4. User passphrase every launch: stronger user control, but poor foundation usability and no recovery model yet.

## Evidence

- `cargo test -p gzre-storage`: encrypted database roundtrip, wrong-key failure, rollback and redaction tests.
- `cargo test -p gzre-storage macos_keychain_roundtrip -- --ignored`: macOS Keychain write/read/cleanup test on Apple M6/macOS 27.1.

## Proposed choice

Use SQLCipher for the foundation database. Generate a 256-bit random database key, store it as hex only in the OS-native keychain through the `gzre-storage` secret boundary, and never write it to application storage/logs. Provider secrets use separate keychain entries namespaced by provider. Tests use an explicitly labeled in-memory secret store; there is no production plaintext fallback.

## Consequences

- Loss/deletion of the keychain item makes the local database unrecoverable unless a separate owner-approved recovery/backup mechanism exists.
- Keychain access may produce OS prompts.
- Sync, backup recovery and migration threat models remain open.
- Owner approval is required before this is treated as accepted architecture.

## Security, rights and cost

No external network or cost. Imported/source content remains user-owned. SQLCipher/OpenSSL or bundled crypto license compatibility must be included in the release audit before distribution.

## Migration / rollback

Schema migrations run transactionally. Failed migrations must roll back. Closing this ADR does not approve destructive migration or data reset.

## Owner approval evidence

Approved explicitly by the owner on 2026-12-14 after PR #69 merge. Scope of approval: SQLCipher database key in the platform keychain, no plaintext production fallback, and separate provider-secret entries for the milestone 0.1 foundation. This does not approve backup/recovery design, sync, distribution licensing, destructive migration or release readiness.
