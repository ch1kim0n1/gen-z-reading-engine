<p align="center">
  <img src="brand/png/app-icon-512.png" width="128" alt="Gen Z Reading Engine app icon: a book circled by an orbit">
</p>

<h1 align="center">Gen Z Reading Engine</h1>

<p align="center"><strong>A private, personalized university powered by your own library.</strong></p>

<p align="center">
  <img src="docs/screenshots/library.jpg" width="880" alt="The library: four books with their original covers">
</p>

| A book, colored by its cover | Reading the original text |
|---|---|
| <img src="docs/screenshots/book.jpg" alt="Meditations: chapters on the left, a chapter ready to turn into lessons"> | <img src="docs/screenshots/reader.jpg" alt="The reader showing the first book of Meditations"> |

<sub>Screenshots from the desktop app with public-domain books from Project Gutenberg. Logo, icons and sounds: [brand kit](brand/README.md).</sub>

**[Download the beta for Mac](https://github.com/ch1kim0n1/gen-z-reading-engine/releases)** (Apple silicon, macOS 13.3 or later). Install steps and known limits are in the [release notes](docs/releases/v1.0.0-beta.1.md).

An independent, Rust-first, local-first, open-source personal knowledge and education operating system for nonfiction books, research papers and authorized multimedia. Books are the input; understanding is the output.

> Product design baseline: 2026-12-13. Discovery complete (134 decisions); primary UI/UX direction approved (24 decisions), refined by VD01 (cosmos / book worlds). Educational effectiveness is not yet validated.

## What it will do
- Import PDF/EPUB libraries and research papers, organize collections, and preserve original source documents.
- Build hybrid retrieval and a persistent cross-book knowledge graph with evidence, competing claims and personal notes.
- Turn chapters into adaptive, interactive lessons: visual explanations, animated diagrams, comics/manga, videos, audio, simulations and scenarios.
- Let learners explore concepts indefinitely, restore previous sessions and permanently enrich chapter workspaces.
- Track demonstrated mastery separately from exploration, identify gaps and recommend learning paths and new sources.
- Run locally with supported hardware, or use explicit, budgeted BYOK providers; no mandatory account or cloud.

## Documentation
| Document | Purpose |
|---|---|
| [Product requirements](docs/PRD.md) | Scope, personas, capabilities, product principles |
| [Decision register](docs/DECISIONS.md) | All 134 approved discovery decisions |
| [Architecture](docs/ARCHITECTURE.md) | Rust modules, knowledge ontology, ingestion, retrieval, storage and security |
| [Adaptive learning](docs/LEARNING.md) | Learner state, teaching policy, assessment, retention, discovery |
| [Visual direction — cosmos / book worlds](docs/VISUAL-DIRECTION.md) | Approved visual rationale, theme isolation, incoming Figma reference and acceptance |
| [Approved UI/UX design](docs/UI-UX-DESIGN.md) | 24 approved decisions, screen contracts, interaction flows and Figma handoff |
| [UX and multimedia](docs/UX.md) | User journeys, chapter workspaces, UI, rendering and media |
| [Roadmap and backlog](docs/ROADMAP.md) | Internal milestones, work packages, acceptance gates |
| [Evaluation](docs/EVALUATION.md) | Technical and educational verification |
| [Governance and ecosystem](docs/GOVERNANCE.md) | Open source, business, distribution, rights |
| [Open decisions and risks](docs/OPEN-DECISIONS.md) | Proposed additions, unresolved tradeoffs, research gates |

## Status
**Public beta.** 1.0.0 beta 1 for macOS is the first public build. It runs lessons, review, learning paths, search, narration, comics, papers, backups and library copies, with AI on your Mac or through your own API key. The [progress dashboard](docs/PROGRESS.md) says what is checked and what is open. Educational effectiveness is not yet validated. To run it from source, see [BUILD](docs/BUILD.md).

## License
[AGPL-3.0](LICENSE). Libraries inside the app: [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt). Books, generated lessons and AI models keep their own terms.

Education adapts to the individual, not the individual to education.

## AI engineering and project tracking
- [AGENTS.md](AGENTS.md) — canonical agent operating contract ([AGENT.md](AGENT.md) alias)
- [rules.md](rules.md) — mandatory engineering, quality, security and approval rules
- [Progress dashboard](docs/PROGRESS.md) and [machine-readable backlog](docs/BACKLOG.json)
- [Project management](docs/PROJECT-MANAGEMENT.md), [native project setup](docs/PROJECT-BOOTSTRAP.md), [handoff](docs/HANDOFF.md), [ADRs](docs/adr/README.md)
- [Live GitHub issues](https://github.com/ch1kim0n1/gen-z-reading-engine/issues): 10 gate issues, 53 implementation packages, 5 owner decisions.

- [Milestone acceptance tests](docs/MILESTONE-ACCEPTANCE.md) — 58 planned hands-on app tests across ten gates.
