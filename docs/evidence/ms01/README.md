# Milestone 0.1 gate evidence — Foundation

Date: 2026-12-14T05:34Z; F-05 pause correction evidence added 2026-12-14T06:49Z; real BYOK evidence added 2026-12-14T07:29Z\
Agent: Devin (`agent/ms01-foundation`; correction branch `agent/ms01-job-pause`)\
Build/source SHA for original interactive evidence: `bfede35ed8782a9e88881420c0cf4a201be6976d`\
Interactive source SHA for pause correction evidence: `ef6a76500e080e6c5e424f4fae47da3723c2e3a3`\
Post-evidence race-hardening SHA: `004ae71e57a5eee833e647e817c2fa713f2ad441`\
Environment: macOS 27.2.1, Darwin 27.2.0, Apple M6, aarch64, 12 cores, 32 GiB RAM\
Owner acceptance: **PENDING — not claimed**

Implementation commits:

- `d54ea12` F01 workspace and provisional shell
- `a671947` F03 encrypted transactional storage
- `21431e9` F04 content-addressed assets
- `1d01540` F02 benchmark harness/evidence
- `1400bdc` F05 inference routing/model inspection
- `ec98fb4` F06 durable scheduler/diagnostics
- `bfede35` integrated end-to-end foundation shell
- `ef6a765` correction: durable user pause/resume control for F-05
- `004ae71` post-evidence hardening: atomic pause requests across queued/running claim races

Verification at `bfede35`:

- `cargo fmt --all -- --check` — exit 0
- `cargo clippy --workspace --all-targets -- -D warnings` — exit 0
- `cargo test --workspace` — exit 0, 43 passed, 0 failed, 2 ignored
- `cargo build --workspace --locked` — exit 0
- `git diff --check` — exit 0

Pause correction verification at `004ae71` (interactive evidence was captured at `ef6a765` before the race-only hardening):

- `cargo fmt --all -- --check` — exit 0
- `cargo clippy --workspace --all-targets -- -D warnings` — exit 0
- `cargo test --workspace` — exit 0, 48 passed, 0 failed, 2 ignored
- `cargo build --workspace --locked` — exit 0

See `local-verification.log`, `f05-pause-local-verification.log` and `f05-pause-recovery.log`.

## Result summary

| Case | Result | Notes |
|---|---|---|
| F-01 clean launch | PASS | Two final-binary launches produced native windows and empty stderr/stdout logs. Home and Settings were exercised in the interactive run. |
| F-02 hardware/model/inference | PASS | Hardware matched device. Real local Qwen GGUF inference returned exact output `foundation ready`. A real approved DeepSeek BYOK completion also returned exact output `foundation ready` with recorded cost 18 micro-USD under a 0.001000 USD budget. |
| F-03 persistent settings | PASS | Provider/model settings, jobs and asset records survived process restart. A fake non-production API key was stored through the platform secret-store path, survived restart as “configured”, was not found in app data/logs, and was cleared after the check. |
| F-04 offline and permissions | PASS | App ran with process network isolation denying non-loopback outbound network. Local inference completed; denied cloud request was visibly refused before provider call. Separate loopback listener recorded zero connection attempts for denied and over-budget requests. |
| F-05 job recovery | PASS after correction | The first evidence run proved terminate/reopen recovery and cancellation but did **not** implement or exercise explicit pause, so the initial F-05 pass wording was an overclaim. Correction evidence now shows scan job `fa0adede` pause-requested before termination, recovered as `paused` under the same ID after reopen, resumed as attempt 2/1, and completed once. Prior cancellation/resource cleanup evidence remains valid. |
| F-06 budget and assets | PASS | Duplicate fixture import produced one object file, `new object: false`, `new reference: true`, references `2`. Zero-budget cloud request was blocked preflight and loopback listener recorded no connection. |

**Engineering result: 6/6 milestone 0.1 hands-on cases passed.**\
**Gate #1 must remain open until explicit owner acceptance.** This report does not claim owner approval, visual approval, framework selection, release readiness, or milestone completion.

## F-01 — clean launch

Expected: build/install development app and launch twice; no crash; real UI displays Home and Settings.

Actual:

- `cargo build --workspace --locked` exited 0.
- Two final-binary smoke launches in an isolated test namespace remained running after 3 seconds.
- Both created native `1120x792` windows.
- Both stdout/stderr logs were 0 bytes.
- Interactive first launch displayed Home; Settings was opened and used.

Evidence:

- `f01-final-launch.log`
- `f01-first-launch.png`
- `f01-f03-second-launch-persistence.png`

