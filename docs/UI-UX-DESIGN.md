# Approved UI/UX design decisions — Figma handoff baseline

**Owner-approved direction: 2026-12-13.** 24 primary design decisions, in addition to the 134 product discovery decisions in [DECISIONS.md](DECISIONS.md). This document is authoritative for UI/UX defaults, behavior and exclusions. It refines [UX.md](UX.md) without removing previously approved capabilities. In conflicts, these later explicit UX selections govern presentation; escalate genuine product conflicts to the owner. The later owner-approved [VD01 visual direction](VISUAL-DIRECTION.md) refines UX24 and takes precedence over conflicting presentation language below. New owner-supplied Figma references are pending; earlier assistant mockups are exploratory only. No implementation or tested design is claimed.

## Decision register

| ID | Area | Approved direction |
|---|---|---|
| UX01 | Philosophy | Apple-quality application infrastructure, Gen Z-friendly educational content; elite, useful intellectual workstation rather than a generic AI dashboard. |
| UX02 | Shell | Traditional desktop application initially; highly customizable, becoming an adaptive workstation through optional panels and layouts. |
| UX03 | Navigation | Hybrid feature/activity navigation: Home, Library, Learn, Universe, Discover, Notebook; pinned items and Settings. |
| UX04 | Workspaces | Persistent workspace tabs, optional split views, independently restored session states; advanced layout features progressively disclosed. |
| UX05 | AI interaction | Ubiquitous contextual intelligence: global command palette, selection/context actions, optional assistant inspector, workspace-aware prompt bar. Generated content can persist in the workspace. |
| UX06 | Home | Customizable intelligence dashboard with personal-university configuration by default: continue learning, objectives, useful progress and recommendations. Rearrange, resize, remove and add widgets; save presets. |
| UX07 | Library | Visual bookshelf (Apple Books-style), cover-first browsing and collections. Advanced research-table mode was not selected; do not assume it is required. |
| UX08 | Book entry | Library cover opens dedicated book overview; Home Continue Learning resumes previous activity; explicit Read Original opens the original document. |
| UX09 | Original reader | Distraction-free Apple Books-style reader; AI explanation and annotation tools appear on text selection, not in a permanently visible sidebar. |
| UX10 | Reader/lesson linkage | Synchronized reader and lesson navigation with linked citations; single pane by default, optional side-by-side split view. |
| UX11 | Chapter workspace | Adaptive workspace with scrollable interactive editorial lesson as default, alternate canvas, comic, listening and practice views sharing persistent chapter objects. |
| UX12 | Lesson composition | Adaptive editorial experience: coherent, uniquely composed visual narrative on top of consistent educational coverage; adapt format to material and learner, not source meaning. |
| UX13 | Expansion | Persistent knowledge branches; inline expansion default, optional deeper exploration panel and separate tab. Collapse, reopen, edit and preserve parent relationships. |
| UX14 | Universe | Interactive semantic knowledge universe; organized knowledge atlas default, unrestricted graph available. Hierarchical clusters, semantic zoom, progressive loading and filtering for large libraries. |
| UX15 | Concept inspector | Permanent concept-centric learning workspace independent of its source books; single click quick preview, double click full inspector, open as tab for cross-book synthesis. |
| UX16 | Comics | Vertical-scrolling interactive webtoon default; traditional manga alternative. Retain persistent characters, contextual explanations, citations and individual panel regeneration. |
| UX17 | Media | Integrated media ecosystem: embedded default, immersive dedicated player, persistent mini-player with background playback, synchronized transcripts and concept highlighting. |
| UX18 | Curriculum | Adaptive personal curriculum; linear progression default, optional branching skill tree. Adjust to objectives, prerequisites, mastery, gaps and imported sources. |
| UX19 | Progress | Intellectual development profile plus traditional reading progress. Exploration, completion and demonstrated mastery are distinct. **No gamification: no XP, levels, streaks, badges or achievements as engagement mechanics.** |
| UX20 | Search | Unified keyword/semantic/cited answer and command search, globally accessible via Cmd+K; prioritize current section/group/book before broadening when local results are insufficient. Explicit scope override and result provenance; external discovery requires approval. |
| UX21 | Notebook | Intelligent research notebook with Apple Notes-style default presentation; rich content, linked sources/concepts, backlinks, synthesis, comparison and lesson creation. |
| UX22 | Onboarding | Progressive minimal setup: choose intelligence provider, import first book, generate first interactive lesson; preferences and advanced settings introduced in context. |
| UX23 | Customization | Central settings + contextual customization + saved workspace presets; application, workspace and content levels; reversible defaults and exportable configurations. |
| UX24 | Visual system and density | Cosmic global shell and book-specific immersive themes (see VD01), restrained professional chrome, expressive educational content, light/dark accessibility and user overrides, native-quality controls, context-adaptive density and editorial typography. Compact shell, spacious lessons, dense research when useful, adjustable reader typography. Subtle functional motion; accessible controls. |

## Screen and navigation contract

