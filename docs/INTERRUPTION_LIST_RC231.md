# rc.231: captured turn comparison is independent of provider BUSY

rc.230 incorrectly placed exact rollout comparison after the WatchStatus session
try-lock. Three BUSY reads therefore prevented the comparison from running.
The installed/success exit status was correct; the interruption list was absent.

The updater now remembers the pre-Stop active threadId/turnId pairs in memory,
then calls ReadTurnOutcomes once after readiness. It no longer calls WatchStatus
after installation. ReadTurnOutcomes uses registered native index + bounded
rollout terminal metadata only, never the provider session mutex. Output includes
interruptedConversations[{threadId,turnId,label,outcome}] and the per-turn outcomes.
A later turn cannot hide the exact captured turn_aborted. Missing evidence is
UNCONFIRMED, never an invented interruption or idle state. No task is resent.

No idle gate, new retry layer, backup, saved task ledger or background worker.
The existing short pre-Stop active read remains; no extra post-update running
observation is made. All captured pairs are passed without the previous 32-row
truncation; one comparison supports up to 256 captured pairs. Each reads at most
1 MiB, only during the install command, never scans the sessions directory.
CLI: control.ps1 -Command ReadTurnOutcomes -ChangeJson
'{"previousTurns":[{"threadId":"<exact native ID>","turnId":"<captured turn ID>"}]}'

Regression holds the provider session lock throughout, proves WatchStatus BUSY,
then resolves an actual isolated native SQLite index and rollout whose old turn
aborted and whose next turn started. Only the exact old turn is listed. Updater
regression reproduces persistent BUSY and one independent comparison with no
retry; missing metadata leaves success exit zero but reports unavailable coverage.

Manager installs the signed rc.231 package. The four rc.230 interruptions were
already resumed by management; no production continuation is sent by maintenance.
Knowledge: Level 1 / METHOD-VALIDATION-004 (experimental), check the actual
post-install consumer path, not only a cooperative status fixture. Project-local
repair and regression, no cross-project Candidate added.
