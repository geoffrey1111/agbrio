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
`-BackupDatabase` is the one opt-in exception: after the Host stops it keeps a
verified copy of `router.db` in `updates/database-backups/`.
An explicit manual Force can close the verified installed Host PID if its old
busy gate refuses shutdown; it never kills another app or a process tree.


For read/send/receipt operation during a Codex Apps connector outage, see
[MCP connector fallback](MCP_CONNECTOR_FALLBACK.md).


2026-12-06 owner CLI hotfix: AGY ContinueConversation uses a fresh exact local
read and the existing SEND/QUEUE action with expectedTurnId=null. ACP does not
accept the synthetic managed: snapshot as a native turn anchor. Busy guards,
generation checks, FIFO and UNKNOWN fences remain unchanged. Offline CLI tests
cover null anchors, existing FIFO, busy no-send and stale generation. The installed
CLI was updated without restarting Host; the immutable rc.220 installer predates
this script-only fix, and the maintained source carries it into the next package.

An active AGY ACP stdio prompt belongs to the current Host connection. Existing
OAuth MCP proxy independence does not preserve that execution channel on Host
replacement. Without a new execution service, wait for AGY's current prompt to
finish before upgrading. The owner's explicit Force direct-install behavior is
unchanged; no new admission gate, automatic resume, polling or daemon is added.

rc.225 restart repair: accepted FIFO can load its exact cold interrupted target,
then confirms terminal status only from the same loaded shared backend while
idle. Replayed turn/completed events are not required. ResumeInterruptedQueue
preserves QUEUE_RESUME_* reasons instead of masking them as a transport outage.
Pending human questions, active Goals, SENDING/UNKNOWN and cancelled receipts
retain their normal guards. See [restart evidence](QUEUE_RESTART_RC225.md).


## Codex queue batching and long turns (rc.265)

Codex sends a continuous compatible queued prefix in one physical offer, in admission order.
Each message keeps its original ID, body, hash and receipt. Multi-message text includes
sender (authorized connection label/grant, local owner or system event) and UTC time headers;
these labels do not attest a native caller thread. The native acknowledgement settles each
member SENT with the same native turn. `deliveryBatch` in CLI/MCP receipts identifies the
physical batch. One outstanding physical delivery per target remains enforced.

Model/effort/mode must match; at most four distinct attachments and 128 KiB of combined
text are included. Incompatible or excess messages remain queued. Control/permission-answer
and automatic continuation messages retain their existing individual paths. Claude/AGY
retain their existing queue behavior.

An ordinary accepted Codex QUEUE whose head has waited 15 minutes may use STEER into the
fresh exact current turn, without starting another round. Explicit model/effort/mode waits
for idle because STEER cannot change those settings. Pending native decisions, revocation,
other writers and UNKNOWN still block delivery. On a pre-write turn change, reread once;
only the adapter's exact structured no-write rejection releases a physical claim for that
one retry. If both attempts fail, originals remain queued with a 60-second cooldown.
Uncertain responses/restarts after claim mark the whole batch UNKNOWN, never replay it.
Single-message UNKNOWN recovery cannot safely prove an aggregate absent and is refused.

Trusted CHAIN_IDLE_CLAIMABLE reminders queued to the same Codex target for the same source
replace older never-attempted reminders. Business messages, node reminders and attempted
or UNKNOWN notices are never coalesced. This uses the existing queue worker, not a new timer.

Never-attempted original queues survive update and resume automatically once native state
proves idle/terminal and ordinary guards pass. Cancelled messages do not return. For an exact
interrupted head needing an owner release, read its current conversation and original queued
receipt first, then supply ALL five fields with one retained request ID:

```powershell
$rid = [guid]::NewGuid() # retain before calling; reconcile this request if UNCONFIRMED
$input = @{threadId='<full Codex UUID>';generation=1;turnId='<confirmed interrupted native turn>';replyId='<original QUEUED reply UUID>';payloadHash='<original 64-hex hash>'}
& 'D:/apps/AI Work Router/app-control/control.ps1' -Command ResumeInterruptedQueue -RequestId $rid -ChangeJson ($input | ConvertTo-Json -Compress)
```

`RELEASED_TO_ORIGINAL_FIFO` releases the existing intent, not a new send. Missing/wrong fields
fail locally before Host access. Native questions/Goals, generation/hash changes and unknown
writes still refuse release. UNCONFIRMED requires readback with the original request identity;
never mint a replacement or interpret a timeout as proof of no write.


Pending next release after rc.265: ResumeInterruptedQueue local missing/invalid JSON
returns its exact QUEUE_RESUME_INPUT_REQUIRED/INVALID code with state NOT_SENT before
any IPC. This differs from a genuine transport UNCONFIRMED, whose original request
must still be reconciled without resending.

Accepted ordinary Codex queues on the shared backend may append supplemental input
to a verified idle/terminal thread whose old Goal is blocked, matching idle SEND.
This does not invoke Goal resume/set, alter status or budget, bypass a native
question, or ignore another Goal control write in SENDING/UNKNOWN. Active Goals
and automatic continuation keep their existing guards. ContinueConversation still
sends directly when idle with no queue; if an original FIFO exists, its new
literal continuation joins that FIFO instead of jumping ahead. A blocked Goal
alone is not reported as the reason for an ordinary queue waiting to dispatch.
