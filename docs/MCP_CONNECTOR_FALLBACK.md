# rc.219 follow-up: read failure must lead to a visible delivery decision

Main at 2026-12-06T05:34:32.517Z failed starling_read_chat with a transport send
error: HTTP request failed while sending to
https://chatgpt.com/backend-api/ps/mcp. No HTTP status, TLS/DNS/socket subcause or
Starling RPC result is present in that original error. Earlier -32603 was an RPC
internal error; both concern the connector chain, but their exact underlying
cause cannot be equated from these records. The reported three messages had no
prepare/execute attempt; they are not replayed by maintenance.

rc.218 exposed primitives, but did not put a failure protocol in the read_chat
tool description, server instructions or installed CLI README. Its CLI also
masked REPLY_/FALLBACK_ errors as APP_CONTROL_UNREACHABLE. rc.219 fixes these gaps.

The supported response is prompt-guided: read_chat description, MCP initialize
instructions, copied assistant setup/takeover prompts, installed README, local
Capabilities and offline DeliveryHelp all give the same next step. A network
failure before reaching Starling cannot be intercepted by Host; cached old tool
instructions require refresh or the explicit help command. No guarantee that an
external AI will automatically call a local shell it does not possess is made.

SendConversationFallback takes the authorized text, full target ID, explicit
queue consent and exact zero-write priorMcp facts. It reads fresh context and
queues once with one saved RequestId. It refuses any prior prepare/execute/action,
never clears UNKNOWN, never steers, and returns an actionable blocked result if
local reads/sends fail. Repeating the same ID reads its original receipt, and
changed text is rejected. No hidden background job, network watcher or polling.

```powershell
pwsh -NoProfile -File "D:/apps/AI Work Router/app-control/control.ps1" -Command DeliveryHelp
pwsh -NoProfile -File "D:/apps/AI Work Router/app-control/control.ps1" -Command SendConversationFallback -ChangeJsonFile "<authorized-report.json>" -RequestId "<saved-original-guid>"
```

```json
{"threadId":"<full native ID>","text":"<authorized message>","queueRequested":true,"priorMcp":{"phase":"READ_ONLY_FAILED","prepareAttempts":0,"executeAttempts":0,"actionId":null}}
```

No authorized local shell / fallback failure: report BLOCKED_MCP_DELIVERY with
recipient, error, original request/action IDs and actual delivery state. Do not
stop silently at NOT_SENT and do not infer non-delivery from a transport error.

Validation: 10 isolated native regressions, 20 assistant-instruction tests and
the offline CLI payload/error-code workflow passed. Real business messages were
not used as fixtures. Knowledge: Level 1 reuses METHOD-VALIDATION-002 only to
separate connector failure from Host behavior; no new cross-project capture.

---

# MCP connector outage and local fallback (rc.218)

## Observed incident, 2026-12-06

G3, g-run, verification and Main native rollouts record `codex_apps/agbrio_cloud`
MCP errors `-32603: Internal error`. G3 also failed `starling_capabilities` and
`starling_read_app`, so this is not isolated to one read_chat payload. Verification
at 03:10:01Z recorded failure starting the entire `codex_apps` MCP server, timing
out its handshake after 14.176 seconds. This maintenance thread's current MCP
capabilities and diagnostics succeed against the running rc.217 Host.

Confirmed boundary: a connector/session transport failure occurs outside normal
Starling tool error results (which return `content` plus `isError`). These facts do
not establish the connector's underlying internal cause, or prove recovery of
those four sessions. No active native session, OAuth or provider was restarted.
Updating Starling alone is not claimed to fix the Codex Apps handshake.
A fresh maintenance-session MCP read of each of the four exact conversations
succeeded; this does not establish recovery of their original connector sessions.

The Host now retains at most 16 tool response summaries in memory in
`starling_read_app.mcpDiscovery.recentToolResponses`: fixed tool category, time,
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
