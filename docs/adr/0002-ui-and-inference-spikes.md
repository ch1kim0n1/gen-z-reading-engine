# 0002 — UI and local-inference spike evidence

Status: milestone 0.1 spike scope owner-accepted; final technical standards pending owner decision #67
Date: 2026-12-13  
Linked issue: #12  
Decision IDs: 82,84–88,105; VD01

## Problem

Milestone 0.1 requires evidence before committing to a Rust UI framework and local inference integration. The foundation also needs enough evidence to choose a reversible implementation path for the provisional shell and F05 router spike without pretending that the final product architecture is settled.

## Constraints

- No final UI framework or model selection without evidence and owner review.
- Accessibility is mandatory; visual performance alone cannot decide the framework.
- VD01 requires animated cosmic shell, book-specific visual profiles, meaningful illustration/artwork rendering, reduced motion and theme-context isolation.
- Local inference must work offline on supported hardware.
- Exact license remains unresolved; dependency/model license audit remains required.
- User model files and paths must not become public fixtures.

## Evidence captured on Apple M6, 34 GB RAM, macOS 27.2.1, aarch64

Evidence files are checked in under `docs/evidence/`:

- `f02-hardware.json`
- `f02-ui-egui.json`
- `f02-ui-iced.json`
- `f02-ui-egui-reduced.json`
- `f02-ui-iced-reduced.json`
- `f02-inference-llama-server.json`
- `f02-inference-llama-cli.json`

Synthetic scene: 72-star animated cosmic field, 32-node knowledge graph, vector cover illustration and semantic palette switching. Short spike only; compositor/window state affects results.

| Candidate | Mean frame ms | p95 frame ms | End RSS | Reduced-motion behavior | Accessibility evidence |
|---|---:|---:|---:|---|---|
| egui/eframe 0.37 | 8.57 | 9.19 | 132,759,552 B | static mode ran at intentionally low cadence | AccessKit integration present in dependency tree; no manual screen-reader audit |
| iced 0.14 | 7.87 | 8.83 | 119,848,960 B | static mode ran at intentionally low cadence | AccessKit support not established in this spike; no manual screen-reader audit |

Inference model: local `Qwen3-4B-Instruct-2507-Q4_0.gguf`, SHA-256 `e0ba675d86ab277c61701c6793659b2ae801d95e3be791464c321e6fbf613be2`. Output correctness check: response contained exact expected text `foundation ready`. Model license and redistribution rights are not verified by this spike.

| llama.cpp integration | Mean wall time | Notes |
|---|---:|---|
| `llama-server` persistent localhost OpenAI-compatible API | 72.10 ms | server startup excluded after readiness; usage/timing metadata returned |
| `llama-cli` fresh subprocess per request | 3,309.85 ms | process startup/model load included; stdout parsing brittle |

## Assessment

- Both UI candidates rendered the synthetic VD01 scene at interactive rates on this machine.
- iced had slightly better synthetic frame/memory numbers but weaker accessibility evidence in this spike. Because accessibility is a release blocker, raw frame performance is insufficient to select it.
- egui is already used by the provisional F01 shell and has clearer AccessKit integration evidence. It is the reversible provisional implementation path, not the approved final UI framework.
- Persistent `llama-server` is materially better for repeated interactive requests than spawning `llama-cli` per request. F05 should implement a managed localhost server adapter behind a provider trait. This is not a final inference-runtime or model decision.
- Dioxus was not benchmarked in this round. Architecture documents identify it as a candidate, so final framework comparison remains incomplete.
- iced dependency tree currently emits a future-incompatibility warning for `block v0.1.6`; release audit must reassess.

## Provisional consequence

F01/F05 may proceed with egui shell scaffolding and a trait-isolated llama.cpp server adapter strictly as spikes. No production-wide commitment, final design-token system, model default, public distribution claim or owner-approved technical standard is created here.

## Required follow-up

1. Benchmark Dioxus or document why it is excluded after evidence.
2. Run real accessibility audits with keyboard and VoiceOver for any selected candidate.
3. Benchmark representative large-library graphs and book-world assets, not only synthetic shapes.
4. Verify dependency/model licenses before distribution.
5. Obtain owner decision #67 before treating any framework/backend as selected.

## Owner approval evidence

Owner explicitly accepted the milestone 0.1 spike scope without a Dioxus benchmark on 2026-12-14 after PR #69 merge. This acceptance closes the F02 evidence scope only; it does not select egui, iced, Dioxus, a final UI framework, a final model/runtime, accessibility compliance, license compatibility or technical standards. Those remain pending under decision #67 and later milestone evidence.
