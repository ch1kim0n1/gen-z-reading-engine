# Discovery decision register

Baseline: 2026-12-13. All numbered entries below are confirmed user selections, summarized faithfully. Proposed implementation details elsewhere do not override this register. The subsequent 24 approved primary UI/UX decisions are recorded separately in [UI-UX-DESIGN.md](UI-UX-DESIGN.md), which refines presentation and interaction defaults. Later owner-approved visual refinement [VD01 — Cosmos outside, book world inside](VISUAL-DIRECTION.md) clarifies UX24 and decisions 72, 73, 122 without renumbering the discovery register. Earlier visual mockups are exploratory; the owner will provide new Figma references.

## Round 1 — Product identity (1–10)
1. Home: continue-learning dashboard.
2. Exploration: sequential chapters, free concept exploration and learning paths, interchangeable.
3. Generation: index everything on import; generate lessons on demand.
4. Autonomy: adaptive, user-configurable permissions.
5. Original reader: synchronized AI explanations and annotations.
6. Completion: separate exploration and demonstrated mastery.
7. Experience: personal university.
8. Interaction: chat, concept interaction and interactive pages; pages primary.
9. Audience: anyone seeking efficient nonfiction learning.
10. Identity: fully customizable identity and teaching characters.

## Round 2 — Knowledge architecture (11–30)
11. Organization: manual with AI suggestions.
12. Multiple collections and tags per book.
13. Chapter detection: original table of contents.
14. Progressive import: immediate indexing then background knowledge extraction.
15. Graph: concepts, entities, people, events, arguments, examples, citations and relationships.
16. Contradictions: preserve competing claims, evidence, historical context and provenance.
17. Full graph editing; distinguish AI-generated from user-created edges.
18. Canonical concepts preserve each author's interpretation.
19. Notes are first-class graph-connected knowledge objects.
20. External material recommended for approval; configurable automation.
21. Group editions; retain differences and page-specific citations.
22. Incremental graph updates and change history.
23. OCR, tables, equations, figures and footnotes supported.
24. Claim-level corrections, verification and dependent-content updates.
25. Dedicated research mode: methods, hypotheses, results, limitations and citation networks.
26. Flag potentially outdated claims; offer source-grounded updates without altering originals.
27. Hybrid search across originals, concepts, notes, lessons, diagrams and media.
28. Complete portable workspace including sources, graph, assets, notes and learning history.
29. Source removal: cascade or preserve with unavailable-source marking.
30. Global graph with isolated workspaces and configurable cross-collection connections.

## Round 3 — Adaptive learning (31–52)
31. Optional onboarding questionnaire and continuous behavioral adaptation.
32. Profile: interests, preferences, objectives, mastery, misconceptions and learning behavior.
33. Combine explicit preferences, behavior and demonstrated outcomes.
34. Adaptive difficulty, manual override and prerequisite detection.
35. Adaptive duration based on complexity, preferences and available time.
36. Preserve original examples; label additional personalized scenarios.
37. Diagnose confusion; try alternate formats, examples or prerequisites.
38. Paths based on objectives, prerequisites, available sources and demonstrated mastery.
39. Adaptive quizzes, scenario decisions, teach-back and practical application.
40. Assessments optional; mastery requires evidence.
41. Passive retention tracking, on-demand revision and optional reminders.
42. Gaps based on objectives, source coverage, prerequisites and mastery.
43. Recommendations balance gaps, interests, difficulty, credibility and new perspectives.
44. Expose contradictions, competing evidence and intellectual blind spots.
45. Custom teaching personalities, strategies, voices and persistent teaching memory.
46. Shared profile with subject-specific preferences and objectives.
47. Restore old chapter material; optionally enrich using current knowledge and interests.
48. Measure comprehension, retention, practical application, efficiency and satisfaction.
49. Granular opt-in telemetry, local processing, editable learner memory.
50. Full profile inspection, editing, deletion and per-dimension controls.
51. Adapt presentation; preserve original meaning, evidence and uncertainty.
52. Choose formats based on suitability, preferences, effectiveness and cost.

## Round 4 — Visual and multimedia education (53–80)
53. Dynamic layouts composed from validated educational components.
54. Interactive chapter workspace combining formats with dedicated views.
55. Structured interactive diagrams, optional generated illustrations.
56. Interface animations and interactive controllable educational animations.
57. Simulations, adjustable variables, branching scenarios and explorable diagrams.
58. Recommend comics where useful; generate with approval.
59. Persistent customizable characters plus optional chapter-specific casts.
60. Save editable storyboards, character references, dialogue, source citations and panels.
61. Modular local/cloud image providers with explicit privacy and cost controls.
62. YouTube: semantic matching, relevance, quality and timestamp-level recommendations.
63. Permanent embedded references, timestamps, annotations and authorized offline media where available.
64. Exact narration, conversational explanations and multi-character discussions.
65. Synchronize narration, diagrams, source passages and chapter navigation.
66. Persistent audio library with configurable storage/regeneration.
67. Branching scenarios with decisions, consequences and feedback.
68. Generate, edit, expand or replace individual educational components.
69. Persistent branching follow-ups connected to concepts and sources.
70. Claim-level citations opening highlighted original passage, page and context.
71. Distinguish original claims, external evidence, AI interpretations and fictional scenarios.
72. Customize themes, typography, density, animation intensity, teaching style and accessibility.
73. Dedicated reading, listening, visual exploration and immersive focus modes.
74. Multilingual lessons, original-language citations and optional side-by-side translation.
75. Rendered equations, step-by-step derivations, interactive plots and executable simulations.
76. Export selected lessons, comics, diagrams, notes, audio and complete interactive packages.
77. Full component editing, reordering, hiding, regeneration and version restoration.
78. Accessibility: captions, transcripts, reduced motion, alternative formats and comprehensive controls.
79. Semantic graph exploration with relationship filters, previews and direct lesson generation.
80. Interactive narrated presentations, progressive explanations and adjustable depth.

