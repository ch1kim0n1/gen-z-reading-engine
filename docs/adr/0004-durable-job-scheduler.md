# 0004 — Durable foundation job scheduler and diagnostics

Status: provisional implementation  
Date: 2026-12-13  
Linked issue: #16  
Decision IDs: 89,98,99,109

## Problem

The application needs background work that survives termination, does not duplicate user-visible committed results after recovery, lets interactive work outrank background work, supports cancellation/pause, and emits diagnostics without leaking prompts, credentials or provider secrets.

## Decisions implemented provisionally

1. Jobs are stored in the encrypted SQLCipher database created by F03. Queue state is therefore encrypted at rest with the rest of the local application state.
2. Job states are `queued`, `running`, `paused`, `succeeded`, `failed` and `cancelled`; control is `none`, `cancel_requested` or `pause_requested`.
3. Claiming uses one atomic SQLite `UPDATE ... RETURNING` statement ordered by descending priority then creation time. A running job cannot be claimed twice by another scheduler connection. Paused jobs are not claimable.
4. Cancellation is cooperative. Queued or paused jobs cancel before further execution. Running jobs observe cancellation at checkpoint/control boundaries and final output is not committed after cancellation. Cancellation wins over pause if both are requested.
5. Pause is durable and cooperative. Queued jobs move directly to `paused`. Running jobs record `pause_requested`, pause at a checkpoint/control boundary, and commit no result while paused. `resume` requeues the same job ID. This is safe re-execution of idempotent work, not a guarantee that multi-GB hashing or a blocked provider call can freeze/resume at the exact byte or network operation.
6. Handlers write checkpoints through the scheduler context. If the process dies while a requeueable job is `running`, startup recovery requeues the same job ID; if pause had already been requested, startup recovery preserves that intent by moving the same job ID to `paused`. Non-idempotent provider-side-effect work can instead be failed honestly rather than retried. Handlers must be idempotent with respect to external side effects.
7. Retryable failures requeue until `max_attempts`; permanent failure or exhaustion marks the job failed with a redacted error. Foundation scheduling uses immediate requeue plus worker spacing, not yet a durable delayed-backoff timestamp.
8. Job events and errors pass through common secret redaction and are truncated in event messages. Diagnostic reports intentionally omit payloads because payloads can contain user content.
9. The foundation worker is in-process. It is not an operating-system daemon and does not run while the app is closed; recovery happens on next launch.

## Verification in this commit

Automated tests cover:

- high-priority jobs are claimed before background jobs;
- retry requeues and secret-shaped strings are redacted from events;
- interrupted running jobs recover to the same job ID and complete once;
- queued jobs pause and resume under the same job ID;
- running jobs observe pause at checkpoints, produce no result while paused, and resume under the same job ID;
- interrupted pause-requested jobs recover as paused and then resume under the same job ID;
- paused jobs cancel without executing;
- queued jobs cancel before handlers execute;
- running jobs observe cancellation at checkpoints and produce no result;
- retry exhaustion becomes failed;
- invalid job kinds are rejected.

Not yet evidence of production completion: UI accessibility review, full-disk/resource exhaustion matrix or multi-process stress testing.

## Required follow-up

1. Add durable delayed retry/backoff if real workloads need it; schema migration requires a new schema version.
2. Add structured resource accounting when ingestion/rendering workloads arrive.

## Owner approval evidence

Pending. This ADR records engineering behavior and limits only.
