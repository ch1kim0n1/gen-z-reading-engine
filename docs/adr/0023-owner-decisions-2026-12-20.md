# ADR 0023: Owner decisions on public scope, TOC-less import, rights constraints and VD01 visuals

Date: 2026-12-20
Status: Accepted by the owner on 2026-12-20 through the decision questions in this session.
Related: issues #65, #66, #68, #216, #29, #32, #169, #130, #172, #175, ADR 0015, ADR 0020, ADR 0021, ADR 0022

## Problem

Several owner decisions blocked release, scope, visual acceptance and decision records: the public release boundary (#65), TOC-less import and essential additions (#66), provider and rights constraints (#68), the current VD01 visuals, and closure of completed owner-facing work.

## Decisions

### Public scope (#65, O03)

All initial features stay in scope before public macOS 1.0. Windows, hosted services, mobile, publisher partnerships and marketplace or educator ecosystem work are tracked separately after 1.0. The current public beta scope is Apple silicon only. Intel Mac and Windows support are excluded from the current beta and tracked separately under #216.

Changed on 2026-12-25: the owner made Windows part of the beta from 1.0.0-beta.1.1.8 (https://github.com/ch1kim0n1/gen-z-reading-engine/pull/295#issuecomment-8063228366). See ADR 0028. Intel Mac stays excluded.

### TOC-less import and essential additions (#66, O04 and O07)

The TOC fallback in OPEN-DECISIONS.md is approved as written: keep the authoritative original TOC; let AI suggest boundaries only with user correction and approval. The proposed P0 essential additions in OPEN-DECISIONS.md are approved as the proposed scope for the listed product, knowledge, adaptive learning, multimedia, technical and discovery areas. Milestone assignment follows the existing roadmap and backlog order.

### Provider and rights constraints (#68, O06 and O09)

No commercial publisher or subscription content deals are approved for now. The app keeps authorized APIs and user-owned books only. O06 is answered for the alpha by ADR 0022: gate 0.8 needs the study run reported honestly with its ranges; the targets in EVALUATION.md remain proposals until a larger study. O09 is recorded with the no publisher deals constraint.

### VD01 visuals

The current Night Chart and book-theme visuals are accepted as the VD01 signoff for #29, #32, #4 and related visual checks. No new Figma reference is required for this signoff.

### Release path

The signed release path is approved: Apple Developer ID signing, notarization and the production update key path from ADR 0020. The certificates and keys are not available yet; the setup guide in docs/release/SIGNING.md lists the files and steps without putting private keys in the repository.

## Consequences

- #65, #66 and #68 can be closed as resolved owner decisions.
- #29, #32 and visual signoff notes can record VD01 acceptance. Gate #4 still needs explicit owner gate acceptance.
- The Apple silicon only beta scope and the later ecosystem boundary are recorded in release and scope notes.
- Release work can proceed up to the signing and key steps once the owner supplies them.
