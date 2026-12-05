# Current owner policy

The owner has superseded the historical idle/review requirements below. Manual
updates are direct, without backups or automatic task replay. Confirmed
INTERRUPTED turns allow FIFO dispatch and an explicit Continue in the original
conversation. See CONTINUE_AND_QUEUE.md.

# Update interruption and protected FIFO recovery (2026-12-05)

## Confirmed incident

The rc.210 owner-run wrapper stopped rc.205 without a conversation checkpoint or
busy-turn gate. The retained installation receipt reports
`taskContinuationVerified:false`, `conversationCheckpoint:null`.
The five exact native rollouts independently recorded `turn_aborted/interrupted`
at 07:19:46.376–07:19:46.397Z, coinciding with the Host stop and backup stage.

On Windows the ownership chain is Host -> `--codex-light-transport` -> on-demand
`codex app-server --stdio`. Host shutdown closes adapter stdin; the transport's
`serve` ends on input EOF and calls `Hub::shut_down`; this closes owner sessions
and shuts its Backend down. Thus owned running turns can abort even though their
rollouts remain on disk. This is not proof that Codex Desktop was killed, nor
that a Unity process itself stopped. Desktop-owned external sessions use another
route and are not equivalent to the Host's on-demand execution engine.

The independent updater protects the updater from its Host exiting. It does not
make native execution survive that exit. Running readiness proves Host startup,
not task continuity. The older continuation-capable independent-job helper was
not the rc.210 combination entry that the owner actually ran.

## Safe future updates

Owner CLI `UpdateReadiness` returns active exact thread/turn IDs from the native
adapter registry, pending decisions and conservative watch vetoes, including
unwatched native turns observed by that connection. It does not poll Claude.
Closed connections, unconfirmed watch states and unsettled non-Claude native
writes are vetoes, not proof of idle. The updater never acknowledges, deletes or
replays UNKNOWN to obtain an idle result; the original receipt remains unchanged.
The existing exact-instance `Stop`/SHUTDOWN now rejects busy/uncertain writer
state. Under the session writer mutex, idle acceptance seals subsequent adapter
RPC admission before allowing shutdown. Tests verify active veto does not close
the adapter and accepted idle shutdown prevents a later turn/start.
The admission seal also prevents automatic reconnect and bridge/FIFO writes
while exit is pending. A lost pipe ACK or failed durable response means no
shutdown; the seal is then released without restarting anything. Replaying that
old response never triggers exit. The original real-pipe ACK regression caught
and verified this boundary before final packaging.

The pinned updater checks and lists blockers before Stop. Default behavior is
fail before shutdown; `-WaitForIdleSeconds <seconds>` waits using read-only
checks and pins the original Host instance/version. A race detected by Stop is
a refusal, not permission to retry that write. Store pre-stop idle evidence and
post-start conversation snapshots in the original update backup. Newly
interrupted snapshots produce a warning; no automatic business-message replay
or continuation is performed. This comparison is separate from Host readiness.

The desktop installer follows the same rule: the former force-confirmation
dialog is removed, and the native installer rejects active or unconfirmed work
even if an older caller supplies confirmRestart=true. It rechecks after backup
and seals Codex admission at dispatch. Signature/candidate/backup guards remain.

For the first update from rc.210 or an older Host, the new owner helper can read
fresh cached management rows as vetoes. They lack an atomic native stop guard.
That transition therefore requires the owner's already-requested idle window,
expressed by `-LegacyIdleWindowConfirmed`; stale/unavailable/active rows still
block. This flag never overrides a busy result. Do not advertise the legacy
check as equivalent to the new Host guard. Public installation remains separately
authorized; production installation waits for the manager's idle-window approval.

## INTERRUPTED queues

Normal completed rounds, including no-final-text rounds, continue to drain their
original durable FIFO. INTERRUPTED is intentionally not silently treated as normal
completion because it also represents an explicit human Stop. UNKNOWN/SENDING
continue to fence physical delivery. rc.210's generic `AWAITING_FIFO_DISPATCH`
reason hid that distinction, and a pending FIFO correctly rejected a new SEND
that would overtake it.

Reads now report `TARGET_INTERRUPTED_OWNER_REVIEW_REQUIRED`. After inspecting
the original queue contents, an owner may explicitly release its exact oldest
never-attempted entry:

```powershell
pwsh app-control/control.ps1 -Command ResumeInterruptedQueue -ExpectedInstance '<exact Host instance>' -RequestId '<new UUID>' -ChangeJson '{"threadId":"<full Codex UUID>","generation":1,"turnId":"<confirmed interrupted native turn>","replyId":"<original FIFO head>","payloadHash":"<original reply payloadHash>"}'
```

The payloadHash is the native watch-reply hash, not an assistant action hash.
The current native thread must be enabled, idle, same generation/cwd and the
same confirmed interrupted turn, with no question/permission/Goal blocker.
The store atomically rejects a different FIFO head or UNKNOWN/SENDING predecessor.
Release performs no native send: it journals permission for that original head
and turn. The existing queue worker rechecks and claims it once, preserving text,
original request identity, hash and receipts. Release survives restart; UNKNOWN
is never replaced or replayed. Later original messages wait for the resulting
turn, in FIFO order. Another interrupted turn requires its own owner review.

Withdrawal of an obsolete unattempted QUEUE remains available through the
existing sender withdrawal path; do not release obsolete business instructions.
No release or production test message was performed during this maintenance.