## Round 5 — Engineering (81–110)
81. All first-party code Rust; mature native dependencies allowed.
82. Cross-platform Rust UI framework.
83. macOS first, Windows second.
84. Configurable local-first routing; approved cloud fallback based on capability, cost and privacy.
85. Automatic hardware detection, compatibility assessment and local inference benchmarks.
86. Modular local/cloud/embedding/TTS/image provider adapters.
87. Task-specific models for reasoning, extraction, embeddings, evaluation, audio and images.
88. Model manager: compatibility, licensing, quantization and storage.
89. Resume interrupted jobs, selective retries, approval before provider changes or added costs.
90. Transactional local DB, replaceable search indexes and content-addressed assets.
91. Embedded persistent graph, indexed traversal, versioning and provenance.
92. Encrypted library, native credential management and configurable security.
93. Per-provider/per-collection permissions, context minimization and request visibility.
94. No mandatory internet: core app and supported local inference work offline.
95. No required account; optional identity for sync and services.
96. Optional encrypted sync, conflict resolution and self-hosting.
97. Automatic versioned backups, integrity checks and configurable recovery destinations.
98. Resource-aware scheduling, priorities, pause/resume, battery awareness, interactive protection.
99. Estimates, limits, usage history, budget enforcement and caching.
100. Validated simulation primitives; optional isolated execution with explicit permission.
101. Permission-controlled plugin SDK, versioned interfaces, isolated execution.
102. Lazy loading, incremental indexes, pagination, disk-backed caches and scalable retrieval.
103. Signed updates, configurable channels, migrations and rollback.
104. Isolated parsers, restricted access, malicious input detection; source instructions untrusted.
105. Automated tests and retrieval, citation, quality, latency and resource benchmarks.
106. Modular Rust workspace, typed interfaces, async jobs and versioned schemas.
107. Official subscription/API authentication only, BYOK and local alternatives.
108. Modular monolith with independently testable engines.
109. Local structured logs and optional anonymized crash reports.
110. Storage dashboard, quotas, selective cleanup and important asset protection.

The owner changed the license on 2026-12-25. [ADR 0026](adr/0026-mitnc-license.md) replaces the open source and copyleft terms in 111, 113, 114 and 115 with MITNC-1.0. The original decisions follow for reference.

## Round 6 — Strategy (111–134)
111. Independent personal open-source project, separate from Affective.
112. Genuinely useful personal tool first; broader adoption second.
113. Copyleft for distributed derivatives.
114. Everything open source, including intelligence engines.
115. Paid convenience alongside free open-source application.
116. All previously approved features before public release.
117. Learning paths, mastery tracking and knowledge-gap detection prioritized immediately after core release.
118. Complete polished import-to-learning experience.
119. Small invited group of nonfiction learners.
120. Measure efficiency, comprehension, retention and voluntary repeated use.
121. Signed direct downloads, GitHub releases and platform stores where practical.
122. Compete via superior personalized visual education, privacy and data ownership.
123. Eventual optional hosted version for users without capable hardware.
124. Eventual mobile companion for reviewing/listening.
125. Full publisher partnerships and commercial ebook marketplace.
126. Export and privately share permitted educational material.
127. Plugin marketplace for components, providers and teaching strategies.
128. Optional support for educators and academic institutions.
129. No qualifications/certificates; personal mastery only.
130. Community feedback, reproducible evaluations and transparent roadmap prioritization.
131. Maintainer-led governance, transparent proposals, community input.
132. Formal fidelity, coverage, citation accuracy and educational effectiveness evaluations.
133. Progressive disclosure: simple default, advanced capabilities on demand.
134. Universal knowledge and education OS across books, research and other media.

## Additional explicit user preferences from pre-interview discussion
- PDF is primary; support official ebook distribution, arXiv and research papers.
- Gen Z-oriented visual design, Apple-like motion and polish, original customized comics/manga, chapter-specific persistent assets.
- Unlimited elaboration on request, including revisiting old chapters and adding context; bounded only by resources/permissions, never an arbitrary depth ceiling.
- TTS as a genuine alternative to reading.
- No mandatory daily-learning feature or gamified obligations.
- Video recommendations are accepted before integration; only authorized offline downloads (decision 63).
- User data and generated educational content should remain portable and protected.
