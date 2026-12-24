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
results notify when any paragraph (separated by blank lines or native message
segments) of the exact final public answer starts with 【交付】, 【待审】,
【卡住】, 【找总管理】 (plus legacy 【阻塞】 and 【停…】). Upward manager-to-manager
IMPORTANT reporting triggers only when any paragraph starts with 【找总管理】.
Quoting or mentioning a marker mid-paragraph never qualifies, intermediate
commentary/thoughts and another turn's marker never qualify, and each turn
notifies at most once. The application
does not read the game's production-chain files; a `review` entry there alone is
not observable here. Use an explicit paragraph-start marker for delivery/blockage.
Merely mentioning “交付” mid-paragraph, quoting an old delivery, or a routine
success does not notify.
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

## Sender withdrawal before dispatch (rc203)

`starling_withdraw_queued_chat({actionId, expectedHash})` uses the original
SEND_CHAT action ID and its action payloadHash (from prepare/receipt), not the
watch reply's separate payloadHash. The original active INSTANCE grant must own
that action. This is existing grant ownership, not proof of a particular native
calling thread; clients sharing a grant share that authorization boundary.

Only an accepted QUEUE still QUEUED with no native turn may transition to
CANCELLED / SENDER_WITHDREW_NOT_SENT. Cancellation and physical dispatch use the
same IMMEDIATE transaction lock. The original row, hash and body remain as the
receipt; no replacement message or native stop is issued. The head stops blocking
later FIFO entries and remains cancelled across restart. Repeat withdrawal is
idempotent. SENDING/UNKNOWN/SENT are returned unchanged; SENT reports ALREADY_SENT.
Use starling_action_receipt on the original action for subsequent read-only checks.

Incident d82eee99 was already SENT at 2026-12-03 11:21:34 +08 to native turn
01a239eb-f43c-7e71-b3b6-fdcc7806cd25 before the sender's withdrawal correction.
It cannot truthfully be recorded NOT_SENT. No further business correction or
duplicate of that message is sent by this maintenance task.


## Owner opt-in delivery continuation (rc204)

Every existing and new member defaults to `autoContinue: false`. Enable a single
member only after its workflow has adopted the delivery convention. Read fresh
`ListManagementZones` and use its exact zone revision and member generation:

```powershell
pwsh tools/agbrio-control/control.ps1 -Command SetMemberNotifications `
  -ZoneId '<zone UUID>' -ExpectedRevision <current revision> `
  -MemberThreadId '<exact native thread ID>' -ExpectedGeneration <generation> `
  -AutoContinue ON -Executable 'D:/apps/AI Work Router/ai-work-router.exe'
```

Use `-AutoContinue OFF` to disable. `-SubscriptionReportingMode IMPORTANT` may be
supplied in the same CAS operation; omitting it preserves the existing reporting
mode. Disabling cancels unattempted automatic intents. No member is enabled by
installation, MCP discovery, membership creation, or this maintenance task.

Only a normally completed exact native round whose final public answer's first
nonempty line starts with `【交付】` qualifies. Its manager metadata notice remains
visible in IMPORTANT mode. After live idle/permission/Goal/receipt checks, the
existing native SEND writer receives exactly:

> 继续：跑 chain.mjs next 领下一件（自动续，PM 稍后审）

Pending review, blockage, stop markers, missing labels, failures, interruptions,
UNKNOWN, native questions, paused/limited Goals and pending receipts cannot
continue. An explicit incoming instruction or stop cancels an unadmitted intent;
physical admission and cancellation share the native writer transaction. Pi uses
literal SEND rather than AUTO, and therefore cannot turn into STEER while busy.
Antigravity requires the exact normal ACP end_turn and never starts a cold client
merely to inspect automatic continuation eligibility.

The original action UUID is unique per member generation and native source round.
Duplicate events/restart never reissue an attempted intent, including UNKNOWN.
`zones[].autoContinueActions` contains recent provenance and original native
receipt status. INSTANCE readers can call `starling_action_receipt` with its
`actionId` and `payloadHash`. The origin is `OWNER_MEMBER_POLICY`; no hidden
assistant grant or second native writer is created. An action claimed before a
crash but lacking native acknowledgement stays UNKNOWN and is never replayed.

The existing management observer screens cached state and final markers first,
checks at most four opted-in members per pass, skips sealed rounds, and uses no
new polling thread. Default OFF performs no additional provider probes.

## Optional review continuation (2026-12-05)

`SetMemberNotifications -AutoContinueReview ON|OFF` uses the same zone revision
and exact member generation CAS. It is separate and default OFF, and requires
`-AutoContinue ON`. Omitting the new field preserves prior policy/request hashes;
setting the same value preserves a pending intent. Changing it cancels unattempted
old intents without replaying UNKNOWN or sealing a newly enabled source round.

When both flags are on, a normal idle round whose first nonempty final public
line starts `【待审】` may receive exactly once:

> 继续：增量已交 Root 异步核，按已批阶段往下做

All existing native question, failure/interruption, stop, permission, Goal and
pending-receipt guards still apply. The selected instruction is persisted with
the original action. Review continuation does not force a delivery notification;
ordinary member reporting policy remains authoritative. Existing `【交付】`
behavior is unchanged. The Dec-05 production-monitor handoff explicitly opts in
G3 and AI V2 only; installation alone enables no member.
