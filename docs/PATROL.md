# Host-local native manager patrol

## Chain focus patrol (owner opt-in)

Set `chainRoot` to the existing production-chain directory containing `chain.mjs`
to select the chain-focus mode. The default remains the existing idle-area mode;
installing an update never enables either mode or changes its scope.
`intervalMinutes` must be 30–60 in chain-focus mode. It reuses the Host patrol
clock and invokes `node chain.mjs patrol --json --read-only --zones <ids>`.
No conversation cron, extra resident or model call performs the inspection.

The chain command reads its focus/checkpoint data, current management membership,
native conversation state, Codex Goals and the machine's Unity process count.
It returns schema version 1 with `checkedAt`, `findings`, `readErrors` and
`truncated`; it never writes chain files or acquires their write lock. It checks:

- Focus checkpoints due without hit/miss.
- A focused executor idle for at least 30 minutes, without a recorded wait.
  A recent assignment starts a new idle grace period.
- Doing Codex executors with a missing, blocked, inactive or mismatched Goal.
  Managers and AGY sessions are excluded from Codex Goal requirements.
- Focus work waiting for a Unity window while the machine has zero Unity processes.

Unreadable state is neither idle, a missing Goal nor zero Unity. Read errors are
visible in PatrolStatus and settings and do not resolve a previous finding.
An actual clean observation resolves that finding; a later recurrence starts a
new episode. Scheduling does not add reads to ordinary `ready` or workbench refresh.

Only findings enter a durable, fixed metadata QUEUE to the finding's current
Codex/AGY zone PM. No executor receives a message. This metadata never joins an
aged business batch or switches to STEER. Responsibility, source membership,
watch generation, stop markers and owner opt-in are checked again at delivery.
The list names item IDs and evidence, never copies Goal objectives or answers.
Normal checks stay quiet. Persistent findings are notified once, including after
restart; already-admitted and UNKNOWN receipts are never reoffered. Only an
intent proved never admitted may retry, at most twice with the same identity.
Failures remain visible in owner status. Node findings share the existing
item/sequence/time node-reminder identity, so the two producers cannot duplicate
the same checkpoint reminder. Existing node recipients/receipts are not retargeted.

Owner configuration uses the existing revision-bound `PatrolConfigure` and
`ProductionMonitorConfigure` CLI actions. The maintained convenience script
`app-control/configure-chain-patrol.ps1` defaults to a read-only preview:

```powershell
pwsh -NoProfile -File '<installed app-control>/configure-chain-patrol.ps1' `
  -ConfigurationFile '<private UTF-8 JSON>' -ExpectedVersion '<installed version>'
