# ADR 0013. WebAssembly text plugins

The owner approved executable WebAssembly plugins with bounded text and no system imports on 2026-12-18. Issue #48.

A version 1 module exports memory and gzre_text_v1. The host places UTF-8 input at address zero, calls the function with its byte length and reads the returned byte length from the same address. It validates UTF-8 and both lengths. Plugins start disabled. Each execution requires the reader to select the plugin and share text for that run. There are no host imports. The interpreter limits fuel, memory, instances and module size. Output is plain text. Plugins are stored in the encrypted library. Backup restore retains the current plugin settings instead of restoring old permissions.

wasmi 2.0.6 is MIT or Apache-2.0 licensed. Portable dispatch is enabled because the default configuration overflowed the stack in the infinite loop test. The included uppercase example is compiled with cargo run -p gzre-desktop --example uppercase. These controls do not replace a security audit.
