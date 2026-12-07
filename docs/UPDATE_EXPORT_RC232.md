# rc.232 final scope: export once before Stop, management restores manually

The update command runs a small standalone PowerShell export script once before
requesting Host stop. It saves a UTF-8 JSON file under the current D storage root:
updates/running-conversations/<UTC timestamp>-<unique ID>.json. The file includes
export time and executing conversation IDs, observed turnIds, provider and label.
The list and file path are printed before Stop and returned in the installation
result as runningConversationsExport and exportedRunningConversations.
These are PRE-UPDATE observations, never a claim that work automatically resumed.

No post-update status comparison, task continuation, extra retry, idle admission,
backup, resident process or model request is added. Management reads the file,
checks the originals after update and resumes them manually. Export read/write
failure is one warning in the result and does not block installation or leak
native exit 1. Optional exporter integrity failure skips it without executing
changed code; mandatory installer/helper integrity remains enforced.

The script uses the already installed, hash-pinned Node runtime for one finite
read-only invocation. It reads registered source identities from the existing
profile and validates native Codex index/rollout identity and cwd. It reads
backwards to the latest task_started and matches completed/aborted/failed IDs;
historical inactive-source reads are capped at 8 MiB. For a persisted running/action-required
watch with an exact recorded turn ID, the reader continues backwards to the latest start if needed; snapshot
state only chooses the read budget and never overrides a native terminal. Namespaced Windows paths use
realpathSync.native. Incomplete/oversized lines and unconfirmed old sources never
become fabricated active/idle state. Unconfirmed sources are counted, not sent as
new questions or alerts. No Host session mutex or WatchStatus RPC is involved,
so the exporter works before updating the currently installed rc.231 Host.

AGY is read from its existing durable ACP observation: RUNNING/ACTION_REQUIRED
snapshot plus the exact matching SENDING prompt receipt and no watch error.
Its turnId is the existing managed:acp-agent:<replyId> observation token, with
turnIdKind=AGBRIO_ACP_OBSERVATION, not a native provider UUID. Snapshot observation
time and basis are retained; SENT/UNKNOWN or mismatched receipts are not labelled
as executing. No AGY process is started or queried. There is no promise that a
persisted snapshot is instantaneous native activity; management still checks it.

Standalone use: Export-RunningConversations-rc232.ps1 -Executable <installed exe>
-StorageRoot <existing D root> -Reader <pinned reader.mjs> -NodeExecutable <bundled
browser-executor-node.exe>. OutputFile is optional; a unique D file is the default.
It never overwrites an existing export and never changes provider data or receipts.

Validation covers both providers, old/mismatched AGY receipts, native lifecycle,
long/incomplete lines, Windows namespace paths, read-only DB bytes, UTF-8 export,
write/read failure and the actual updater pre-Stop path continuing after failure.
AGY positive execution cases are isolated source fixtures; no production test
messages or provider prompts are sent. Current production capture is read only.

Knowledge: Level 1 / METHOD-VALIDATION-004 (experimental): verify the exact script
consumer on the old installed version. Project-local scope correction and tests;
no new cross-project Candidate.


Source correction after rc.232 installation: Kimodo's round started at 13:48:56Z,
was still open at the 13:59:58Z export, and was aborted at 13:59:59Z. Its start
was about 20.6 MB (19.7 MiB) before the tail, outside the old fixed 8 MiB scan. The local SEND
transport is not an exclusion in the reader. Regression now covers a 22 MB open
round and a 22 MB already-aborted round with a stale RUNNING hint: only the open
round is exported. No package or production maintenance is part of this source
repair. captureUnconfirmedCount counts unverified sources (old registrations,
identity mismatches or insufficient source evidence), not live or resumable tasks.
