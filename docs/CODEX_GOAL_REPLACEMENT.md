# Owner CLI: replace an existing Codex Goal

`ReplaceCodexGoal` is an explicit current-user action. It uses the same
`CONVERSATION_COMMAND` application action and durable Goal-control receipts as
the existing Goal CLI. It does not create a conversation or submit a chat turn.

```powershell
$control='D:/apps/AI Work Router/app-control/control.ps1'
$id='<exact native Codex UUID>'
$request=[guid]::NewGuid() # Save this value before the write.
& $control -Command ReadCodexGoal -SessionId $id
& $control -Command ReplaceCodexGoal -SessionId $id -RequestId $request `
  -GoalObjective '[t-new-item] Exact owner-approved objective and acceptance'
& $control -Command ReadCodexGoalReceipt -SessionId $id -RequestId $request
```

Optional `ExpectedGeneration` and `ExpectedGoalFingerprint` pin a previous owner
read. Otherwise the CLI reads the exact current target and Goal fingerprint
immediately before preparing the action. A missing Goal is pinned as null and
can receive a first paused Goal on an already materialized thread. The command
requires a different objective; it cannot reopen the same completed contract.

The native app-server exposes `thread/goal/set` and `thread/goal/clear`, including
explicit user origin. The [upstream SDK](https://github.com/openai/codex/blob/main/sdk/python/src/openai_codex/client.py)
describes clearing a persisted Goal before replacement. Installed Codex 0.177.3
was also checked by generating its experimental protocol schema locally.

The action archives the old objective, status, budget and accounting in the
existing receipt before any native mutation. An idle active Goal is first paused;
then the old record is cleared and a new Goal is created paused, with a null
token budget and fresh accounting. The old Goal is recorded as `SUPERSEDED`,
never falsely marked complete. A previously missing Goal needs no clear.
Creating the new Goal does not resume it. When management is ready, use a fresh
saved RequestId with `ResumeCodexGoal` and the new Goal's
`-ExpectedGoalFingerprint` for that new paused Goal.

The receipt's `result` includes `operation`, immutable `intent`, `beforeGoal`,
`phase`, `pendingStep`, `oldDisposition`, and the confirmed new `goal` on success.
`APPLIED` requires phase `REPLACED`. `REJECTED` may report a known partial change
(for example the old Goal was paused or cleared, but a new concurrent Goal was
observed before creation). Read its phase; never interpret rejection as rollback.
`UNKNOWN` or `SENDING` is fenced, and must only be reconciled through the original
receipt and native read. No automatic retry, compensating recreation, chat replay
or new RequestId is used to bypass uncertainty. A new invocation with the same
RequestId returns the original receipt; changing its objective is rejected.

Running turns, pending decisions, paused watches, changed target generations,
stale Goal fingerprints and existing uncertain writers prevent replacement.
On Windows, the operation uses only the same original local backend: Desktop
and foreign writer ownership are refused. A cold active Goal is also refused
before loading, because loading it could continue the old task; pause it on its
original owner first. Paused/blocked/completed/missing Goals may be loaded through
the existing metadata-only path, with identity rechecked before mutation.
Each mutation rechecks native idle state and its expected Goal; raw light
connection `thread/goal/clear` and arbitrary `thread/goal/set` remain closed.

The explicit replacement's single metadata-only load waits up to 90 seconds,
outside the light backend's 60-second load bound. It does not use the ten-second
chat-send admission timeout, issue a second load, resume the old Goal or start a
turn. A failed load reports `GOAL_REPLACE_LOAD_NOT_READY` with the native cause
and remains `REJECTED/PREPARED`, before any Goal mutation. Old rejected request
IDs still return their original receipt. This longer wait does not establish
that every native load will succeed; a native stall must still be reported.

Protocol writes lack a server-side conditional Goal revision. The client checks
fresh state at every stage and stops on observed concurrent changes, but does
not claim a cross-process atomic transaction. No installation, provider restart,
Goal change on a production thread, or paid inference is part of offline tests.
