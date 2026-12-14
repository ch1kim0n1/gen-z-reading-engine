# 0003 — Foundation inference routing, model inspection and permission enforcement

Status: provisional implementation; provider/model policy pending owner decision #68  
Date: 2026-12-13  
Linked issue: #15  
Decision IDs: 84–89,93–95,99,107; VD01 provider-generation constraint

## Problem

The foundation must run local inference, support explicit BYOK cloud configuration, and prove that cloud permission and budget checks happen before any network request. It must not make provider/model selection, scan private directories implicitly, or store API keys in plaintext application state.

## Decisions implemented provisionally

1. Stable provider identifiers are lowercase slugs, initially `local-llamacpp` and `openai-compatible`. Random UUIDs remain possible but user-configured providers need stable IDs for policy and secret lookup.
2. Local inference uses llama.cpp's `llama-server` OpenAI-compatible localhost API behind `LocalBackendPool`. The pool reuses a running server for repeated requests in one process and kills child processes on drop. This follows F02 evidence; it is not a final runtime commitment.
3. Model discovery is explicit and privacy-preserving: scanning occurs only for a user-selected directory and skips symlinks. GGUF metadata/checksum/memory-headroom inspection is distinct from actual inference verification.
4. Cloud routing is deny-by-default. A cloud request is rejected before secret use or network activity unless a stored provider policy explicitly allows cloud and has sufficient remaining budget.
5. Cloud URLs must be HTTPS, except loopback HTTP for tests. Credentials in URLs are rejected. BYOK secrets are accessed only through the platform `SecretStore` after permission and budget checks.
6. Cloud cost control uses owner/user-configured positive input/output prices in micro-USD per million tokens. A worst-case request estimate uses a byte-based prompt-token upper bound plus chat-envelope overhead and requested max completion tokens before network. Actual/reported usage is recorded after response; missing usage falls back to that conservative estimate. Provider-specific exact tokenizers remain future work.
7. Prompts and API keys are not written to audit events. Request hashes are SHA-256 digests of canonical request data for correlation, not plaintext prompt logs.
8. VD01 generated visual styling is not implemented here. Any future palette/imagery generation must use the approved data-only schema, explicit provider scope and budget; arbitrary generated styling code remains disallowed.

## Verification in this commit

Automated tests cover:

- denied cloud permission produces zero loopback mock-server hits;
- over-budget cloud produces zero loopback mock-server hits;
- missing BYOK secret produces zero loopback mock-server hits;
- successful loopback OpenAI-compatible response records usage and cost without leaking the test secret into audit messages;
- HTTPS/loopback URL validation;
- explicit model scan skips symlinks and accepts regular GGUF files;
- non-GGUF local model paths are rejected.

Not yet evidence of production completion: real app wiring, real local model verification through the desktop UI, real owner-supplied BYOK cloud response, accessibility review, license/model audit or final provider selection.

## Required follow-up

1. Wire the router into the desktop settings/job UI.
2. Verify a real local GGUF model in the app and record exact output/evidence.
3. Test BYOK only with owner-supplied credentials and explicit approval; otherwise mark cloud response unverified.
4. Reassess provider pricing, model licensing, privacy terms and final runtime choices under issue #68.

## Owner approval evidence

Pending. This ADR records a reversible foundation implementation, not owner acceptance.
