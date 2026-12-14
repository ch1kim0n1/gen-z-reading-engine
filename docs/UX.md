# User experience, rendering and multimedia

> **Approved UI/UX baseline:** [UI-UX-DESIGN.md](UI-UX-DESIGN.md) records the 24 later owner-approved primary design decisions. Use it for presentation, default views, navigation, onboarding and exclusions; this document retains the underlying rendering and multimedia requirements. [VD01](VISUAL-DIRECTION.md) is the later approved visual direction: cosmic global surfaces and book-specific visual worlds. Exact visual implementation awaits the owner's new Figma references.

## Design
Gen Z visual language: youthful but not childish; subtle functional motion, editorial typography, large cover art, cosmic global surfaces with stars/night sky, book-specific colors, typography and images, accessible user appearance overrides, interactive cards and visually rich educational content. Avoid overwhelming dashboards. Progressive disclosure: primary navigation Home, Library, Learn, Universe, Discover, Notebook; secondary contextual views Learning Paths, Knowledge Profile, Practice, Audio, Marketplace and Settings (proposed grouping). Keyboard navigation, accessible focus, screen reader semantics, captions, transcripts, high contrast, adjustable type/density, reduced motion. Every visualization has text/accessible alternative.

## User flows
| Flow | Experience and durable result |
|---|---|
| First run | Select local hardware or authorized BYOK -> import first book -> first available interactive lesson; introduce optional questionnaire and advanced preferences progressively; obtain storage and permission choices when needed |
| Library | Drag/drop PDF/EPUB or import paper -> metadata/TOC -> collection/tag assignment or suggestions -> import progress/errors -> book overview and chapter list; explicit Read Original action |
| Resume | Home shows recent sessions/objectives -> restore exact chapter, selected component, reading/audio position and branch |
| Learn chapter | Open adaptive editorial lesson by default -> choose time/depth/format or adapt automatically -> dynamically composed source-linked lesson -> claims open highlighted original passage -> mark explored independently of mastery |
| Ask follow-up | Click any concept/selection -> ask deeper/simpler/alternate format -> generate linked component or branch -> persist previous versions and notes -> return to main lesson |
| Explore universe | Default clustered atlas -> semantic zoom by domain/subject/concept; optional unrestricted graph -> filter workspaces/types/sources -> preview concept/competing claims -> jump to original chapter or generate lesson |
| Add external media | Concept recommendation -> reason, duration, segment and provenance -> accept/reject -> embedded reference/authorized asset attached to chapter |
| Comic | Request or accept suggestion -> select style/characters -> review cost/storyboard -> generate panels -> edit/regenerate individual panels -> save permanent pages |
| Listen | Choose exact narration, conversational or multi-character mode -> select voice/speed -> synchronized highlighting -> save audio and position |
| Practice | Optional quiz/teach-back/scenario -> feedback and evidence -> update mastery, suggest prerequisite/revision -> preserve results |
| Learn by objective | Define goal -> inspect recommended path -> modify sequence -> follow progress and branching -> recommendations for missing topics |
| Correct | Select claim/edge -> inspect source -> edit or report -> show dependent material -> mark stale and approve regeneration |
| Export/delete | Select scope/assets -> preview rights, size and dependencies -> portable export or cascade/preserve with missing-source marking |
| Settings | Control providers, permissions, budget, models, encryption, sync, backups, storage, characters, accessibility, profile and offline mode |

## Chapter workspace
One book has its source/editions, chapters, book graph and progress. Each chapter has original passages, coverage map, interactive lessons, diagrams, quotations, examples, comics, audio/video, notes, assessments, related graph, follow-up branches, assets and revision history. Dedicated reader, visual, listening, focus and presentation views share the same underlying objects. Display badges/labels for original quote, author claim, AI interpretation, external evidence, fictional example and personal note; inline citation click jumps to highlighted source and surrounding context. User can rearrange, hide, edit, regenerate or restore individual components. Never regenerate on revisit unless requested or explicitly allowed.

## Rendering contract
Model emits typed, versioned JSON data validated before rendering; no arbitrary HTML/script execution. Suggested envelope: component_id, type, schema_version, objective_ids, title, payload, citations, accessibility_description, dependencies, provenance, locale, asset_ids. Validate types, size, allowed actions, graph references, citation IDs, numeric units, simulation bounds and accessibility. Renderer owns styling and interaction. Invalid component falls back to safe source-linked text with visible error/retry. Component catalog: concept card, summary, quote, table, timeline, graph, flowchart, diagram, interactive plot, equation/derivation, animation, slider simulation, branching scenario, quiz, flashcard, comic/storyboard, media embed, narration, presentation, notes and source viewer. Safe validated simulation primitives, optional explicit sandbox for advanced execution.

## Comic generation
Original/custom cast with persistent character refs and style presets (manga monochrome, educational comic, storyboard, colorful explainer). Choose appropriate topic, source objectives and key claims; plan narrative, dialogue and panels; review storyboard and estimate; generate with approved local/cloud provider; verify dialogue and coverage; save editable panel assets, script, citations and version history. Example: fictional founder learns product-market fit through decisions and outcomes; clearly label fiction. Suggested short default 4–12 panels, user can expand indefinitely. No mandatory generation, arbitrary fixed panel ceiling or franchise imitation requirement. Character consistency, cost and accuracy must be benchmarked.

## Audio and video
TTS exact read-aloud, explanatory podcast and multi-character discussion; adjustable speed/voice, transcript, chapter markers and component/source synchronization. Persistent cache and configurable regeneration, cleanup and export rights. YouTube semantic concept matching and specific segment timestamps, relevance/quality/duration/credibility ranking. Approved embeds and references with annotations; offline copies only via authorized sources and permitted downloads; no scraping/bypassing DRM or API terms. Handle unavailable references gracefully. Image generation optional and budgeted; official subscription integrations only if authorized for requested feature; no assumption Codex covers image generation.

## Illustrative lesson
A chapter about competitive advantage includes objectives, concise source-backed explanation, original case example, animated competition-vs-differentiation flow, competing author perspective, personalized fictional startup scenario, optional comic and video, quiz and clickable source anchors. Do not make the example a claim about a specific author's text without checking the book.
