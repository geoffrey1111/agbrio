# Execution-line notifications and Claude queues (2026-12-03)

Automatic execution-line metadata waits durably while a Codex manager is running.
It is delivered through SEND at idle, never STEER. The physical path rechecks
readiness. Human correction/ordinary reviewed guidance retains the existing
AUTO/STEER behavior. Already attempted metadata is never rewritten or resent.

Each management member's subscriptions expose `reportingMode`: ALL (existing
default), IMPORTANT or OFF. Read `ListManagementZones` / `ReadManagementZone` for
the exact zone revision and member generation, then use the current-user CLI:

```powershell
pwsh -NoProfile -File 'D:/apps/AI Work Router/app-control/control.ps1' `
  -Command SetMemberNotifications -ZoneId '<zone UUID>' -ExpectedRevision 12 `
  -MemberThreadId '<exact thread ID>' -ExpectedGeneration 1 `
  -SubscriptionReportingMode IMPORTANT
```

IMPORTANT keeps native questions, failures, interruptions and UNKNOWN. Successful
results notify only when the exact final public answer's first nonempty line
starts with 【交付】, 【待审】, 【卡住】, 【阻塞】, 【找总管理】 or 【停…】.
Intermediate commentary and another turn's marker never qualify. The application
does not read the game's production-chain files; a `review` entry there alone is
not observable here. Use the explicit final marker for delivery/blockage. Merely
mentioning “交付” later, quoting an old delivery, or a routine success does not notify.
OFF also retires only still-unattempted READY metadata; attempted/UNKNOWN history
is preserved. Policy follows the member through manager handover, uses CAS revision
and generation checks, and does not silently change current production settings.

Claude QUEUE is bound to exact native identity/root/generation, not a volatile
current turn. Preparing or executing it after a normal turn change stays valid.
A new bounded QUEUE may wait behind a prior same-generation UNKNOWN offer; it
cannot physically dispatch until that original receipt settles. Cross-generation
UNKNOWN remains an admission fence. The original UNKNOWN itself is never resent.
Native approval gates, grants and one-physical-offer/FIFO checks are unchanged.

Incident c57e6622-807c-4631-8660-82d4c4f9d920 was FAILED/NOT_SENT. An earlier
8178500d… offer occurred 00:18:52.904 +08, was still unconfirmed at 00:21:29.817,
and later received its original native row at 00:23:26.381. A 30-second uncertain
receipt fence therefore rejected the independent message. The second reported
prepare failure is explained by the strict old expected-turn check before any
action was created; there is no action receipt for that second attempt. Neither
old business message is replayed by this update; Root already relayed them.

Validation uses isolated databases/native protocol fixtures, including ordinary
success suppression versus question delivery, busy Codex no-STEER then one SEND,
and Claude busy/turn-change/late-native-receipt -> original queued message SENT.
No test prompt is submitted to a real user conversation. The actual completion
report requested by the owner is a separate real message, queued for the manager.

## Accepted Codex QUEUE across later turns (rc201)

The acceptance-time expected turn remains checked and retained in the original
payload. After acceptance it is a waiting anchor, not a permanent destination.
Normal later turns in the same exact conversation/root/generation do not fail an
unattempted QUEUE. It waits for the current turn to finish and sends FIFO at idle.
Busy/turn-change races before physical claim leave it QUEUED. Generation/root
changes, native decisions, UNKNOWN and already-admitted writes retain their gates.
Automatic management metadata yields to accepted queued/pending messages and never
STEERs. The two historical FAILED actions remain immutable; this update does not
silently resend their business content.

## Native completion without final text and restart recovery (rc202)

RESULT_PENDING describes a missing final answer, not necessarily an executing
turn. The queue worker now permits this state only with the exact native
completed terminal proof and no active native turn. Shared live idle reads can
reconcile a missed terminal event after restart; an accepted QUEUE may load its
exact cold thread after the native Goal guard, then rechecks live readiness.
Persisted completion alone does not authorize the physical write. FAILED,
INCOMPLETE and UNKNOWN without the required completion proof stay guarded.

The original QUEUED row, UUID, payload hash and FIFO claim survive store/adapter
restart. SENDING/UNKNOWN attempts are never replayed. Read-only `read_chat`
state.queueStatus exposes oldestReplyId, queuedCount, waitingSince, ageMs and
reason (native execution/decision, prior uncertainty, Goal, unconfirmed terminal,
or awaiting FIFO dispatch). A caller may explicitly choose QUEUE for a new intent
behind a queued message; SEND remains protected from overtaking it.

The independent update job can pin a RequiredQueueThreadId/RequiredQueueReplyId
and ExpectedQueuePayloadHash. After readiness it only observes that original
receipt and includes the actual status/native turn in the requested manager
report. It never creates a replacement action to deliver that original message.
