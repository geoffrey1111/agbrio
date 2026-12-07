# Restart FIFO recovery — rc.225

## Live reconciliation, 2026-12-07

Requested Root: 01a24c50-3daf-7e73-a0e5-c1e11c89aa39.
Original reply 57cb355f-dc69-4a9e-905d-0a4e89f9f3a6 was already CANCELLED
when maintenance inspected its original receipt (payload hash
ec5a35284b1a2a8b40a5ee2c5d8e14f8550cef47c26fe1b1b25d4a21dafdd440).
The original expected turn was 01a24f2c-9486-7073-8e11-918add1426ce.
A bounded native rollout read found its turn_aborted event at 06:38:47.019Z;
Root's successor task_started was 07:01:59.320Z. The cancelled reply had no
acknowledged delivery turn. Current read also retains an unanswered async question
from the aborted turn; this maintenance does not invent an answer or remove
that human-decision guard. Without the old per-call error, it is not possible
to prove which of missing terminal confirmation/pending question rejected the
manager's historical resume attempt. No native turn was associated with that receipt. Root was running turn
01a24f4f-2ec4-75b3-ba08-c3a227fb34bc. Maintenance did not cancel, restore or
resend this message, send a substitute, restart a process, or clear UNKNOWN.
The request to deliver it is therefore superseded by the observed withdrawal;
do not turn an old queued-delivery request into authority to resend a cancellation.

## Reproduced defects and repair

1. A restart loses in-memory terminal events. Shared idle/completed already
   reconciled from the same loaded backend; shared idle/interrupted did not.
   A cold notLoaded/interrupted reply could never reach the existing accepted
   FIFO writer readiness path. The older interruption fixture replayed a
   turn/completed event and missed the real reconnect boundary.
2. Owner CLI masked QUEUE_RESUME_* errors as APP_CONTROL_UNREACHABLE. A running
   STATUS therefore did not prove the resume operation had a transport outage.
   Current historical state cannot prove the exact masked error in the old call.

Reconcile completed OR interrupted only on the exact subscribed shared backend,
matching native thread/cwd, freshly loaded idle state and latest turn, with no
newer owned/observed turn or conflicting terminal evidence. Persisted cold,
active, unknown and nonshared status alone remain unconfirmed. An accepted QUEUE
may load its original cold interrupted target and then must pass these live
checks, Goal/decision guards and ordinary FIFO claim. UNKNOWN/SENDING never
replay, cancelled messages never dispatch, payload and original receipt remain.

ResumeInterruptedQueue validates the exact original queued head/hash/generation
before loading a cold target and rechecking idle/terminal evidence. Preserve its
real QUEUE_RESUME_* error in CLI output. No automatic write retry.

Reuse the existing three-second FIFO worker. No new thread/timer/history scan,
notification, service or setting. New tests use isolated native peers/durable
stores and no completion-event replay; they assert a single exact original send
for loaded/cold reconnect, plus owner release without native send followed by
one FIFO send. Preserve busy/UNKNOWN/FIFO and completed-without-final coverage.

Package only, manager installs. Candidate includes rc.224 tunnel repair and
rc.223 performance fixes. Installation itself restarts Host and may interrupt
Host-owned turns; maintenance does not install under this no-restart request.

Knowledge receipt: Level 1 METHOD-VALIDATION-001, reconcile original identities
before acting; project-specific bug fix, no new cross-project capture.
