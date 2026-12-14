# 0004 — Durable foundation job scheduler and diagnostics

Status: provisional implementation  
Date: 2026-12-13  
Linked issue: #16  
Decision IDs: 89,98,99,109

## Problem

The application needs background work that survives termination, does not duplicate user-visible committed results after recovery, lets interactive work outrank background work, supports cancellation, and emits diagnostics without leaking prompts, credentials or provider secrets.

## Decisions implemented provisionally

1. Jobs are stored in the encrypted SQLCipher database created by F03. Queue state is therefore encrypted at rest with the rest of the local application state.
2. Job states are `queued`, `running`, `succeeded`, `failed` and `cancelled`; control is `none` or `cancel_requested`.
3. Claiming uses one atomic SQLite `UPDATE ... RETURNING` statement ordered by descending priority then creation time. A running job cannot be claimed twice by another scheduler connection.
4. Cancellation is cooperative. Queued jobs cancel before execution. Running jobs observe cancellation at checkpoint/control boundaries and final output is not committed after cancellation.
5. Handlers write checkpoints through the scheduler context. If the process dies while a job is `running`, startup recovery requeues the same job ID; it does not create a second job ID. Handlers must be idempotent with respect to external side effects.
6. Retryable failures requeue until `max_attempts`; permanent failure or exhaustion marks the job failed with a redacted error. Foundation scheduling uses immediate requeue plus worker spacing, not yet a durable delayed-backoff timestamp.
7. Job events and errors pass through common secret redaction and are truncated in event messages. Diagnostic reports intentionally omit payloads because payloads can contain user content.
8. The foundation worker is in-process. It is not an operating-system daemon and does not run while the app is closed; recovery happens on next launch.

## Verification in this commit

Automated tests cover:

- high-priority jobs are claimed before background jobs;
- retry requeues and secret-shaped strings are redacted from events;
- interrupted running jobs recover to the same job ID and complete once;
- queued jobs cancel before handlers execute;
- running jobs observe cancellation at checkpoints and produce no result;
- retry exhaustion becomes failed;
- invalid job kinds are rejected.

Not yet evidence of production completion: desktop worker integration, real model-verification job execution, owner-visible pause/terminate/reopen demonstration, UI accessibility review, full-disk/resource exhaustion matrix or multi-process stress testing.

## Required follow-up

1. Register real application handlers and worker lifecycle in the desktop shell.
2. Demonstrate terminate/reopen recovery in milestone gate F-05.
3. Add durable delayed retry/backoff if real workloads need it; schema migration requires a new schema version.
4. Add structured resource accounting when ingestion/rendering workloads arrive.

## Owner approval evidence

Pending. This ADR records engineering behavior and limits only.
