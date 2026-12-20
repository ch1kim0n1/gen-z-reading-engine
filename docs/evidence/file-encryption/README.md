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

## Not run

- Reading from a cold disk. The encrypted file is almost the same size, so the disk should take the same time as today.
- Slower Macs and Windows.
- A move that is stopped in the middle, and a full disk. The prototype only runs the order once.
- Whether WebKit keeps sound or pictures it got from memory in its own cache.
- Peak memory. Decrypting works inside the buffer the file was read into, which is read from the code and not measured. The prototype's move holds two copies of a file while it compares them.
- Tink's own test files.
- The desktop app. It has not changed.

## Checks on this branch

`cargo fmt --all -- --check` and `cargo clippy --locked -p gzre-desktop --all-targets -- -D warnings` exit 0. `cargo test --workspace --locked`: 278 passed, 0 failed, 8 ignored.
