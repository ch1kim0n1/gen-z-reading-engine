# P04 plugin verification

The owner approved executable WebAssembly with bounded text, no system imports and permission per run. Issue #48 and PR #160.

On macOS 27.2.1 arm64, at 0631146, cargo fmt --all -- --check, cargo clippy --workspace --all-targets -- -D warnings, cargo test --workspace, cargo build --workspace, npm --prefix ui run build and the five UI script tests all exited 0. The workspace tests reported 241 passed and 8 ignored. The original interpreter configuration overflowed the stack on an infinite loop test. Portable dispatch fixed it. Plugin tests cover an example, denied permission, disabling and uninstall, filesystem, network and secrets imports, invalid modules, execution fuel, memory growth and bad output. Independent review of 0631146 found no blocker.

Desktop test on an isolated macOS debug app after removing the picker filter. Installed the compiled uppercase.wasm, enabled it, shared the text "hello plugin" and observed "HELLO PLUGIN". Disabled and uninstalled it. The filter had prevented selecting the module on macOS. Targeted plugin tests passed after the fix. No screenshot was saved. VoiceOver and keyboard checks were open then. See below.

## Case P-04 in the desktop app, 2026-12-19

The owner accepted P-04 on 2026-12-19 ("Accept P-03 and P-04"), with the checks under "Not run" open.

An isolated macOS copy of the app with a made-up book. The nine plugins were written for this test.

| Plugin | Result |
|---|---|
| The uppercase example | Installs turned off and can't run until it is enabled. "hello plugin" gives "HELLO PLUGIN" |
| Asks for a file, for the network, for a secret (three plugins) | All refused at install, "Choose a valid version 1 text plugin with no imports." |
| Not a WebAssembly file | Refused with the same message |
| 70,000 bytes | Refused, "Plugins can be up to 64 KiB." |
| Never ends, asks for more memory, claims more output than it wrote (three plugins) | Install, then stop at once, "The plugin stopped or exceeded its limits." |

After the three bad ones the example still ran. Disabling takes the run button away. After uninstalling, the list was empty, and it stayed empty after a restart.

![The example runs](example-runs.jpg)
![A plugin that never ends is stopped](endless-stopped.jpg)
![A plugin that asks for access is refused](refused.jpg)

Keyboard: in the app, Tab and Space alone enabled, ran and uninstalled the example. The file picker is the one from macOS. The page lost the keyboard's place after each button, which is fixed for all of Settings. Uninstall now uses the same question as the rest of the app, with the focus on Cancel. The review then found that the fix did not work on the page Settings opens on. That is fixed and checked in headless Chromium on that page and after a page change, not again in the app. The automated accessibility check of this page at 1280 and 700 pixels found nothing.

The refusal does not say which access the plugin asked for.

Not run: VoiceOver by ear, Windows, a security audit.

## Checks for both cases

On the branch agent/p03-p04-checks with main at 8f50de4: cargo fmt --all -- --check, cargo clippy --workspace --all-targets -- -D warnings, cargo test --workspace (284 passed, 8 ignored), cargo build --workspace, npm --prefix ui run build and the five UI script tests exited 0.
