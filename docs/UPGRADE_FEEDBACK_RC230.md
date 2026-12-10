# rc.230 upgrade feedback

The independent direct updater keeps one in-memory active-turn list before Stop,
then asks the new Host for the exact original turns after readiness. No admission
lock, idle wait, backup, saved task ledger or automatic continuation is added.
Only registered Codex native rollout metadata is read: exact thread, cwd and
turn, at most 1 MiB per captured turn, at most 32 captures. Unknown/AGY outcomes
remain UNCONFIRMED rather than being invented as INTERRUPTED. Current active
threads are reported separately; active now does not prove automatic resumption.
An old interrupted turn remains listed even if another sender already resumed it.

Optional WatchStatus BUSY is retried at most three times, 200 ms apart. Any
remaining read error is an observation warning with null coverage, never an
installation failure or inherited helper exit 1. Install/hash/readiness failures
still fail. One Start only. No providers are restarted during package validation.

## Manager MCP continuation

For a Codex thread read fresh agbrio_read_chat, use generation and the exact
state.watch.snapshot.turnId (null if absent), and check externalBusy/ownedTurnId.
If already busy, send nothing. Otherwise prepare/review/execute SEND_CHAT:

```json
{"threadId":"<exact native ID>","generation":1,"mode":"SEND","expectedTurnId":"<fresh turn ID>","text":"继续"}
```

Explicit SEND now remains SEND through both normalization and execution; it no
longer becomes AUTO/STEER. A race to busy is NOT_SENT, never a correction injected
into the new turn. Read the original action receipt; do not blindly repeat it.
Local ContinueConversation retains ALREADY_RUNNING/no-send behavior. Claude
messages retain their existing QUEUE semantics. UNKNOWN protection is unchanged.

## Optional question already answered by a normal message

Closing is explicit: do not infer that an arbitrary SEND answered every card.
Prepare/review/execute DISMISS_CHAT_QUESTION with threadId, generation, requestId,
and revision from the exact optional card. For cached connector enum compatibility
use the existing RESPOND_CHAT operation instead:

```json
{"threadId":"<exact native ID>","requestId":"<exact request ID>","input":{"generation":1,"revision":1,"closeOptional":true}}
```

No answers or decision may accompany closeOptional. The card must be nonblocking;
blocking approvals and generation/revision mismatches are rejected. Closure is
local and sends no model message. read_chat moves it to closedAsyncQuestions;
responseSent stays the truthful native value, resolution is CLOSED_LOCALLY.
The already-answered security card was closed locally once in production; no
answer was resent. Existing Root optional card was already closed.

## Existing compact list

Live rc.229 agbrio_read_app(WATCHES) verified 32 of 79 rows, nextOffset=32;
state is top-level. Three AGY rows had RESULT_READY, not null. Each page omits
transcripts/runtime trees; read_chat remains the source for fresh send readiness.
No ACP client is started by this projection.

Validation and signed artifact hashes are retained with the rc.230 local delivery.
This source/package task does not install the release. Manager owns installation.
