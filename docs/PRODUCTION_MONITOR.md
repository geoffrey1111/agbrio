# Host-local production monitoring

Owner dispatch: 2026-12-05. This feature is disabled until configured with the
current-user owner CLI. It uses the existing Host maintenance clock, at most one
short-lived worker per 60 seconds; it adds no resident service or Claude polling.

## Links

Check loopback board `/board/api/health`, chain `/api/health`, and chain `/`.
Validate service, canonical roots and the chain's original board binding.
When the board is healthy and the chain unavailable, invoke the original
`启动看板.ps1 -NoBrowser -ChainOnly` with the configured roots/ports. An older
launcher without ChainOnly fails closed. The narrowed entry refuses to start a
missing board. It never stops or restarts a process. Read back chain HTTP 200 and
its board binding after the attempt. If board health is unavailable, notify only.

Persist discovery and result in the Agbrio database and sibling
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