The shell has a primary navigation sidebar, a main workspace with persistent tabs, and optional contextual panes. Default: familiar single main pane, without forcing users to manage a multi-panel workstation. Sidebar resizability/collapse, pinning and ordering, resizable contextual panels, layout restoration and session persistence are intended interaction details; exact dimensions and keyboard mappings beyond Cmd+K are pending design implementation. Keep advanced controls hidden until relevant; never hide the primary task behind settings. Restore the user's chosen layout and workspace state on revisit.

| Screen | Default hierarchy and primary actions |
|---|---|
| Home | Continue Learning prominent; active learning objectives and paths, concepts explored, verified mastery, actionable recommendations, recently opened books; customize dashboard. Empty state guides import. |
| Library | Covers with title/author, collections, import, sorting/filtering and search. Select cover to open book overview; preserve source/processing state. No mandated table view. |
| Book overview | Cover/title/author, indexing state, Continue Learning, Read Original; chapter list (authoritative TOC), chapter progress, Knowledge, Notes, Media. Show explored separately from assessed mastery. |
| Reader | Original document, page/chapter controls, typography/margins as supported by format, contextual selection actions, highlights/bookmarks. Switch to matching lesson or optionally split. |
| Chapter | Header with chapter identity and useful lesson metadata; scrollable source-linked educational narrative, dynamic visuals, examples and optional practice. Alternate learning views without discarding shared state; contextual prompt/actions. |
| Concept workspace | Concept identity and definition, sources, relations, perspectives, evidence of understanding; generate lesson, compare authors, visualize, practice, add to path, explore links. |
| Universe | Atlas of domains and clusters, semantic zoom, scope/type/source filters, unrestricted graph alternative, context inspector and links into chapter/concept workspaces. |
| Learn | Objectives, adaptive paths, linear progression, optional skill tree, evidence-based knowledge profile and gaps, practice entry points. |
| Discover | Relevant source/media recommendations with rationale, evidence/provenance and approval prior to external retrieval/import where required. Detailed screen layout pending. |
| Notebook | Familiar notes/folders, rich editor, highlights/bookmarks, linked sources, concepts and backlinks, synthesis and lesson creation. |
| Media | Embedded content, expanded player and mini-player; speed/voice, captions/transcript, navigation to linked passage or concept. |
| Settings | Categories for appearance, providers, privacy, storage, accessibility, sync/backups, characters and learning profile; workspace and content controls surfaced contextually. |

## End-to-end user flows

1. **First value:** install/open -> minimal provider setup (local or authorized BYOK) -> import book -> processing/progressive availability -> book overview -> generate first interactive lesson. Do not require all preferences before first value. Preserve original viewing even if AI is unavailable where technically supported.
2. **Library:** browse cover/collection -> select cover -> overview -> choose chapter/Continue Learning/Read Original. Home Continue Learning restores prior activity, chapter, relevant scroll/page position, selected branch and media position as applicable.
3. **Manual read:** open original -> select passage -> contextual highlight/note/explain/visualize/ask -> optional lesson or split view -> linked citation opens exact source passage and surrounding context. No permanently visible assistant in default reader.
4. **Lesson:** select chapter -> generate on demand or reopen existing lesson -> adaptive editorial content -> interact with diagram/simulation/example -> inline expansion -> optional exploration inspector/tab -> persist branch. Revisit does not silently regenerate. Alternate views reuse shared chapter objects.
5. **Universe:** open atlas -> domain -> subject cluster -> individual concept -> quick preview/full inspector -> open independent concept tab -> inspect competing author views and sources -> generate cross-book lesson or add to path. Raw graph alternative is explicit rather than default.
6. **Search:** invoke Cmd+K or search within current screen -> show scoped results with provenance -> broaden to related/global content if local results insufficient -> open result in context or tab -> optionally request cited synthesis. Manual scope override; explicit external approval.
7. **Comic:** request/select educational comic -> select persistent characters and style -> review storyboard and estimate/permissions -> generate -> read webtoon or traditional manga -> inspect dialogue/citations -> regenerate individual panel if requested -> save assets and revisions.
8. **Media:** embedded audio/video -> expand to dedicated player or navigate away with mini-player -> maintain position and synchronized transcript/concept/source links. External media remains subject to approval and authorized access.
9. **Curriculum:** create objective -> inspect proposed modules and prerequisites -> edit/accept -> learn via linear course or skill tree -> optional assessment -> feedback and evidence -> adapt path and surface gaps. Mere completion does not establish mastery.
10. **Notebook:** highlight or create note -> connect to passage/concept -> edit rich content and inspect backlinks -> synthesize/compare or generate a lesson -> preserve provenance and user edits.
11. **Customize:** adjust contextual controls or central settings -> save personal preset -> restore default or previous configuration; preserve accessibility and individual workspace state.
12. **Correct and recover:** inspect claim/source -> edit/report -> show dependent objects and stale status -> approve targeted regeneration; retain versions. Cancel/retry failed jobs without losing successful content. Export/delete with scope/dependency preview per product requirements.

## Context-aware search precedence

