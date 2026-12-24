# Host-local production monitoring

Owner dispatch: 2026-12-05. This feature is disabled until configured with the
current-user owner CLI. It uses the existing Host maintenance clock, at most one
short-lived worker per 60 seconds; it adds no resident service or Claude polling.

## Failure breaker recovery and configuration receipts

Three distinct failed native turns open the existing target failure breaker.
It now suppresses automatic offers for thirty minutes after the last recorded
failure, then permits the normal guarded dispatch path again. This does not
change receipt identity, FIFO or UNKNOWN protection: an uncertain original send
is never replayed. A new genuine failure starts the cooldown again; failure
history remains visible after expiry. An observed RUNNING turn different from
the last failed turn clears an already tripped breaker sooner. An idle/unknown
snapshot or the same failed turn cannot establish recovery. Fresh observations
also repair stale breakers left beside an already-recorded healthy RUNNING
snapshot by an older Host, without generating a duplicate activity event.

Node reminders also recover a specific legacy preflight state: an original
`NODE_REMINDER/UNDELIVERED/TARGET_FAILURE_BREAKER_TRIPPED` with the same exact PM
and no `watch_replies` row may recheck admission under its original ID and text.
The persisted transition to `CLAIMED_NO_REPLAY` is atomic and limited to once per
minute. All queue guards are rechecked. Any message receipt, including FAILED,
CANCELLED or UNKNOWN, prevents this recovery. A crash after the claim remains
uncertain and cannot be retried. This repairs a never-admitted reminder; it
does not resend an attempted one or silently change its recipient.

The configuration helper surfaces structured native errors and retains raw
output plus the attempted step's response in its private intent journal.
`escalationThreadId` requires an appointed Claude manager. Supplying a Codex PM
there is `PRODUCTION_MONITOR_CONFIG_INVALID`, not a successful reroute.

For a failed configuration, first inspect the original output or read it with
`ReadOwnerOperationReceipt -RequestId <original UUID>`. This read does not submit
the original configuration. Receipts are available only during the same Host
epoch; `NOT_FOUND` after restart does not prove non-execution. Never silently
clear an old attempted intent when its response is missing.

`reconcile-chain-patrol-intent.ps1 -IntentFile <intent.json> -ReceiptFile <original-receipt.json>`
previews archival only after an exact explicit validation/CAS rejection; add
`-Apply` to exact-Move that intent into D-drive trash. It refuses unknown,
missing, applied, wrong-ID and separately attempted patrol steps. This action
does not configure anything. Then review a new configuration with the correct
appointed manager, preview `configure-chain-patrol.ps1`, and have the owner run
`-Apply` once. Neither development nor installing the patch enables/configures
the monitor for the owner.

## Links

Check loopback board `/board/api/health`, chain `/api/health`, and chain `/`.
Validate service, canonical roots and the chain's original board binding.
When the board is healthy and the chain unavailable, invoke the original
`启动看板.ps1 -NoBrowser -ChainOnly` with the configured roots/ports. An older
launcher without ChainOnly fails closed. The narrowed entry refuses to start a
missing board. It never stops or restarts a process. Read back chain HTTP 200 and
its board binding after the attempt. If board health is unavailable, notify only.

Persist discovery and result in the Starling database and sibling
`production-monitor.jsonl`. Claim one recovery/notification per outage phase;
after successful recovery a new outage can be detected independently. No blind
repeat after an uncertain attempt. Notifications to Root use ordinary QUEUE.

## Stalled lines

The explicit roster contains 1–16 exact existing enabled Codex native IDs. Root
and escalation targets must be exact existing owner-appointed management seats.
Names/prefixes never resolve routing. Start with the four IDs in the retained
private configuration, not hardcoded names in the service.

Cached message activity screens candidates before fresh native observation.
Only a normally completed, idle, error-free exact native round with first
nonempty public line `【待审】`, `【卡住】`, or no bracketed tag qualifies after
30 minutes. Pending QUEUED/SENDING/UNKNOWN replies, active turns and native
uncertainty do not qualify. If activity time is missing, establish a first-seen
idle clock; never invent elapsed idle time.

Root gets one QUEUE notice with exact member, idle minutes, quoted first line
and source turn. Escalation to the configured manager occurs once only if that
same member round remains idle for 30 minutes after Root's SENT native receipt
with a turn ID and no error. QUEUED and owner-acknowledged UNKNOWN do not start
this clock. Source progress changes the round identity. Durable claims survive
Host restart; uncertain notices are retained without replacement sends.

## Progress checkpoints

The same enabled monitor reads `chain.mjs nodes due --json` every 60 seconds.
Each due `(id, seq, at)` gets one durable `【节点到点】` QUEUE addressed only to
its exact, currently appointed PM. Busy PMs retain normal FIFO behavior. A changed
`at` creates a new identity; hit/miss removes the checkpoint from subsequent reads.
Neither the executor nor its native turn receives this reminder.

Claims survive restarts. Missing/archived/paused PMs are recorded as UNDELIVERED;
uncertain attempts remain UNKNOWN and are never offered again. Both enter the
existing once-only escalation path. For the configured Claude escalation manager
this path remains STATUS_ONLY: inspect `ProductionMonitorStatus` for the visible
record; it does not send a Claude message. This policy is separate from the new
PM checkpoint QUEUE delivery, which supports Claude PMs through their native adapter.

The claimable-id query also reads `ops.json` without modifying it. A focused task
with any unfinished checkpoint (including a future checkpoint) suppresses its
executor's CHAIN_IDLE_CLAIMABLE reminder. After all checkpoints are hit/missed,
ordinary claimable reminders apply again. Other stalled-round checks are unchanged.

## Owner CLI

`control.ps1 -Command ProductionMonitorStatus` returns configuration revision,
recent events and original native delivery state. Configure with
`-Command ProductionMonitorConfigure -ChangeJson '<JSON>'`, retaining the usual
request ID and exact Host instance controls. JSON shape:

```json
{"expectedRevision":0,"config":{"enabled":true,"rootThreadId":"<Codex UUID>","escalationThreadId":"claude_code:<UUID>","members":["<Codex UUID>"],"launcher":"D:/.../启动看板.ps1","chainRoot":"D:/.../生产链路","boardPort":47816,"chainPort":47817,"membersFile":null}}
```

`membersFile` is an optional isolated-fixture path. Production keeps it null.
To disable, use a fresh revision with the same configuration and `enabled:false`.
Inspect the original receipt after an uncertain write; never recreate it.

## Review continuation and deployment

The roster selects stall observations. `SetMemberNotifications
-AutoContinue ON -AutoContinueReview ON` separately opts a member into the
`【待审】` continuation described in EXECUTION_NOTIFICATIONS.md. Both flags are
required, default off. Configure only the two explicitly authorized members in
the initial deployment; preserve everyone else's policy and reporting mode.

`configure-production-monitor.ps1` uses fresh per-member CAS, pins the exact
Host instance and journals original write identities. Reinvocation reconciles
an existing journal read-only; it cannot replay an incomplete configuration.
`New-ProductionMonitorHandoff.ps1` combines this with the verified, version-pinned
independent owner-run installer. Its `-ValidateOnly` path performs zero writes.
An installed native hash with uncertain readiness is reconciled rather than
silently reinstalled or restarted.

Keep actual installed/configured status in the private deployment receipt.
Unit tests, isolated launch checks and a signed package are preparation evidence,
not proof of production activation or real recipient delivery. Never inject test
messages into real user conversations. This task does not authorize interrupting
an executing conversation to deploy the package.
