# Offline speech checks for #284

2026-12-25, commit `416ca47`, macOS 27.2.1 arm64, Rust 1.100.1. See [ADR 0027](../../adr/0027-local-speech.md). All commands below exited 0.

## Build and dependencies

```sh
./scripts/fetch-sherpa.sh
export SHERPA_ONNX_ARCHIVE_DIR="$PWD/vendor/sherpa"
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo deny check
cargo test --workspace --locked
cargo build --workspace --locked
./scripts/check-voice-link.sh target/debug/gzre-desktop
CARGO_NET_OFFLINE=true python3 -I scripts/third-party-notices.py
(cd crates/desktop && ../../ui/node_modules/.bin/tauri build --bundles app)
app="target/release/bundle/macos/Gen Z Reading Engine.app"
./scripts/check-voice-link.sh "$app/Contents/MacOS/gzre-desktop"
codesign --verify --deep --strict "$app"
cmp LICENSE "$app/Contents/Resources/LICENSE.txt"
cmp THIRD-PARTY-NOTICES.txt "$app/Contents/Resources/THIRD-PARTY-NOTICES.txt"
```

- Workspace tests passed 356, failed 0 and skipped 15 opt-in tests. Five of those ran separately below. Cargo warned about future compatibility in block 0.1.6. Cargo deny reported an unused BSL-1.0 allowance.
- Notices reproduced byte for byte with 664 libraries and 349 license texts. The ad hoc signed app contained both Sherpa speech entry points. No eSpeak NG or piper-phonemize match in its symbols, dependencies or bundled filenames.
- Negative checks exited 1 as expected. The link check rejected the old libespeak-ng.a. Fetch rejected a SHERPA_ONNX_LIB_DIR override.
- Verified SHA-256 and archive file lists for Apple silicon, Intel Mac and Windows x64. Only Apple silicon ran the app build and speech tests.

## Speech tests

In an isolated directory, unpack each of the ten TTS and STT archives from crates/desktop/src/models.rs into its model ID folder after verifying its SHA-256. Strip the top directory and retain the old pronunciation data to exercise existing installs. Set GZRE_MODELS_DIR to that directory for the first command. The second run needs a new empty directory because its tests delete the models they install.

```sh
cargo test --locked -p gzre-desktop -- --ignored --test-threads=1 --nocapture offline_voice_catalog mac_voices_write_audio kokoro_narration_and_audiobook_export
export GZRE_MODELS_DIR="$(mktemp -d)"
export TMPDIR="$GZRE_MODELS_DIR/"
cargo test --locked -p gzre-desktop -- --ignored --test-threads=1 speech_round_trip kitten_download_speak_delete
```

- All five tests passed. Kitten Nano (8), Kokoro English (11), Kokoro Multilingual (54), Piper Amy (1) and Piper Ryan (1) produced distinct clips within each model. Checked speed at 0.75, 1 and 1.5 times normal, plus a 24-sentence Kitten passage.
- Moonshine Tiny recovered the English sentence from each synthesizer. Moonshine Base, Whisper Base, SenseVoice and Parakeet also recovered it from Kitten. SenseVoice recognized the target Mandarin phrase from Kokoro. Mixed English and Mandarin produced audio.
- Mac system voices and downloaded voices wrote audio. The Kokoro test exercised speaker selection, wraparound and M4A audiobook export. A fresh Kitten install worked without extracting eSpeak data.
- Independent review found issues with accented names, speaker count checks and native logging. The revised version passed review. No listening comparison, interactive UI test, installer or release. Pronunciations may differ. A single synthesis request accepts up to 64 KiB and 21.6 million samples. Audiobook export processes passages separately.

Downloaded model licenses remain under review in #57, including unclear terms for Piper Amy and the noncommercial restriction on Ryan.