| Location | Priority before fallback |
|---|---|
| Home | Global knowledge universe |
| Collection/group | Current collection -> library -> broader universe |
| Book | Current book -> related books -> universe |
| Chapter | Current chapter -> parent book -> universe |
| Concept | Current concept and attached branches -> related concepts -> universe |
| Notebook | Personal notes -> associated sources -> universe |

Use keyword and semantic retrieval; scope is visible and overridable. Broaden when scoped retrieval is insufficient, not simply because global hits exist. Exact ranking, sufficiency thresholds, result grouping and command disambiguation require testing. Never treat broader external retrieval as implicitly authorized. Cited answer links must identify source and passage; distinguish AI interpretation from author claims and external evidence.

## Component and interaction inventory for Figma

- Native window chrome, sidebar/navigation rows, pinned items, tabs, split dividers, breadcrumbs, toolbar, contextual inspector, command/search palette.
- Dashboard widgets and widget editing controls; book cover card/grid, collection controls, import queue/progress/errors, book overview/chapter rows.
- Source reader controls, text selection toolbar, annotations, passage/citation popover, synchronized source/lesson state.
- Editorial lesson renderer: headings, text, quotes, tables, diagrams, plots, simulations, equations, scenarios, assessments, media and source links; contextual action menu, inline expansion, branch navigator, component add/reorder/hide/edit/regenerate/restore controls.
- Universe clusters/nodes/edges, semantic zoom, filters, concept preview, inspector, author-perspective comparison, concept workspace and related links.
- Webtoon panels, manga page navigation, storyboard and panel editing/regeneration; embedded/full/mini player, captions/transcript.
- Learning path modules, prerequisite links, skill tree, reading progress, mastery evidence/gaps; notebook list/editor/backlinks; provider setup, settings, preset management and permissions dialogs.
- Design states to specify for relevant components: default, hover, pressed, selected, focus-visible, disabled, loading/progressive, empty, partial/offline, error/retry, permission/cost confirmation, success and destructive confirmation. Not all states apply to every component.

## Visual and accessibility contract

Application chrome is restrained, high-quality and familiar: stable navigation and controls over a night-sky global environment; book-scoped workspaces adopt the selected book's own colors, typography, surfaces and imagery. See [VD01](VISUAL-DIRECTION.md) for rationale, route scoping, theme fallback and Figma precedence. Use expressive visual language within actual educational content (diagrams, comics, simulations) rather than excessive ornamental UI. Light and dark themes; avoid gratuitous gradients, unnecessary rounded containers, decorative motion and generic AI dashboard styling. Educational typography is editorial and spacious; shell controls compact; research density higher as appropriate. Original reader allows adjustable text, spacing and margins where source format permits. Provide keyboard navigation, visible focus, meaningful screen-reader semantics, captions/transcripts, adequate contrast, adjustable size and reduced motion; accessible alternatives for visualizations. Do not equate information density with illegibly small text.

## Design implementation and verification (pending)

These are **handoff requirements/proposed verification cases**, not new owner-approved product decisions or passed tests:

- Establish tokens for color, semantic states, type scale, spacing, radius, elevation, sizing, density, motion, focus and contrast; define cosmic and book-world semantic themes with accessibility/user overrides, and responsive/minimum-window behavior.
- Build reusable component variants and state matrix in Figma; design all screen inventory entries and edge states above. Annotate layout resizing, keyboard interaction, source provenance and focus order. Exact palette, typography choices, dimensions, spacing, transitions and minimum window sizes were not approved in discovery.
- Prototype first value, library/overview/resume, reader/lesson synchronization, branch persistence, universe/concept navigation, scoped search, multimedia, learning path, notes and customization.
- Demonstrate that a large multi-book library remains navigable through clustering and semantic zoom; verify performance in engineering (no unapproved numerical threshold).
- Validate scope-first search, explicit expansion, source fidelity, persistent state and distinction between progress and mastery. Test no-gamification exclusion and no permanent AI sidebar in default reader.
- Review accessibility, empty/loading/error/offline states, permission/cost gates, import without AI and recovery. Map design acceptance to existing [milestone tests](MILESTONE-ACCEPTANCE.md); do not count prototypes as completed engineering gates.
- Obtain the forthcoming owner-supplied Figma files, inventory exact approved version/nodes/components and obtain owner review before treating exact visual implementation as frozen. Earlier assistant mockups are not final references. Do not silently introduce features rejected or not selected (gamification, required table-centric library, forced multi-panel defaults).

## Status and open details

24 primary UX decisions are approved, refined by VD01 without renumbering the baseline. 134 discovery decisions remain separately recorded. The counts describe planning decisions, not implementation progress. Exact application name/brand assets, color and typography tokens, pixel geometry, component states, responsive rules, graph clustering/ranking algorithms, search thresholds, detailed Discover layouts and other interaction edge cases remain for Figma/engineering validation. No framework, license, milestone completion or public release scope is newly decided by this document. Illustrative UI examples used in discussion were not actual user metrics, final copy or final visual assets.
