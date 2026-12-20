# Encrypted files: measurements for ADR 0018 (issue #181)

2026-12-19. Apple M6, 32 GB, macOS 27.2 arm64, Rust 1.100.1, release build, on battery, other programs open (load 5 to 10). Made-up files in a temporary folder that the program deletes. No library and no keychain was touched.

```
GZRE_PDFIUM_PATH="$PWD/vendor/pdfium/lib/libpdfium.dylib" cargo run --release --locked -p gzre-desktop --example sealed_files
```

Code: `crates/desktop/examples/sealed_files.rs`. The app does not use it. It adds no dependency.

Before measuring, the program checks itself and stops if one check fails: eight sizes around the edges of a piece come back the same; another key, another name, a changed byte in six places, a file cut at two to five places, depending on its size, and two swapped pieces are refused.

## Results

Run 2 of 4, in full. Milliseconds: the middle of nine runs, then the fastest and the slowest. Every file was in the disk cache, so these numbers show the cost of decrypting and not of the disk.

| | 0.1 MB | 1 MB | 10 MB | 100 MB | 500 MB |
|---|---|---|---|---|---|
| Read plain | 0.01 (0.01 to 0.01) | 0.04 (0.04 to 0.05) | 0.60 (0.46 to 1.11) | 6.90 (6.63 to 7.60) | 30.13 (27.92 to 32.10) |
| Read AES-GCM | 0.03 (0.03 to 0.05) | 0.15 (0.14 to 0.18) | 1.96 (1.49 to 2.22) | 17.98 (17.10 to 19.22) | 101.16 (96.83 to 121.10) |
| Read SQLCipher (`Sealer`, with its SHA-256) | 0.22 (0.21 to 0.28) | 1.46 (1.33 to 1.80) | 13.40 (13.12 to 14.31) | 129.28 (125.36 to 145.61) | 701.11 (655.18 to 834.88) |
| Read plain and SHA-256 | 0.05 (0.05 to 0.05) | 0.42 (0.41 to 0.44) | 3.62 (3.37 to 3.82) | 35.94 (35.06 to 38.15) | 185.55 (184.54 to 187.79) |
| Write plain, flushed | 3.99 (3.11 to 4.11) | 4.04 (3.89 to 4.16) | 7.03 (6.89 to 8.78) | 65.12 (52.27 to 79.48) | 120.01 (110.01 to 265.75) |
| Write AES-GCM, flushed | 3.97 (3.21 to 4.13) | 3.97 (3.91 to 4.18) | 8.82 (8.32 to 9.57) | 81.28 (53.96 to 101.32) | 257.34 (255.04 to 271.65) |
| Read one piece from the middle | | | 0.24 (0.17 to 0.27) | 0.15 (0.14 to 0.16) | 0.16 (0.15 to 0.32) |

The `Sealer` also computes a SHA-256, about 155 ms of its 701 ms at 500 MB. Without it SQLCipher would still be about five times slower than AES-GCM.

Size on disk at 100 MB: 104,857,600 plain, 104,859,256 AES-GCM, 107,069,440 SQLCipher.

One page of a PDF, read, drawn at 1,800 pixels and packed as PNG, the same steps as `page_image`. The PDF is one page of text plus unused bytes, so almost all the added time is decrypting.

| PDF | Plain | AES-GCM |
|---|---|---|
| 1 MB | 4.31 (3.95 to 4.68) | 4.29 (3.97 to 4.68) |
| 100 MB | 10.82 (10.18 to 12.45) | 23.18 (22.01 to 23.98) |
| 500 MB | 31.78 (30.55 to 33.50) | 97.23 (94.38 to 108.41) |

Moving a library in the order of the ADR (compare the hash, encrypt, flush, read back and compare, rename, flush the folder, delete the plain file):

| | Run 1 | Run 2 | Run 3 | Run 4 |
|---|---|---|---|---|
| 200 files of 10 MB | 3.9 s | 3.9 s | 3.9 s | 4.9 s |
| 1,000 files of 0.1 MB | 8.6 s | 7.5 s | 6.8 s | 8.8 s |

