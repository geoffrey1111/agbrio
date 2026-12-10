# rc.226 owner controls and network-outage queue repair

## Actual restoration / no duplicate recovery

Installed rc.225 Host PID 32104/instance f02292d0-c547-498c-a6bf-aa05101f78c2.
The existing watchdog recorded its confirmed-zero-connection reconnect, graceful
service stop at 16:21:00 SGT and restart completion 16:21:14 on 2026-12-07.
At 16:42:55 readiness was 200/two connections, public OAuth metadata was 200;
a real authorized remote MCP capabilities call also succeeded with rc.225.
Maintenance did not restart any process during this task. This establishes
recovery, not the underlying cause of HTTP2 connection loss. No Windows service
settings, routes, proxy, protocol, credentials or authentication were changed.

Original c9cb5277-63fc-44f3-9324-dd86e79b00fa is already ACKNOWLEDGED; the
previous one-time continuation ae4931be-cc6b-4dd0-8a9c-d40c34d4b313 is SENT,
native turn 267dfaeb-3edf-4bf4-9872-c8c77fe00ce9. The actual late owner answer
call_e775cb9393cb49c480f2a7b835f05c77 is now responseSent:true in native history.
Do not acknowledge or send that continuation again. Withdrawn 57cb355f and
944f942d stay withdrawn. Existing UNKNOWN/SENDING receipts are untouched.

## Eight-item disposition

1. Remote 530 recovered automatically under rc.225; verify readiness/public/real
   MCP separately. An in-progress streamDisconnected/willRetry:true remains busy.
2. Pending async questions block FIFO only when isBlocking is explicitly true or
   unavailable. Explicit false is optional. Sync permission cards retain their
   native blocking flag; unknown projection fails closed. AutoContinue still has
   its separate policy against questions and is not expanded here.
3. RespondConversationQuestion uses exact native request/revision/answer keys and
   the existing native answer path. CloseConversationQuestion locally dismisses
   only an exact isBlocking:false card, with nativeSendPerformed:false; it never
   fabricates responseSent, answers an approval, clears UNKNOWN or rewrites the
   rollout. A bounded 128-entry profile metadata list survives restart, carries
   only IDs/generation/revision, no text/answer. Desktop/PWA hides marked cards.
4. SendConversation mode SEND with missing/null expectedTurnId captures fresh
   idle context. Explicit stale anchors still reject. Same RequestId/content
   returns original receipt, different content rejects. Immediate fallback uses
   queueRequested:false only while idle; true explicitly queues. Claude retains
   queue-only message sending. Fallback still requires zero MCP prepare/execute
   attempts and no actionId; uncertain writes never switch transport/retry.
5. NotifyManager publishes a bounded metadata-only OWNER_DELIVERY notice through
   the existing active local TASK subscription/plugin, without remote MCP or a
   Claude QUEUE. It requires a stable RequestId, exact source/generation/turn and
   existing manager binding. Existing receipt/claim/UNKNOWN handling is reused;
   READY is not delivery. DeliveryNoticeReceipt distinguishes actual native
   delivery. Notice includes a local ReadConversation command for remote outage.
   No new service, poller or manager auto-resume. Root installation copies use
   current-user local SendConversation with explicit QUEUE and a stable ID.
6. CLI console/input/pipeline encoding is UTF-8 without BOM. Offline Chinese
   bytes and actual installed ReadConversation bytes passed strict UTF-8 parsing.
   This script-only fix is already applied without Host restart.
7. A real acknowledged turn/start publishes RUNNING immediately when the same
   adapter registry confirms that exact active turn. A verified live read updates
   changed cached phase/turn through normal generation-guarded observation, so
   management does not retain an obsolete interrupted snapshot after recovery.
   No new scan or timestamp-based liveness guess.
8. Loaded shared idle failed terminal status now reconciles just like completed
   and interrupted, and accepted cold failed queues enter original writer
   readiness. Live idle/identity/Goal/blocking-decision/FIFO/UNKNOWN guards still
   run before claim. Reconnect tests replay no completion event and assert one
   exact original dispatch for failed and interrupted targets.

## Local CLI (new native commands require rc.226)

Use the installed D:/apps/AI Work Router/app-control/control.ps1. Read exact live
IDs with ReadConversation -SessionId <full-id> -Compact. Supply JSON via UTF-8
-ChangeJsonFile and preserve one RequestId for each write.

- RespondConversationQuestion: {threadId,requestId,revision,answers:{<exact question ID>:<actual owner answer>}}.
- CloseConversationQuestion: {threadId,generation,requestId,revision}. Nonblocking only; no native answer/send.
- SendConversation: {threadId,generation,mode:"SEND",text}; omitted expectedTurnId selects freshly idle native turn.
- SendConversationFallback: {threadId,text,queueRequested:false,priorMcp:{phase:"READ_ONLY_FAILED",prepareAttempts:0,executeAttempts:0,actionId:null}}.
- NotifyManager: {threadId,generation,turnId,managerId:"claude_code:<full-id>",blocked:false}.
- DeliveryNoticeReceipt: {noticeId}. Read the original receipt after any uncertainty.

DeliveryHelp includes these contracts offline. The package uses the maintained
direct Force wrapper, no idle wait/backup/task replay. Manager installs; that
Host update may interrupt Host-owned turns. Maintenance only builds/verifies.
New notification command has isolated store/offer-path validation; live delivery
through the installed new endpoint can be verified only after manager installs.

Knowledge receipt: Level 1 METHOD-VALIDATION-001; original identities/actual
consumer boundaries determine claims. Project-specific repair, no new capture.

## Owner follow-up 18:43 SGT

A repeat incident had local Host healthy, Cloudflared /ready 503 with zero
connections and public OAuth 530/1033. The owner requested immediate restoration.
An exact Cloudflared Restart-Service request hit its short shell wait limit;
the existing Host recovery also ran. Readback showed a new service PID 31620,
/ready 200 with two connections and public OAuth metadata 200 at 18:43:25 SGT.
This establishes restoration, not sole attribution between concurrent recovery
requests or the underlying network loss. No Host/provider restart or Windows
service configuration change. The pictured original action 11a9548b was READY,
result NULL and had no watch_replies entry, so it was never executed/sent; it
was not resent. Cross-grant remote receipt access properly refused this action.

The tutorial now uses one generic three-step flow, no platform branches or
additional collapses. Both desktop and 390px browser screenshots were inspected,
with zero horizontal overflow and working Escape closure. Impeccable detector [];
three tutorial tests and TypeScript passed after the final revision.