## F-02 — hardware and model selection

Expected: hardware fields match device; run one local inference; approved BYOK request if credentials are available.

Actual:

- UI reported `Apple M6 · 12 cores · 32.0 GiB · aarch64`, matching the test machine.
- Model scan found 4 GGUF files. The `mmproj` projection artifact was not treated as a compatible standalone text model.
- Selected `Qwen3-4B-Instruct-2507-Q4_0.gguf` and ran the real app job `a36c8721`.
- Output visible in UI: `foundation ready · provider Local llama.cpp · model Qwen3-4B-Instruct-2507-Q4_0.gguf · cost 0 micro-USD`.
- Approved BYOK execution added after the first evidence run: DeepSeek OpenAI-compatible endpoint `https://api.deepseek.com`, model `deepseek-flash`, cloud permission explicitly enabled, conservative input/output prices configured, budget `0.001000` USD.
- Real inference job `f2119c72` succeeded on attempt 1/1 with visible output `foundation ready · provider OpenAI-compatible BYOK · model deepseek-flash · cost 18 micro-USD`.
- Recorded cost estimate was 18 micro-USD (`0.000018` USD), below budget. Cost is application accounting from returned token usage and configured prices, not an invoice audit.
- After process restart, Settings still showed DeepSeek configuration and `API key: configured in secret store`; Jobs still showed the same completed result.
- The credential was then cleared through the app. Recursive grep of isolated app data/logs for generic `sk-` secret prefix returned zero matches. OCR scan of committed BYOK evidence images found no `vladislav`, `/Users`, or `sk-` matches.

Evidence:

- `f02-f03-model-settings-redacted.png` (personal paths redacted)
- `f02-local-inference-result.png`
- `f02-byok-deepseek-settings-cropped.png`
- `f02-byok-deepseek-result.png`
- `f02-byok-key-cleared-cropped.png`
- `f02-byok-deepseek.log`
- Prior spike reports in `docs/evidence/f02-*.json`

## F-03 — persistent settings

Expected: save a setting and local record; quit/reopen; restored exactly; no plaintext API key in app storage/logs.

Actual:

- Settings were saved in encrypted storage.
- App process was terminated and reopened.
- Local provider/model state was restored; subsequent verification job using the restored model path succeeded.
- Durable job records and scan/inference results were visible after restart.
- A deliberately fake value `fake-gate-key-123456` was entered as a test API key. After restart the UI showed `API key: configured in secret store`.
- Recursive binary/text grep of the isolated app data directory and app stdout/stderr logs found no occurrence of that fake key (`grep_exit:1`).
- The fake key was cleared through the app after evidence capture.
- SQLCipher database header bytes were non-SQLite random ciphertext; plain `sqlite3` reported `file is not a database`.

Evidence:

- `f01-f03-second-launch-persistence.png`
- `f02-f03-model-settings-redacted.png`
- `f03-api-key-status-redacted.png`
- `f03-no-plaintext-secret.log`
- `f03-encryption-evidence.txt`

## F-04 — offline and permissions

Expected: disable network, deny cloud, trigger cloud task; zero outbound requests; clear refusal/fallback; local task still works.

Actual:

- The app was launched under a process sandbox denying outbound network except loopback. System network settings were not altered.
- Control check under the same sandbox: external HTTPS `curl` exited 6 (`Could not resolve host`); loopback HTTP `curl` exited 0.
- Local llama.cpp inference still completed with exact output `foundation ready`.
- Cloud provider was selected with cloud permission denied. Attempting inference produced: `Request blocked before any provider call: cloud provider openai-compatible is not authorized`.
- In a separate loopback listener check, denied cloud and over-budget attempts recorded only `listener-ready` and zero connections.

Evidence:

- `f04-sandbox-network.log`
- `f04-offline-local-inference.png`
- `f04-offline-cloud-denied.png`
- `f04-cloud-denied.png`
- `f04-loopback-listener.log`

## F-05 — job recovery

Expected: start real background job, pause, terminate/reopen; resume or cancel; one job ID; no duplicate committed result; accurate UI; cancellation releases resources.

Correction note: the original run demonstrated terminate/reopen recovery and cancellation, but it did not implement or exercise the required explicit user pause. Treating F-05 as passed at that point was an overclaim. The pause/resume correction below is the controlling evidence for that portion of the case.

Corrected pause/terminate/reopen/resume actual:

