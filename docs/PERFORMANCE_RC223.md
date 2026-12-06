# rc.223: bounded history reads and nonblocking desktop lists

Owner/manager 2026-12-07: code, validation and signed package; manager installs.
The existing direct owner updater remains unchanged: Force, no idle admission,
backup or automatic task continuation. Installation may interrupt Host-owned
turns. This maintenance round does not restart Host or providers.

- codex_watch_list is an asynchronous Tauri command whose unchanged complete
  projection runs in spawn_blocking, so log/file/SQLite work leaves the UI thread.
  No pending question, management information or controls are dropped for speed.
- Last-visible-message timestamps start at a 64 KiB tail and grow only if needed,
  preserving the 16 MiB maximum, source identity/cwd and complete public-line rule.
  Reasoning/tool output/partial records never advance the displayed timestamp.
- The list-only native-question reader has a negative-only append optimization.
  It checks source identity, creation/length/mtime and the previous EOF anchor;
  any question/answer marker, incomplete old record, truncation or changed anchor
  uses the original complete projection. Write/readiness readers cannot reuse a
  display-only negative cache entry: they do a full verification first. Cached
  question/answer/receipt semantics and original turn IDs remain unchanged.
- Both metadata caches evict one entry for a new key at capacity, rather than
  clearing all entries during updates. Added persistent cache state is at most
  64 EOF anchors of 4 KiB, plus the existing bounded metadata cache; no daemon.
- Startup adds the non-destructive watch_replies_queued_fifo partial index on
  mode WHERE status='QUEUED'. It accelerates queue selection and Claude expiry.
  AGY and Codex share one queue selection per existing 3-second dispatch pass;
  physical claim/authorization/FIFO/UNKNOWN checks still run normally.

Read-only native-source benchmark: same 43 existing sources, 43 timestamps found.
Old metadata reader: about 589 MiB logical reads / 451 ms; new reader: about
6.3 MiB / 18 ms. All 42 files unchanged across the comparison returned exactly
matching timestamps; the one live-growing source was excluded from equality.
These isolated reader timings do not measure total application launch time or
prove the installed Host's whole CPU issue is solved. Production CPU/UI latency
must be read back after the manager installs the verified candidate.

Regression coverage includes split native records, overwritten append anchors,
truncation, real question/answer transitions, fresh write-time verification,
public/hidden timestamp distinctions, selective SQL query plan, FIFO and UNKNOWN,
and legacy schema/index preservation. No production business test messages.

Knowledge receipt: Level 1, METHOD-VALIDATION-002 from the preceding diagnosis;
use observed reader equivalence/performance separately from installation and
user-visible acceptance. No new cross-project capture; this is project code.
