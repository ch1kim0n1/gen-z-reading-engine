# ADR 0012. Manual note sync

The owner approved the self-hosted folder, separate recovery key and manual conflicts on 2026-12-18. Issue #47, decisions 95 and 96.

One dedicated folder per highlighted passage, on storage the reader mounts or replicates. A sync exchanges only that note. The reader must keep the generated key separately. Loss of the key leaves local notes available. Start a new folder with a new key to share them again. Anyone with the old key and matching passage can still read old copies. Removing a local note does not remove revisions elsewhere.

Use the existing ring 0.17.14 dependency directly. Each file has a random 12-byte nonce and AES-256-GCM ciphertext with tag. The authenticated context covers the format, book digest, page and highlighted text. A fresh key uses 32 random bytes. The app never persists that key. The folder operator sees file counts, times and lengths and can withhold or replay versions. Use a protected mount. The app never opens a network connection for sync. Each client keeps its local text until explicit selection, avoiding a last-writer-wins policy. A malicious key holder can add text, which renders as plain text.

A folder holds up to 256 revisions. There is no background transfer, remote deletion or automatic conflict choice. This leaves offline reading independent of storage availability.

2026-12-19: macOS refuses its strongest disk sync (`F_FULLFSYNC`) on some network folders, so the app falls back to `fsync` there. A crash of the server right after a sync can lose or damage that file. The note on this computer is safe. If the file is gone, syncing again shares the note. If it is empty or cut to under 28 bytes, the app names it and says to delete it if it stays short on both computers. Any other damage stops the sync of that passage until the file is removed, with the same message as a wrong key. `fsync` comes from nix 0.32.0, already in the tree through zip, now a direct dependency.
