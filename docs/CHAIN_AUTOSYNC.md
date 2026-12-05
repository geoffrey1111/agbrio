# Production chain follows native Codex turns

Owner request 2026-12-05; manager approved the existing proxy contract the same
day. This is Host-local, event-driven bookkeeping, not model inference, acceptance
or task dispatch. `done` and cancellation remain management/review decisions.

The watch transaction journals START/END once for an exact native thread,
generation and turn. Public progress edits do not make more events. Existing
watch baselines are not replayed on upgrade. The Host drains at most eight
events per pass; idle passes do not start Node or a worker thread. It invokes
the installed one-shot adapter with the bundled Node runtime. The adapter reads
`chain.mjs list <full-thread-id> --json` and writes only through the original
CLI's `set`/`note` commands and locks. It never reads or writes chain.json or
ops.json directly. No workbench process restart or new resident service is used.

| Exact native fact | Action |
| --- | --- |
| New RUNNING, one identifiable eligible sent item | doing |
| Completed final first line starts 【交付】 or 【待审】 | review with original first line and turnId |
| Completed final first line starts 【卡住】 | sent --wait 等人, reason PM： + original first line and turnId |
| 【停…】, untagged or other unrecognized first line | note only |
| Confirmed INTERRUPTED or FAILED | note only and notify configured Root |
| Multiple items without one explicit whole item ID | note on candidate items and notify PM; no status guess |
| No item or CLI failure | Host log and one queued PM notice; no retry |

An explicit item ID must match a whole token and an item currently assigned to
the exact full native thread. A changed assignment or state aborts the write.
The original CLI remains the final authority for window/dependency constraints.
Queued window work is never automatically promoted to doing. Review/done/closed
items are absent from the CLI in-flight list and are not reopened. When no item
exists, the CLI has no global note destination: record locally and notify PM.

`--by "Codex <original chain line name> <full native thread ID>"`
and `--proxy "Agbrio 宿主 自动同步"` preserve executor ownership. Native reasoning,
tool bodies and user messages are not classification inputs. Only actual first
line counts; a blank first line followed by a label is not a label.

All watched Codex execution lines are selected by default, including Root's
members and child management areas. Current zone managers, other providers,
paused watches and changed generations are excluded. An allow-list or global
off switch is available via the current-user owner CLI, with CAS revision:

```powershell
& 'D:/apps/AI Work Router/app-control/control.ps1' -Command ChainAutosyncStatus
$change = @{expectedRevision=0; config=@{
  enabled=$true
  cli='D:/desktop/游戏开发诊断/开发诊断/生产链路/chain.mjs'
  members=$null # null = all execution lines; [] = none; otherwise full UUIDs
}} | ConvertTo-Json -Depth 4 -Compress
& 'D:/apps/AI Work Router/app-control/control.ps1' -Command ChainAutosyncConfigure -ChangeJson $change
```

Use the revision actually read; a busy sync writer or stale revision refuses
configuration. No delegated MCP capability to self-configure is added.

Before any write attempt the exact event is durably claimed. A crash, timeout or
lost result is `ATTEMPTED_NO_REPLAY`; restart reports it for PM checking rather
than invoking the CLI again. Unattempted events survive restart, but a superseded
native transition cannot regress a later turn. An already completed START is
skipped quietly. Attention notices are deduplicated per native turn/destination
and use existing QUEUE/UNKNOWN guards. No test messages go to real conversations.

Status exposes the latest 64 receipts. The existing D data directory holds
`chain-autosync.jsonl`, including thread/turn, item and old/new state. Admission
shares the updater's session mutex: an in-flight sync blocks shutdown, and an
accepted shutdown blocks new sync workers.

Run `node scripts/test-chain-autosync.mjs <isolated evidence path>` for the
original CLI exercise. Its fixtures use the chain maintainer's original fixture
factory and `--data-dir`, with isolated temporary/retirement paths. Host fixtures
use fake runners so unrelated unit suites cannot touch the production chain.
Compiled/fixture success is not proof the production update or native workflow
has been installed and accepted.
