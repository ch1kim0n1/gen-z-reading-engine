# ADR 0027. Keep local voices without linking eSpeak NG

Proposed implementation for [#284](https://github.com/ch1kim0n1/gen-z-reading-engine/issues/284), 2026-12-25. The owner asked to keep every voice feature while resolving the GPL conflict in [ADR 0026](0026-mitnc-license.md). MITNC-1.0 stays in place.

## Choice

Pin [sherpa-onnx 2.0.4](https://github.com/k2-fsa/sherpa-onnx/releases/tag/v2.0.4) for synthesis and recognition. [Upstream removed eSpeak NG and piper-phonemize in 2.0](https://github.com/k2-fsa/sherpa-onnx/issues/3731). The old English downloads lack the pronunciation files required for a direct upgrade. Replacing the engine alone would leave those voices unable to read text.

- Feed pronunciation codes to Sherpa. This also keeps the original passage out of native error messages. Split long English sentences at word boundaries to fit Kitten's 400-token window.
- [text-to-phonemes 0.1.0](https://docs.rs/text-to-phonemes/0.1.0/) runs locally with CMUdict and a model for unfamiliar words. Its code uses MIT or Apache-2.0 terms. Keep the dictionary's BSD notice. [deunicode 1.6.2](https://docs.rs/deunicode/1.6.2/) uses BSD-3-Clause and transliterates non-ASCII letters in English text. Pronunciation can change, especially for names. Transliteration does not provide native pronunciation in other languages.
- Kokoro Multilingual uses its existing Mandarin dictionary, preferring the longest phrase. Read English and numbers in mixed passages with the English engine. A missing dictionary or unknown Chinese character returns an error without quoting the text.
- Keep the same voice IDs, speakers, speed range, audio format, recognition models and system voice path. No network request during synthesis or transcription. New voice installs skip the old eSpeak data. Existing folders are untouched.
- The publisher replaced the Parakeet archive on 2026-12-25. Its new checksum matches the [release asset](https://github.com/k2-fsa/sherpa-onnx/releases/tag/asr-models). It retains the CC BY 4.0 model and the same transducer file layout. Existing installations need no migration.

## Verification and limits

The build checks native archives separately from the Cargo graph. The macOS executable must expose both speech functions and pass the legacy symbol check. Sherpa's build dependency now uses zip 9, removing zip 2.6.1 and its six advisory exceptions. Its bzip2 decoder has a license allowance limited to libbz2-rs-sys 0.2.8.

This change removes the linked GPL dependency. Downloaded weights have separate terms, including the existing restrictions on Piper Ryan and the unclear terms for Piper Amy. Keep those questions in #57. Do not restore Sherpa 1.13.8 in a distributed MITNC build.