# Add -Apply only when the owner chooses to enable chain patrol.
```

Private configuration keys are `rootThreadId`, `escalationThreadId`, `zoneIds`,
`chainRoot` and optional `intervalMinutes` (30 by default). The root must be a
current selected Codex/AGY zone PM. Each finding goes to its own zone's current PM.
The script preserves the production monitor's enabled switch, launcher, ports and
member scope. Escalation ownership comes from ProductionMonitor configuration;
Claude escalation is visible status, not an automatic Claude conversation wake.
Request IDs and write intents are saved before changes. A lost response is read
back; an uncertain unapplied write is never resent automatically.

Explicitly selecting chain-focus mode can replace an old idle configuration
whose recipient has retired. Its original UNKNOWN wake stays in the ledger and
is never acknowledged, retargeted or replayed. Disabling retains all receipts.
After installation, the owner must enable the configuration; only then should
the corresponding conversation cron be retired.

## Legacy idle-area mode

This optional owner feature checks selected management areas and sends one fixed
wake instruction to the configured Codex or Antigravity manager. Scheduling, decisions, stop
markers, receipts and notifications run in Host. No Claude API, model call or
Claude conversation message is used. Claude area-manager state is observed only
from existing local plugin/native records. Only the awakened native manager turn can use
model quota. Patrol does not dispatch business tasks itself.

## Configure through the current-user CLI

Use the installed `app-control/control.ps1`. Store a private JSON configuration
locally; do not commit actual conversation or management-area IDs:

```json
{
  "rootThreadId": "<native Codex UUID or antigravity:UUID>",
  "zoneIds": ["<management area UUID>", "<another area UUID>"],
  "intervalMinutes": 30,
  "quietMinutes": 10,
  "blockedAlertMinutes": 30
}
```

Root must already manage one selected area. All managers and members are checked,
including members hidden from the execution-only management view. Current native
state checks support Codex, native Antigravity and locally observed Claude Code. Other providers,
missing conversations, stale/unconfirmed native state or changed membership fail
closed and are recorded; they never prove idle. This feature does not modify
area membership, grants, models or permissions.

```powershell
& 'D:/apps/AI Work Router/app-control/control.ps1' -Command PatrolEnable -PatrolConfigFile 'D:/private/patrol.json'
& 'D:/apps/AI Work Router/app-control/control.ps1' -Command PatrolStatus
& 'D:/apps/AI Work Router/app-control/control.ps1' -Command PatrolDisable
```

Enable/disable require the current Host instance and use the owner request replay
journal. Configuration, idle-episode state, original receipt IDs, hourly count,
audit rows and notification deduplication survive restarts. Disabling preserves
them and prevents new wake sends. Re-enable without a file reuses the saved
configuration. Changing responsibility while an unresolved idle wake exists is
rejected; do not erase the journal to work around that fence.

## Decisions and repeat protection

- Check every configured interval, default 30 minutes. No optional completion
  event trigger is installed. A lightweight local-state check observes renewed
  executor work between intervals; it sends nothing.
- Any running manager/member means no action. Fresh busy projections avoid
  native RPC reads entirely. Otherwise require exact native idle state, no
  unanswered requests or pending/UNKNOWN deliveries on Root itself, and a
  last activity older than the quiet threshold. Terminal native activity already
  older than the threshold can qualify on the first check. If no activity time
  is available, start an observed quiet clock rather than invent an old date.
- Root's latest reply first line beginning `【停：等用户】` or `【停：等决策】`
  suppresses waking and produces one owner notification per native turnId,
  including the original line, selected areas and exact turnId.
- The fixed instruction below resolves AUTO against Root's current native state;
  only ordinary SEND is accepted. Busy/changed Root is never steered or queued.
  Existing writer, generation, native-turn and UNKNOWN fences remain active.
- Commit one unique wake intent before submission. Never retry an ambiguous
  attempt, including a crash between journal and native receipt. Root's own
  patrol-triggered running turn does not rearm the episode. Actual renewed work
  is required. At most two wake intents per rolling hour, including failed or
  uncertain attempts.
- After a wake, if Root has answered without a stop marker and no work has
  resumed for 30 minutes, notify the owner once: `巡检叫醒后仍空着`. This
  follow-up is checked at 30 minutes even with a longer regular interval.
  Unconfirmed delivery gets a separate honest receipt warning, not a success
  claim or another send. Root's pending requests/receipts still block its wake;
  inspect the original receipt, never resend it blindly.
- An idle active Goal alone is not a pending question. Member-only questions,
  permission requests or uncertain receipts permit waking the idle Root, with
  a fixed suffix naming each exact member ID and blocker kind. No question or
  result body enters the wake instruction. Normal busy/writer/UNKNOWN guards
  still apply to Root itself.
- If all areas stay idle but blocked, alert the owner after
  `blockedAlertMinutes` (default 30). Each exact thread/kind/request or receipt
  identity alerts once, including across restarts. A new identity is a new
  blocker. The deadline is checked even when the regular interval is longer.
  Three consecutive observation failures produce one alert per failure episode;
  a successful observation starts a new episode.

Fixed wake instruction:

> 巡检：工程区和特效区现在都没有线在跑。按守则“窗口不断档”检查 Main 和工程2：队列里有能做的就当轮派出去；要交给特效或数值的窗口，当轮通知对方。如果确实卡在用户或决策上，这一轮回复第一行写 `【停：等用户】<要用户定什么>` 或 `【停：等决策】<等谁定什么>`，其余照常推进。

## Evidence and notifications

`PatrolStatus` returns configuration, original wake receipt, the eight most
recent checks and eight most recent alerts. Every full check stores one SQLite
audit row with time, per-area state counts, decision (`不动`, `叫醒`, `提醒用户`,
`读取失败`) and receipt ID. Sending updates the same check's row. Private chat
history is not copied into audit logs; a stop alert retains only the required
first line and turnId. Full audit and alert records remain in the profile DB.

Every audit row has `blockers`; status also exposes current blockers and
`undeliveredQuestions`. Desktop/PWA settings show both lists, exact request or
receipt IDs, bounded first-line summaries and the configurable blocked timer.
These summaries stay in local/paired owner views and desktop notifications.

Managed QUESTION notices get one owner desktop alert when BACKLOG/UNKNOWN or
still unconfirmed after 60 seconds. This protection also runs with patrol off.
An authenticated receiver OFFER restores never-attempted managed TURN_RESULT
backlog using its original ID and creation time, oldest first. Questions have
priority and are restored only after the exact source request is freshly
confirmed pending. Positive native answer proof retires an unattempted question;
absence from a failed/incomplete read does not. Claims, native receipts and
UNKNOWN notices are never reset or replayed. Management backlog includes both
direct executor routes and outgoing/incoming upward-report routes.

The plugin heartbeat can offer notifications without a fresh owner message;
it still requires the existing authenticated publisher lease. Native stopped
sessions and plugin deferrals are not bypassed. If the native session cannot
accept the notification, the owner alert and status entry remain the fallback.
Historical backlog is retained for audit, rather than silently deleted. Old
managed completion notices become eligible on the next authenticated OFFER;
cancelled, rebound, expired or attempted routes remain fenced.

Windows uses the existing Starling desktop notification identity/channel. Alerts
also remain in `PatrolStatus`; `desktopDelivery` reports OS acceptance or
unavailability and does not claim the user saw a toast. OS notifications may be
disabled or suppressed by Windows. No Claude relay is used as a fallback.

The feature ships disabled. Offline native-protocol fixtures test successful
SEND receipts and non-replay; they do not demonstrate a real paid model turn
or an actual user-visible desktop toast. Installing/restarting Host and enabling
the owner's configuration are separate owner-run steps. Restart may interrupt
active tasks; it never automatically replays them.
