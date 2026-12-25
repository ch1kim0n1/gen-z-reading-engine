# ADR 0028: Windows adapters

Date: 2026-12-25
Status: Accepted.
Related: issue #216, decisions 83, 103 and 104, ADR 0008, ADR 0020, ADR 0024, ADR 0025

## Problem

The desktop app still had macOS tools in several platform edges: voices and audio conversion, the parser sandbox, the local model server's watchdog, self-update installation and finding Codex. Windows support is tracked outside the current beta under #216. These edges need explicit choices, not a collection of conditionals.

## Decision

1. **Use Windows itself for system voices and AAC.** `Windows.Media.SpeechSynthesis` lists installed voices and reads plain text. Text is not sent as SSML, so book text cannot give the voice commands. Media Foundation decodes sound for joining and writes AAC in an MPEG-4 file at 44.1 kHz. The Windows AAC encoder's lowest rate is 96 kbit/s. The Mac converter uses 48 kbit/s, so the Windows files are about twice as big. System voices and saving recordings as files are available on macOS and Windows. On other systems narration needs a downloaded voice, recordings stay WAV and file export is not offered.
2. **Run the Windows parser child in an AppContainer and a job object.** The container has no capabilities, so it has no network access. Apart from what Windows shows every AppContainer, the starter tries to add one access entry to the program and one to `pdfium.dll`, each for generic read and execute. The added entries grant no write access. Where Windows already shows the program, adding it can fail without harm. The child's environment carries only `GZRE_PDFIUM_PATH`, `LOCALAPPDATA`, `SystemRoot`, `TEMP` and `TMP`. The job object ends the child with the app, caps its memory, allows only one active process and ends it on an unhandled exception. The child is always created with these attributes. If the program itself cannot be read, the child does not start; there is no unsandboxed fallback.
3. **End `llama-server` with a job object.** On Windows the server is assigned to a kill-on-close job. The app holds the only job handle, so the server ends when the app exits or crashes. The server is also started without a console window.
4. **Swap Windows updates file by file.** Windows cannot exchange two folders in one step as macOS does, and a running program cannot be overwritten. Each file in the installed app and the stored copy changes place, with the program last. `uninstall.exe` belongs to the installer and does not move. If a file cannot be moved, the files already swapped are swapped back where possible. A power cut has no such rollback, only a file left under its `.swap` name is put back at the next swap. It can leave old and new files mixed across the two folders, `.swap` files, or a program whose support files belong to another version. Because the program is last, a cut before that step leaves the old program in place, but not necessarily a working old app. The recorded update state is written before the swap and can disagree with what is on disk after a power cut.
5. **Find Codex on the Windows PATH.** A `codex.exe` executable is used directly. For an npm installation, the app does not run `codex.cmd`. It finds `node_modules/@openai/codex/bin/codex.js` behind that batch file and runs it with `node.exe`, either beside the installation or from PATH. Windows already gives the app its PATH, so no login shell is started.
6. **Use the `windows` crate at 0.61.3.** The direct Windows dependencies use the version already pinned in `Cargo.lock` and used by `gzre-ocr` and the Tauri stack, with only the features needed by speech, Media Foundation, file replacement, job objects and AppContainer isolation.

7. **Bundle XCharter for reading text and headings.** The design uses Charter, which only macOS has. XCharter is an extension of Bitstream Charter under the same free license, and the style sheet already named it. A Mac finds its own Charter first and never loads these files. Interface text uses Segoe UI on Windows, because the license of the San Francisco font does not allow it there.

## Limits

- This is Windows x64 work. It does not cover Intel Mac. The owner made Windows part of the public beta from 1.0.0-beta.1.1.8, which changes the scope recorded in ADR 0023.
- The file boundary is weaker than on a Mac in one way. The Mac profile denies all of `/Users`. An AppContainer can still open a file whose own access list names all app packages, wherever it is. Windows puts such entries on its own folders and on Program Files, rarely on a person's files.
- Folder entries are not flushed after a rename, as `gzre-assets` already did on Windows. The order of renames then rests on the journal of NTFS.
- The AppContainer profile and its access entries can remain on the machine. They name only the app container, the program and `pdfium.dll`.
- The Windows parser sandbox does not use a separate machine or user. It is the operating system's application boundary plus the job object.
- Creating or assigning the `llama-server` job can fail, and there is a short interval before assignment. In those cases the job cannot end the server.
- The update swap is ordered and reversible on an ordinary file error, but it is not a transaction across a power cut.

## Options not taken

- **Cloud speech for the built-in voice.** It would send book text to a provider and charge by use. Downloaded local voices remain a separate choice.
- **Only a parser process boundary, or only a job object.** Neither one restricts network and file access by itself.
- **A separate Windows user, sandboxed virtual machine or container service for parsing.** Stronger separation, but much more setup for a desktop app and not needed for the current process model.
- **A shell watchdog for `llama-server`.** It adds another process to supervise and can fail independently. The job object is kept by Windows itself.
- **A two-rename or copy-over update.** A crash between renames can leave no app, and Windows will not overwrite the running program.
- **Running `codex.cmd`.** The batch file cannot be handed a prompt of several lines. Running the Node script directly avoids that layer.
- **New handwritten Win32 bindings or a newer `windows` crate.** The pinned crate already provides the needed API surface, and handwritten bindings would duplicate it with more unsafe code.

## Rollback

Remove the Windows-only branches and direct `windows` dependencies. macOS keeps its existing implementations. No library schema or user data migration is part of this choice.

## Owner approval evidence

On 2026-12-25 the owner wrote on pull request #289: "I approve ADR 0028, including the XCharter font" (https://github.com/ch1kim0n1/gen-z-reading-engine/pull/289#issuecomment-8063122450). The same day the owner wrote on pull request #295: "I approve Windows being part of the 1.1.8 beta, and Segoe UI for the interface text on Windows." (https://github.com/ch1kim0n1/gen-z-reading-engine/pull/295#issuecomment-8063228366).