Reading 500 MB in runs 1 to 4: plain 29, 30, 30 and 50 ms; AES-GCM 99, 101, 89 and 164 ms; SQLCipher 721, 701, 694 and 998 ms. Run 4 was slower in all three, so the machine was probably busier. Run 1 had no PDF library, so it has no page numbers.

An independent agent compared the layout with the published one and found no difference. After its review one check was added (a single piece from the middle equals the same bytes of the plain file), and the program passed again (run 4).

## Does WebKit write what it got from memory to the disk? Yes

2026-12-19, the first step of the build. Apple M6, macOS 27.2.1 (26B7131), WebKit 22625.2.8.11.9, Tauri 2.11.6, wry 0.55.1. Code: `crates/desktop/examples/webkit_cache`.

The program makes noise pictures and sounds that exist only in its memory. Its page shows and plays them with the same steps as the app: bytes over `invoke`, a `Blob`, an object URL, then `<img>` or `Audio`. It is a small test app with the same Tauri and WebKit, not the app itself.

**WebKit writes a file for every `Blob`.** The app uses one for every book page, cover, drawing, web picture and recording. The file is `com.apple.WebKit.Networking+<app>/BlobRegistryFiles-<random>/mapping-file-<number>.blob` in the temporary folder of the account. WebKit deletes the name at once and keeps using the file.

| Way into the window | Result |
|---|---|
| `Blob`, as in the app today: 3 pictures, 3 sounds | 6 files made in each of two runs. The program tries to open them before the name is gone. Run 1 caught 3 (38.9 MB, 0.2 MB and 57.6 MB), run 2 caught another one (7.7 MB). Each held the known file from the first piece to the last. The rest were too quick |
| Own address (`sealed://`), answered by Rust with `no-store`: 1 picture, 1 sound | No known bytes found |
| `data:` address: 1 picture, 1 sound | No known bytes found |
| Decoded in Rust, then a canvas or Web Audio: 1 picture, 1 sound | No known bytes found |
| HTTP with permission to cache, as a control: 1 picture, 1 sound | The picture was found in `NetworkCache`, as it should be. The sound was not found |

What this means:

- The content reaches the disk unencrypted each time something is shown or played. After the name is deleted it is in the free space of the disk until something overwrites it. FileVault covers that when it is on.
- Another program under the same account can copy the file in the moment it exists. This program did.
- A copy of the data folder, a synced folder or Time Machine does not get these files. They are outside the data folder and have no name.
- The app does this today as well, for files that are plain anyway.

Playing a sound also leaves `WebKit/MediaCache/CachedMedia-*` in the temporary folder after quitting. Each file was 8 KB of zeros, with no sound in it. A list beside them holds the random addresses of the sounds, no names.

How it was searched: pieces of 32 bytes, one every 512 bytes, of each known file and also of its decoded pixels (RGBA and BGRA) and samples (floats). WebKit's own folders for the program were read again and again while it ran. All of the account's cache and temporary folders were read twice in the run, for new files. A log of file events covered the same folders.

```
cargo build --release --locked -p gzre-desktop --example webkit_cache
```

Put the program in an `.app` folder whose `Info.plist` has the identifier `dev.gen-z-reading-engine.smoke.webkitcache`, open it, and read its output. `webkit_cache --search` looks again after it has quit. It found only the control picture.

`cargo fmt --all -- --check` and `cargo clippy --locked -p gzre-desktop --example webkit_cache -- -D warnings` exit 0.

Not run: the real app with a library; other macOS versions and Windows; a machine short of memory, where macOS swaps (swap is encrypted); a search of the raw disk for deleted files; folders of the system that this account can't read; `/private/tmp/claude-501`, which held other programs' build output. For sounds the search was only checked against files in memory, because WebKit did not keep the control sound.

## Not run

- Reading from a cold disk. The encrypted file is almost the same size, so the disk should take the same time as today.
- Slower Macs and Windows.
- A move that is stopped in the middle, and a full disk. The prototype only runs the order once.
- Peak memory. Decrypting works inside the buffer the file was read into, which is read from the code and not measured. The prototype's move holds two copies of a file while it compares them.
- Tink's own test files. The build below checks them.
- The desktop app. It had not changed then.

