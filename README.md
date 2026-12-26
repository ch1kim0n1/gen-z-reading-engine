<p align="center">
  <img src="brand/png/app-icon-512.png" width="128" alt="Gen Z Reading Engine app icon: a book circled by an orbit">
</p>

<h1 align="center">Gen Z Reading Engine</h1>

<p align="center"><strong>A private, personalized university powered by your own library.</strong></p>

<p align="center">
  <img src="docs/screenshots/library.jpg" width="880" alt="The library: the book you are reading on top with a Continue reading button, then four books as covers">
</p>

| A lesson | A check with feedback |
|---|---|
| <img src="docs/screenshots/lesson.jpg" alt="A lesson on the Five Constant Factors with its goal and key idea, each linked to the section it comes from"> | <img src="docs/screenshots/quiz.jpg" alt="A multiple choice question answered correctly, with a short explanation"> |

| The original text beside the lesson | A chapter as a path of ideas |
|---|---|
| <img src="docs/screenshots/reader.jpg" alt="The book's own text open in a panel next to the lesson"> | <img src="docs/screenshots/chapter.jpg" alt="A chapter summary and its concepts in the order to learn them"> |

| A book, colored by its cover | What you know |
|---|---|
| <img src="docs/screenshots/book.jpg" alt="Meditations: the chapter list and a chapter ready to turn into lessons, in the colors of the cover"> | <img src="docs/screenshots/knowledge.jpg" alt="The Knowledge page with the next concept to study"> |

<p align="center">
  <img src="docs/screenshots/local-models.jpg" width="640" alt="AI provider settings with local models ranked for this computer">
</p>

<sub>Screenshots from the desktop app built from the main branch (1.0.0-beta.1.1). The books are in the public domain; the lessons shown were written by a local model (Qwen3 4B). Logo, icons and sounds: [brand kit](brand/README.md).</sub>

## Install on Windows

Needs Windows 11 on a 64-bit Intel or AMD computer.

