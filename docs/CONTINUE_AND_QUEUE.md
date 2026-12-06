# Continue, FIFO and local owner CLI (2026-12-05)

Owner decision: an interrupted native turn is terminal for an already accepted
QUEUE. No owner-review release is required; FIFO still waits for native idle,
pending questions and any SENDING/UNKNOWN writer. Nothing replays an attempted
message. With no queue, stopping a turn does not itself create another task.
The desktop/PWA has a Continue button which sends one literal `继续` to the
same conversation. Existing drafts and native identity remain separate.

Local owner CLI (after installing rc.216):

```powershell
pwsh -NoProfile -File 'D:/apps/AI Work Router/app-control/control.ps1' -Command ContinueConversation -SessionId '<full native thread ID>'
pwsh -NoProfile -File 'D:/apps/AI Work Router/app-control/control.ps1' -Command ReadConversation -SessionId '<full native thread ID>'
pwsh -NoProfile -File 'D:/apps/AI Work Router/app-control/control.ps1' -Command CancelQueuedReply -ChangeJson '{"threadId":"<full ID>","generation":1,"replyId":"<original queued ID>","expectedHash":"<original payloadHash>"}'
```

Use a stable RequestId when reconciling a previous CLI request. Continue returns
ALREADY_RUNNING without another prompt when the original is already active.
Cancel is exact-generation/hash and never cancels an attempted or UNKNOWN write.
No native conversation copies, permission answers or Goal resets are performed.

Claude QUEUE entries not physically claimed expire after 30 minutes. Existing
queue maintenance retires at most 128 per pass; SENDING/UNKNOWN/SENT are untouched.
Receipts identify CLAUDE_QUEUE_EXPIRED_30_MIN_NOT_SENT. The conversation explains
whether a previous uncertain writer or the native busy state is delaying it.

Chain autosync INTERRUPTED is a no-op. PM_REQUIRED/ROOT_REQUIRED never send to
Root or a manager. Unmatched assignments make no writes. New profiles default
to disabled; production was explicitly disabled and must remain disabled.
Eligible original chain note writes stay in the original CLI.
The user-authorized direct updater performs no backup, task snapshot, idle wait,
rollback or task replay. It pins the package/native bytes, closes only the exact
installed Host, installs, makes one Start request and reconciles its readiness.
An explicit manual Force can close the verified installed Host PID if its old
busy gate refuses shutdown; it never kills another app or a process tree.


For read/send/receipt operation during a Codex Apps connector outage, see
[MCP connector fallback](MCP_CONNECTOR_FALLBACK.md).
