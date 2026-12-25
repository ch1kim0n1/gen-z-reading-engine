# ADR 0026. MIT + NO CLAUDE for first-party source

On 2026-12-25 the owner requested "MIT + NO ANTHROPIC" (#282). This amends DEC01 (#64), O02 and the license terms in decisions 111, 113, 114 and 115. It supersedes [ADR 0015](0015-agpl-license.md) for this revision and later revisions.

## Choice

Use [MITNC-1.0](https://github.com/the-shop/mitnc/blob/8dea197056e82416279401cd7223d6ff8ad0f198/versions/MITNC-1.0/LICENSE) with the project's copyright notice. Section 2 names Anthropic and defines who else is excluded. Independent users may choose their own tools under section 2(c). Plain MIT and AGPL lack that exclusion. MITNC-1.1 uses a broader test based on conduct.

Keep the notices and the exclusion when redistributing the work. The AGPL requirement to offer source no longer applies to first-party work licensed under MITNC alone. The source remains public. The exclusion conflicts with [criterion 5 of the Open Source Definition](https://opensource.org/osd). Describe the project as source available.

## Distribution

Earlier releases keep the licenses they shipped with. This change grants no rights to third-party code, books, generated lessons or model weights. No provider settings or runtime behavior change.

The macOS build at the time of this change linked sherpa-onnx 1.13.8 with GPL-3.0-or-later eSpeak NG. [GPLv3 sections 5 and 10](https://spdx.org/licenses/GPL-3.0-only.html) require GPL terms for the combined work and forbid additional restrictions. The old AGPL compatibility provision no longer applies. Hold distribution of that linked binary until the project can document compatible terms or ship without the conflicting code (#57). Cargo's license check does not cover the native archive.

[ADR 0027](0027-local-speech.md) documents the replacement voice engine and the native library checks.