1. [Download the Windows installer](https://github.com/ch1kim0n1/gen-z-reading-engine/releases/download/v1.0.0-beta.1.1.8/Reading-Engine-1.0.0-beta.1.1.8-windows-x64-setup.exe) (1.0.0-beta.1.1.8), open it and follow the steps. It installs for your user account only.
2. Windows may show "Windows protected your PC", because this beta has no paid signing certificate. Press More info, then Run anyway.

The [release notes](docs/releases/v1.0.0-beta.1.1.8.md) say how to check the file and list the known limits.

## Install on a Mac

Needs a Mac with Apple silicon (M1 or later) and macOS 13.3 or later.

**By hand:** [download the beta](https://github.com/ch1kim0n1/gen-z-reading-engine/releases) and follow the [release notes](docs/releases/v1.0.0-beta.1.1.9.md), which also list the known limits.

**With Claude Code:** open Claude Code on your Mac and paste this prompt.

```text
Install Gen Z Reading Engine on this Mac from https://github.com/ch1kim0n1/gen-z-reading-engine

First check that this is an Apple silicon Mac on macOS 13.3 or later. If it is not, stop and tell me.

If the library folder (~/Library/Application Support/dev.GenZReadingEngine.Gen-Z-Reading-Engine)
exists, quit any running copy of the app and copy the folder to a new dated backup folder. Never
delete or change the library. If the app is already in /Applications, tell me its version, and do
not replace a newer version with an older one unless I say so.

Then ask me which install I want:

A) The published beta. Ask me to download the newest .dmg and its .sha256 file in my browser
   from the repository's Releases page, so macOS marks them as downloaded. Check that the
   checksum matches, then copy the app to /Applications. macOS will block the first launch
   because the beta is not notarized. Do not remove the quarantine flag or turn off Gatekeeper:
   show me the steps from the release notes and let me do them.

B) A build of the main branch (newer interface, as in the README screenshots). Check for Xcode
   command line tools, stable Rust 1.89 or newer and Node 20.19+ or 22.12+, and ask before
   installing any that are missing. Clone the repository, then run ./scripts/fetch-pdfium.sh
   and npm --prefix ui ci. From crates/desktop run this command:
   ../../ui/node_modules/.bin/tauri build --bundles app
   Then copy target/release/bundle/macos/Gen Z Reading Engine.app to /Applications.

Finally, open the app and tell me what you did, which version is installed and where the backup
is. If macOS asks for my keychain password, I will answer it myself.
```

Gen Z Reading Engine is a free, local-first reading app written in Rust. Its source is public under [MITNC-1.0](LICENSE).

> Product design baseline: 2026-12-13. Discovery complete (134 decisions); primary UI/UX direction approved (24 decisions), refined by VD01 (cosmos / book worlds). Educational effectiveness is not yet validated.

## What it does
- Imports books as PDF or EPUB, scanned pages included (text recognition runs on your computer).
- Maps the main ideas of each chapter and builds a lesson for each one, with quotes linked to their page.
- Checks what you understood with questions and decision scenarios, and tracks that separately from what you have only read.
- Offers review, learning paths, knowledge gaps, highlights, notes and search.
- Reads aloud, handles papers and videos, and can draw lesson pictures and comics with your ChatGPT plan (through Codex) or an OpenAI key.
- Runs the AI on your computer, or through a cloud provider with your own key and a spending limit. No account.
- Keeps an encrypted library, encrypted backups and a portable library copy.

## Documentation
| Document | Purpose |
|---|---|
| [Product requirements](docs/PRD.md) | Scope, personas, capabilities, product principles |
| [Decision register](docs/DECISIONS.md) | All 134 approved discovery decisions |
| [Architecture](docs/ARCHITECTURE.md) | Rust modules, knowledge ontology, ingestion, retrieval, storage and security |
| [Adaptive learning](docs/LEARNING.md) | Learner state, teaching policy, assessment, retention, discovery |
| [Visual direction: cosmos and book worlds](docs/VISUAL-DIRECTION.md) | Approved visual rationale, theme isolation, incoming Figma reference and acceptance |
| [Approved UI/UX design](docs/UI-UX-DESIGN.md) | 24 approved decisions, screen contracts, interaction flows and Figma handoff |
| [UX and multimedia](docs/UX.md) | User journeys, chapter workspaces, UI, rendering and media |
| [Roadmap and backlog](docs/ROADMAP.md) | Internal milestones, work packages, acceptance gates |
| [Evaluation](docs/EVALUATION.md) | Technical and educational verification |
| [Governance and ecosystem](docs/GOVERNANCE.md) | Licensing, business, distribution, rights |
| [Open decisions and risks](docs/OPEN-DECISIONS.md) | Proposed additions, unresolved tradeoffs, research gates |

## Status
**Public beta.** 1.0.0 beta 1 for macOS was the first public build, and 1.0.0 beta 1.1.8 is the first for Windows. The app runs lessons, review, learning paths, search, narration, comics, papers, backups and library copies, with AI on your computer or through your own API key. The [progress dashboard](docs/PROGRESS.md) says what is checked and what is open. Educational effectiveness is not yet validated. To run it from source, see [BUILD](docs/BUILD.md).

## License
The current source uses [MIT + NO CLAUDE (MITNC-1.0)](LICENSE). You can use, change and sell the code under its terms. Keep the notices and the exclusion of Anthropic and the other parties defined in section 2.

[Beta 1.1.7](https://github.com/ch1kim0n1/gen-z-reading-engine/blob/v1.0.0-beta.1.1.7/LICENSE) and earlier published betas keep their AGPL-3.0-only terms. [Third-party libraries](THIRD-PARTY-NOTICES.txt), books, generated lessons and AI models keep their own terms. See [ADR 0027](docs/adr/0027-local-speech.md) for the local voice engine and its license checks.

Education adapts to the individual, not the individual to education.

## AI engineering and project tracking
- [AGENTS.md](AGENTS.md): canonical agent operating contract ([AGENT.md](AGENT.md) alias)
- [rules.md](rules.md): mandatory engineering, quality, security and approval rules
- [Progress dashboard](docs/PROGRESS.md) and [machine-readable backlog](docs/BACKLOG.json)
- [Project management](docs/PROJECT-MANAGEMENT.md), [native project setup](docs/PROJECT-BOOTSTRAP.md), [handoff](docs/HANDOFF.md), [ADRs](docs/adr/README.md)
- [Live GitHub issues](https://github.com/ch1kim0n1/gen-z-reading-engine/issues): 10 gate issues, 53 implementation packages, 5 owner decisions.

- [Milestone acceptance tests](docs/MILESTONE-ACCEPTANCE.md): 58 planned hands-on app tests across ten gates.
