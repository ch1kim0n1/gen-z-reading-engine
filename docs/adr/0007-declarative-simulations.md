# ADR 0007: Simulations are declarative data, never model-written code

Date: 2026-12-17
Status: Accepted (owner approved 2026-12-17)
Related: issue #36 (V03), issue #34 (V01), VD01 rule against executing model-generated CSS or code, V-03 in MILESTONE-ACCEPTANCE.md

## Problem

V03 asks for simulations the learner can drive and for "isolated optional execution with permissions". The lesson model already writes interactive figures (scene, plot, equation). The question is whether a lesson may also carry code the model wrote, run in some sandbox, so it can build any simulation it likes.

## Constraints

- The lesson model is a local 4B model or a user's provider. Its output is untrusted text.
- The UI is a Tauri webview with access to app commands. Code that runs there runs with the app's rights.
- Book text reaches the model, so a crafted book can steer what the model writes.
- No new dependency or external data transmission without owner approval.

## Alternatives

1. **Model-written JavaScript in a sandboxed iframe or Web Worker.** Any simulation is possible. The sandbox has to block the Tauri bridge, network, storage and timing side channels, and has to stop infinite loops. A gap in any of these is a hole a book can reach. It also needs a permission prompt that a learner cannot judge.
2. **A WebAssembly interpreter for a small language.** Safer than raw JavaScript but adds a dependency and still runs a program the model wrote, with loops and memory to bound.
3. **Declarative data only (chosen).** The model fills typed fields: controls with ranges, formulas, marks, curves, scenario steps. Rust validates them; our own components draw them. Formulas are parsed into a tree by `crates/teaching/src/formula.rs` (and the same grammar in `ui/src/formula.ts`) and evaluated over numbers. The grammar has numbers, names, `+ - * / ^`, parentheses and seven functions (`min max round abs sqrt floor ceil`). No strings, no property access, no calls to anything else, no loops.

## Choice

Option 3. A simulation is data. Nothing the model writes is executed as code, so there is nothing to sandbox and no permission to ask for. "Optional execution" in #36 is answered by not executing.

What the validation guarantees before a lesson is saved:

- Every name in a formula is a control or an earlier value of the same figure.
- Every formula stays a finite number across the controls' ranges (sampled at 5 points per control).
- Plot curves change along their horizontal axis; parameters no curve reads are dropped.
- Scenarios are finite trees: every step is reached, no loops, at most 4 decisions on a path, 2 to 4 choices per step, a consequence on every choice.
- Anything that fails is dropped, never repaired by guessing.

## Evidence

- `formula::tests::anything_but_arithmetic_is_refused` and `node ui/src/formula.ts` refuse the same list, including `constructor.constructor('alert(1)')()`, `eval(1)`, `import('fs')`, arrow functions, template strings and index access.
- `tests::a_simulation_follows_the_reference_calculation` changes two parameters of a scene and compares the outputs with hand-computed values; the TS self-check runs the same numbers.
- `tests::visuals_are_validated_and_cited` and `tests::scenarios_are_finite_trees_with_cited_consequences` cover the structural rules.
- `ui/src/formula.ts` looks names up as own keys only, so `constructor` or `__proto__` cannot reach the prototype.

## Consequences

- The model cannot build a simulation our components cannot draw. New kinds of simulation need a new block type and renderer, written and reviewed by us.
- Formulas cannot express loops or recurrences directly. A quantity that compounds has to be written in closed form (`1000 * 1.1 ^ days`), which the grammar supports.
- No permission prompt, sandbox or interpreter dependency to maintain.

## Security, rights, cost

No code execution from model output. No new dependency, no network, no cost.

## Migration and rollback

Nothing to migrate. Older lessons keep their blocks; new optional fields default to empty. Executing model code later would need a new ADR that supersedes this one.

## Owner approval

Approved by the owner in chat on 2026-12-17 ("Approve and merge"), together with merging PRs #134 and #135.