- Real model-scan job `fa0adede` was running with checkpoint `{"step":"scanning"}`.
- The Jobs `Pause` control was clicked. Before termination the same row showed `state running · control pause_requested · attempts 1/1`.
- App process 37961 was terminated with SIGTERM at `2026-12-14T06:45:43Z`.
- The same build, isolated data directory and keychain namespace were reopened. Startup recovery preserved the same job ID as `state paused · control none · attempts 1/1`; the paused job was not claimable by the worker.
- `Resume` was clicked at `2026-12-14T06:46:07Z`. The same job ID returned to `running` as attempt `2/1`.
- At `2026-12-14T06:48:33Z` the same job ID had completed once as `state succeeded · attempts 2/1`, with result `scan found 4 GGUF model(s)`. No duplicate model-scan job or duplicate committed scan result was visible.

Corrected pause evidence:

- `f05-pause-requested-before-terminate.png`
- `f05-pause-recovered-paused.png`
- `f05-pause-resumed-running.png`
- `f05-pause-resume-complete.png`
- `f05-pause-recovery.log`

Original recovery/cancellation evidence that remains valid:

- Verification job `330ad9b1` was running with checkpoint `starting-verification`.
- App process was terminated.
- After reopening, the same job ID `330ad9b1` was running as attempt `2/2`; no duplicate job ID appeared in the visible job list.
- The job then succeeded and displayed the model digest/output-check summary.
- A separate verification job `93e40104` was cancelled. UI diagnostics showed `cancelled:1`; process inspection showed no `llama-server` or watchdog process afterward.
- Terminating the app while a server had been active also left no llama/watchdog process.

Original recovery/cancellation artifacts:

- `f05-job-running-before-terminate.png`
- `f05-job-recovered-same-id.png`
- `f05-job-recovery-complete.png`
- `f05-job-cancelled.png`
- `process-cleanup.log`

Known granularity limitation: pause and cancellation are checkpoint/cooperative. They are not immediate interrupts while hashing a multi-GB model or while a provider call is blocked. Durable pause intent survives process termination before the next checkpoint for requeueable work; resume safely re-executes idempotent work under the same job ID rather than freezing at an exact byte/network operation. Cancellation resources were nevertheless released when cancellation was observed.

## F-06 — budget and assets

Expected: import same authorized test asset twice; one digest, second reference retained; over-budget request never sent.

Actual:

- Imported repository fixture `fixtures/foundation-test.txt` twice through the real app.
- UI after second import: digest `88f0df7c619d…`, `new object: false`, `new reference: true`, `references: 2`.
- Filesystem check found exactly 1 object file under the isolated asset root.
- Cloud was configured with positive input/output prices and budget `0.000000`.
- Attempting inference produced `cloud budget exceeded before network` in the UI.
- Loopback listener recorded zero connections.

Evidence:

- `f06-asset-dedupe-redacted.png` (personal source path redacted)
- `asset-object-count.log`
- `f06-budget-blocked.png`
- `f06-loopback-listener.log`


## Post-evidence hardening

After the interactive evidence run and during PR self-review, commit `fd471d9` hardened cloud budget preflight estimation: prompts now use a conservative byte-based upper bound plus a chat-envelope margin rather than the earlier characters-divided-by-four heuristic. This affects only cloud cost preflight/missing-usage fallback; it does not alter the local inference, persistence, asset, recovery, or denial evidence above. A dense-Unicode regression test was added. Local workspace verification after that commit: fmt/clippy/test/build exit 0; 44 passed, 0 failed, 2 ignored. Interactive evidence was not rerun solely for this hardening commit. Real BYOK execution was later added in the DeepSeek evidence above.

After the interactive pause evidence, commit `004ae71` hardened a narrow race in which a queued job could be claimed between the pause state read and conditional update. Automated fmt/clippy/test/build verification was rerun and passed (48 passed, 0 failed, 2 ignored). The interactive pause evidence was not rerun solely for this race hardening; the tested checkpoint pause/recovery path was unchanged.

## Limitations and non-claims

- The shell is provisional egui engineering scaffolding only. It is not final VD01 visual design and does not decide the production UI framework.
- No owner-approved Figma reference was used or claimed.
- Offline evidence uses process-level network isolation rather than changing owner machine Wi-Fi/network settings.
- Rebuilding an unsigned local binary can cause macOS Keychain to prompt before access to an existing keychain item; this is platform protection. A fresh keychain namespace did not prompt. Release signing/notarization remains future work.
- Model scanning currently hashes multi-GB GGUF files and can take tens of seconds. It is durable/backgrounded but pause/cancellation granularity is coarse.
- This evidence file does not close any issue or gate by itself. Owner acceptance is separately required.
