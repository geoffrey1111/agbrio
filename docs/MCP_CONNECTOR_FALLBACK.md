# MCP connector outage and local fallback (rc.218)

## Observed incident, 2026-12-06

G3, g-run, verification and Main native rollouts record `codex_apps/agbrio_cloud`
MCP errors `-32603: Internal error`. G3 also failed `agbrio_capabilities` and
`agbrio_read_app`, so this is not isolated to one read_chat payload. Verification
at 03:10:01Z recorded failure starting the entire `codex_apps` MCP server, timing
out its handshake after 14.176 seconds. This maintenance thread's current MCP
capabilities and diagnostics succeed against the running rc.217 Host.

Confirmed boundary: a connector/session transport failure occurs outside normal
Agbrio tool error results (which return `content` plus `isError`). These facts do
not establish the connector's underlying internal cause, or prove recovery of
those four sessions. No active native session, OAuth or provider was restarted.
Updating Agbrio alone is not claimed to fix the Codex Apps handshake.
A fresh maintenance-session MCP read of each of the four exact conversations
succeeded; this does not establish recovery of their original connector sessions.

The Host now retains at most 16 tool response summaries in memory in
`agbrio_read_app.mcpDiscovery.recentToolResponses`: fixed tool category, time,
RPC code and isError only. No arguments, messages, IDs, credentials or disk log.
A response-built summary is not client acknowledgement. It helps distinguish
requests reaching the Host from connector failure before dispatch.

## Working path without Codex Apps (after rc.218 installation)

The current-user local named-pipe CLI bypasses the connector and uses exactly
the existing desktop/PWA send implementation and its receipt/UNKNOWN fences.
It is owner-local authority, not attestation of a native sender's identity.
Use this only for already authorized messages; never forge a source identity.
Before installation the existing desktop/PWA remains the manual fallback.

1. If only a read/discovery failed and no send was prepared/executed, inspect the
   exact recipient through the CLI:

```powershell
pwsh -NoProfile -File 'D:/apps/AI Work Router/app-control/control.ps1' -Command ReadConversation -SessionId '<full-native-id>' -Compact
```

2. Write a UTF-8 request JSON in the task directory. Use the fresh generation and
   native turn. Choose QUEUE for busy managers; Claude requires QUEUE, like
   Ctrl+Enter. Do not turn a read failure into a STEER.

```json
{"threadId":"<full-native-id>","generation":1,"expectedTurnId":"<fresh-native-turn>","mode":"QUEUE","queueRequested":true,"text":"<authorized message>","options":{}}
```

3. Allocate one original GUID before the send and retain it as the reply ID:

```powershell
pwsh -NoProfile -File 'D:/apps/AI Work Router/app-control/control.ps1' -Command SendConversation -ChangeJsonFile '<absolute-request.json>' -RequestId '<original-guid>'
```

4. Read the receipt with a file containing
   `{"threadId":"<full-native-id>","replyId":"<original-guid>"}`:

```powershell
pwsh -NoProfile -File 'D:/apps/AI Work Router/app-control/control.ps1' -Command ReadMessageReceipt -ChangeJsonFile '<absolute-receipt-query.json>'
```

QUEUED means accepted, SENT means the native send was confirmed, neither means
finished. FAILED is surfaced with the original error. UNKNOWN/SENDING or a pipe
response timeout means uncertain: read the original receipt, do not resend via
another channel. A missing receipt alone is not proof of non-delivery. If an MCP
execute/action already existed, reconcile that original action/receipt instead;
never create a replacement CLI request automatically.

## Claude escalation inbox

ProductionMonitorConfigure now points at owner-appointed manager
`claude_code:03c037ba-c095-4510-b874-6f5c166faf1c` (production revision 2).
Claude escalations are recorded as RECORDED_STATUS_ONLY / NOT_QUEUED in
ProductionMonitorStatus. No Claude send, queue or provider readiness check.
Patrol alerts are included as `patrolEscalations`, with current
`escalationThreadId` and STATUS_ONLY. Historical `receiverId` continues to show
where the original failed notice was addressed; it is not rewritten as delivery
to the new manager. Claude undelivered alerts do not emit desktop notifications.
Ordinary business subscriptions and Codex Root reminders retain their behavior.

At the current cleanup read, old manager 7a19f0c7 had zero QUEUED and one UNKNOWN
(d13b2150...). There was nothing queued to cancel. The UNKNOWN is retained, with
no replay or acknowledgement invented. Runtime config changed immediately;
status-only code takes effect after installing rc.218.

## Validation and boundary

29 isolated tests passed: conversation CLI/UNKNOWN 3, production monitor 6,
metadata privacy/retention 5, interrupted FIFO plus explicit CLI queue 1, local
owner control/pipe and replay 14. Three explicit real-service/production-pipe
fixtures were not run. Updater delayed-readiness/single-Start checks passed.
No production test messages, native restarts or OAuth changes were used.
Knowledge: Level 1, METHOD-VALIDATION-002 (experimental) used only to keep
connector failure and Host/tool behavior distinct. No capture: this is a
project-specific implementation of the existing method, no new transferable rule.