## The build (2026-12-20)

Branch `claude/interesting-cartwright-193262`. Apple M6, 32 GB, macOS 27.2.1 (26B7131), debug builds. Every run used a temporary data folder and the keychain service `dev.gen-z-reading-engine.smoke.sealed`, made for these runs and deleted after. No real library was opened. The test books are made-up PDFs with noise pictures, a noise drawing, a noise web picture and a 12 second noise WAV, so any piece of them found on the disk can only come from the app.

### Tests in the code

- The format: Tink's eight published AES-GCM-HKDF streaming test vectors open and are made again byte for byte (`crates/assets`).
- Wrong key, a changed byte, a cut file, two swapped files and a file under another name are refused.
- The move: a stop after each single step and a start again; the child process killed again and again while it moves 80 files (at least 3 kills, nothing lost); a damaged plain file stays plain and is named; a removal and a page read during the move; covers left by a stopped move go at the next start.
- A full disk on a 24 MB APFS disk image: the move stops, keeps every file and says so (`cargo test -p gzre-desktop -- --ignored a_full_disk`).
- Backup, repair and restore before, during and after the move; a kept library before the update; a library copy with a half-moved library.
- The own address: an unknown name and a path in the name get "not found".
- Database step 2 and the record version: a beta 1 library opens and gets the step; a library copy keeps record version 1.

### The real app

The new build was bundled as its own app (`Reading Sealed Smoke`, identifier `dev.gen-z-reading-engine.smoke.sealed`). Beta 1 was built from its tag `v1.0.0-beta.1` in a temporary worktree, with a temporary test that makes a beta 1 library and library copy the way beta 1 does.

| Case | Result |
|---|---|
| A beta 1 library opened in the new build | The notice came up once, naming 5 files. "Later" left a button on the Privacy page; the button moved all of them. In a second run "Continue" moved all of them. Afterwards no plain file was left, and beta 1 refused the library with "A newer version of the app made this library. Update the app to open it." |
| Every reader after the move | Covers on the library page and the book page (also after the move deleted the old covers), the book's main color, printed pages 1 to 4 of both books, the manga page, the web picture of an accepted source, and the player: the old recording played to its end, a new recording made with the system voice played too. The voice's temporary folder was gone afterwards, and the old recording was deleted |
| Search for plain bytes | 160 pieces of the known files, of their decoded pixels in RGBA and BGRA, searched in all files changed since the start under `~/Library/Caches`, `~/Library/WebKit`, `~/Library/HTTPStorages` and the account's `T`, `C` and `0` folders: 933 files, 42 MB, no hit. A file event log covered the same folders: no `BlobRegistryFiles` file was made. `WebKit/MediaCache/CachedMedia-*` were 8 KB of zeros each, as in the WebKit check |
| A beta 1 copy brought into the new build | 2 books, 2 lessons, 1 recording, 1 drawing; the recording and the drawing come back byte for byte, and no file in the library is plain |
| New copies opened in beta 1 | A copy of that library and a copy of the moved library both open in beta 1 and bring in 2 books |
| An old beta 1 window open during the move | The new build moved all files while beta 1 had the library open. In beta 1 the player then says "That audio file is missing. Make it again." Nothing was lost |
| A removed keychain entry | The app does not open the library and waits in its "Start an empty library" alert (sampled at `backup.rs:1244`). Started in the background, macOS kept the alert hidden until the app comes to the front, so the buttons were not clicked. A copy brought into a fresh library with another key passed in the test above |

### Not run

- Clicking through the lost-key alert in the real app (see above); restore and repair from the Backups page in the real app (the tests cover them).
- Reading aloud with a downloaded voice model, which needs a download.
- Removing or adding something in the old beta 1 window during the move.
- Windows, other macOS versions, a real power cut, a search of the raw disk for deleted files.

## Checks on this branch

`cargo fmt --all -- --check` and `cargo clippy --offline --workspace --all-targets -- -D warnings` exit 0. `cargo test --offline --workspace` in three parts, after merging origin/main at 25ee7a7: 300 passed, 0 failed, 10 ignored. The ignored full-disk test and the system voice test pass when run alone. `npm run build` in `ui` passes.
