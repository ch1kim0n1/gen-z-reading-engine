# Product requirements — discovery baseline

## Mission
Make recorded knowledge accessible, understandable, interconnected and individually teachable. This is an independent personal university, not a standardized reading curriculum or a chatbot that summarizes PDFs.

## Audience and jobs to be done
Primary: nonfiction learners, self-directed students, founders, technical professionals, researchers and people seeking efficient alternatives to long-form reading. Example collections: startups, enterprise software, defense technology, autobiographies and scientific literature. Users want to learn, remember and apply knowledge, not just consume summaries. Do not assume all readers prefer visuals; optimize for observed outcomes and explicit preference.

## Principles
Visual-first; knowledge-connected; adaptive; local-first; source available under [MITNC-1.0](../LICENSE); source-verifiable; infinitely explorable. Preserve original meaning and uncertainty. No required accounts, subscription, daily lessons, streaks or forced assessments. Progressive disclosure rather than feature-free minimalism. **Visual identity (VD01):** global spaces are a cosmic knowledge universe; selecting a book immerses the learner in the book's own colors, typography and visual language. Rich relevant imagery and interactive content are essential. Shared controls, original source fidelity, accessibility and personalization remain invariant. See [visual direction](VISUAL-DIRECTION.md); exact styling awaits owner-supplied Figma.

## Functional requirements (IDs are proposed traceability labels)
| ID | Domain | Required behavior |
|---|---|---|
| LIB | Library | PDF-first import, EPUB, papers, collections/tags, editions, metadata, manual organization with suggestions, original reader and annotations |
| ING | Ingestion | TOC-authoritative chapters, progressive processing, OCR, figures, equations, tables and footnotes; recoverable indexing |
| RET | Retrieval | Keyword/vector hybrid search across all content, source-grounded context, cross-book answers and citations |
| KG | Knowledge | Persistent global graph, workspace restrictions, canonical concepts with author variants, competing arguments, provenance, editable notes/edges, incremental updates |
| EDU | Teaching | Optional onboarding, personalized objectives, adaptive lessons, contextual examples, dynamic length/difficulty, alternate teaching strategies, customizable characters |
| WS | Workspace | Persist generated components, links, quizzes, diagrams, comics, notes, audio, follow-up branches, session position and versions under book/chapter/concept |
| VIS | Visualization | Interactive diagrams, maps, plots, animations, timelines, comparison tables, equations, scenario branches and validated simulations |
| COM | Comics | Approved generation of manga/comic chapters, persistent characters, storyboard and editable panels, source-grounded narrative |
| MED | Multimedia | YouTube concept/segment recommendations, saved approved embeds and references, authorized offline media; TTS modes and synchronized navigation; optional generated illustrations |
| MST | Mastery | Separate exploration from evidence-based mastery, optional adaptive assessment, misconception tracking, retention estimates, on-demand practice |
| DISC | Discovery | Learning paths, prerequisites, gaps, book and research recommendations, opposing evidence and approved external material |
| RES | Research | arXiv/paper ingestion, methodology, hypotheses, results, limitations, citations, original-language evidence |
| DATA | Ownership | Complete portable workspaces, backup, encryption, optional encrypted sync/self-hosting, deletion choices |
| INF | Inference | Hardware-aware task routing, local models, official API/auth integrations, BYOK, budgeted fallback and model manager |
| EXT | Ecosystem | Plugin SDK/marketplace, publisher partnerships, paid convenience, optional hosted service and mobile companion; timing unresolved |

## Core experience
Home resumes learning. Import document; show available source immediately while indexing continues. User chooses chapter, concept or objective; engine assembles an interactive lesson with citations and optional media. User explores, asks follow-ups, takes notes, optionally assesses mastery and returns later. Accepted additions become persistent knowledge objects. Every generated claim is linked to evidence or visibly labeled as inference/fiction/uncertainty. Reading the source remains possible at any moment.

## Scope and release
Decision 116 requires all approved features before public release; explicitly eventual ecosystem capabilities create a scope ambiguity. Proposed: internal versions/private alphas are allowed; public macOS 1.0 includes the complete initial product; Windows, commercial marketplace partnerships, mobile and hosted expansion have separate gates subject to approval. Learning paths/mastery/gaps follow the first internal core milestone, not an excuse to omit them from public 1.0. See ROADMAP and OPEN-DECISIONS.

## Nonfunctional requirements
Rust-first, native dependencies allowed. Offline core on supported hardware; no silent cloud transfer. Configurable provider and collection permissions. Local telemetry opt-in. Transactional storage, verified backup/restore, signed updates, resource-aware jobs, cost preview and control. Secure untrusted document handling, validated components, isolated simulations and plugins. Accessible keyboard/screen-reader experience, captions, reduced motion, alternatives. Multilingual lessons and preserved original-language citations. Performance and educational quality must be tested, not asserted.

## Non-goals
No mandated daily learning, arbitrary follow-up depth caps, credential/certificate issuance, unauthorized ebook/video downloads, model training as a prerequisite, mandatory account or cloud. No public sharing of rights-restricted source material. No fixed learning-style taxonomy treated as fact.
