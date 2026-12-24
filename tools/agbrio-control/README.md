# Starling local control

## Codex Goal continuation

These commands require a Host built with Goal continuation support; copying the
CLI alone cannot add the native capability. Updating that Host requires a restart.
The owner/manager chooses the installation window.

```powershell
$control = 'D:/apps/AI Work Router/app-control/control.ps1'
& $control -Command ReadCodexGoal -SessionId '<exact Codex thread UUID>'
$request = [guid]::NewGuid() # retain this before the write
& $control -Command ResumeCodexGoal -SessionId '<same UUID>' -RequestId $request # shows a stopped Goal
& $control -Command ResumeCodexGoal -SessionId '<same UUID>' -RequestId $request -ExpectedGoalFingerprint '<goal.fingerprint>'
& $control -Command ReadCodexGoalReceipt -SessionId '<same UUID>' -RequestId $request
```

ReadCodexGoal reads bounded metadata and the native Goal, without scanning chat
history, loading a thread for execution or sending a message. Its `resumeAvailability`
shows the current light-connection route. ResumeCodexGoal first reconciles its
original receipt, then pins the current Goal fingerprint and generation. A running
thread returns ALREADY_RUNNING; paused/blocked/usageLimited Goals use the shared
native status-only resume. An idle active Goal uses the existing ContinueConversation
path. No Goal is created, copied or reopened after complete.

A paused, blocked or usageLimited Goal can be left over from work that ended long
ago, so ResumeCodexGoal without `-ExpectedGoalFingerprint` only returns
GOAL_CONFIRM_REQUIRED with the Goal's objective and times and writes nothing. Resume
it with that fingerprint when it is still the current task; otherwise leave it
paused and use ContinueConversation or a normal message.

Paused watches, pending permissions/queues and uncertain writes stay blocked.
Finite token budgets require an explicit owner decision/clear first; this command
does not silently alter them. Native account limits still apply. A thread held by
Desktop or another writer reports GOAL_DESKTOP_OWNER_UNSUPPORTED or
GOAL_THREAD_HELD_ELSEWHERE; it is never taken over. Current Desktop IPC has no
Goal-resume follower command. Re-running with the same RequestId reads the old
receipt, including UNKNOWN, without another native offer.

There is no new timer, poll or resident process. A resumed Goal keeps the existing
on-demand backend through gaps between its rounds; native Goal terminal notifications
or later explicit reads clear that pin. Existing release/reaper behavior then
unloads the finished thread and exits an unneeded backend. Offline fixtures prove
these lifecycle rules; they do not measure production latency or model memory use.

## MCP read failure: local delivery fallback (rc.219)

At the FIRST read_chat HTTP/-32603 failure before prepare/execute, an executor
with already-authorized local shell access must run:

```powershell
pwsh -NoProfile -File "D:/apps/AI Work Router/app-control/control.ps1" -Command DeliveryHelp
```

The help works without a running Host and prints the exact JSON request schema.
Use SendConversationFallback with one saved RequestId and a UTF-8 ChangeJsonFile.
It requires explicit queueRequested=true and priorMcp READ_ONLY_FAILED,
prepareAttempts=0, executeAttempts=0, actionId=null. It reads the recipient locally,
queues the authorized text once, and returns the receipt or an explicit blocked
result. It never steers, calls ChatGPT MCP, clears UNKNOWN or retries a write.
Any prior prepare/execute/actionId means inspect that ORIGINAL action/receipt,
not a new fallback. No local shell authority means report BLOCKED_MCP_DELIVERY
with recipient/error; do not silently stop at NOT_SENT. Existing connector tool
instructions may be cached; refresh them or give the executor this installed
CLI help command explicitly. Host cannot intercept an HTTP failure that never
reaches it. This is prompt-guided fallback, not guaranteed invisible failover.


Use this CLI first for operations on the owner's computer. Use MCP capability discovery first for a delegated assistant; MCP management reads never grant local owner writes.

In the desktop sidebar, open **MCP & CLI** below **Settings**. Copy the setup prompt for an assistant or the PowerShell command for the CLI installed on this computer.

Run `control.ps1` with PowerShell7 on the same Windows user as Starling. Commands: Status, Capabilities, Diagnostics, Start, Stop, Restart. Installed default executable is its parent directory; source use needs `-Executable <existing ai-work-router.exe>`. Stop/Restart additionally require `-ExpectedInstance <instanceId from Status>`. JSON results, nonzero exit on uncertainty; never blindly repeat a write. No credentials or UI automation.

The executable must implement application control API1. Older installations remain unreachable until updated. MCP has separate scoped read/review tools; this local client does not grant remote maintenance or provider control. See the repository's Docs/APP_CONTROL.md for the protocol and acceptance boundaries.

The macOS listener is `/private/tmp/agbrio-control-v1-<effective UID>/control.sock`. Its directory is mode0700, socket mode0600; the Host verifies the kernel peer UID. A lifetime lock fences duplicate listeners and permits replacing only an owned refused stale socket. No TCP listener or remote lifecycle API is added. Installed lifecycle, account and permission behavior still require separate acceptance.

### Install a prepared local update when ready

The maintainer prepares a signed installer and version-pinned PowerShell 7
wrapper. The current owner-selected direct updater verifies exact package/native
bytes and installed Host identity, closes that Host, installs, makes one Start
request and reconciles readiness. It does not wait for idle, create backups,
snapshot tasks, roll back or resume tasks. Explicit manual Force may close only
the verified installed Host PID if its old busy guard refuses; never another app
or process tree. ValidateOnly verifies without stopping or installing. Public
publishing is separately authorized.

Replace one management area's manager from PowerShell on the computer running Starling:

    ./control.ps1 -Command ReplaceZoneManager -ZoneId <uuid> -Provider CLAUDE_CODE -SessionId <native-uuid-or-local_id> -ExpectedRevision <revision> -RequestId <uuid>

Use ReadManagementZone -ZoneId <uuid> for the current revision and each member's active subscriptions. Keep the request ID and original arguments if you need the original receipt. A stale revision returns MANAGEMENT_CHANGED_REFRESH. The change uses the same transaction as the desktop action, and does not register or impersonate a native publisher. This command is only available on the current user's local control pipe.

Add one or more existing watched conversations to a management area, together with their notification routes:

    ./control.ps1 -Command AddZoneExecutors -ZoneId <uuid> -ExpectedRevision <revision> -RequestId <uuid> -ExecutorsJson '[{"threadId":"<native-id>","generation":1}]'

Use the exact watch IDs and generations from Starling. The entire list is checked before anything commits; conversations in another area require an explicit transfer. The original request returns its original receipt on retry. A subscription does not attest that the manager's notification plugin is online.

### Management areas

- Read all areas, exact member IDs, revisions, state and last observed activity: `-Command ListManagementZones`.
- Read one area: `-Command ReadManagementZone -ZoneId <uuid>`.
- Use `-Command ChangeManagementZone -RequestId <uuid> -ChangeJson '<json>'` for the same `CREATE`, `ADOPT`, `APPOINT`, `ADD`, `MOVE`, `REMOVE`, `RENAME` and `DELETE` actions as the owner UI. Supply the exact area revision and member generation where required. The script binds the request to the installed instance and uses the same durable action receipt. Keep the original request ID and content when checking an uncertain result.
- Example JSON for removing a single assignment: `{"action":"REMOVE","zoneId":"<uuid>","revision":12,"threadId":"<native-id>"}`. This does not delete or stop the native conversation.
- An instance MCP grant can inspect assignments via `starling_read_app` with `view: "MANAGEMENT"`. Manage assignments locally using the CLI.

### Pi workspace connection repair

Owner policy (2026-11-22): all active INSTANCE connections may create/manage Pi
conversations within existing workspace ceilings. Source resolves current active
connections on policy reads and native writer admission; expiry/revocation and
action review still apply. This is not anonymous access or an extension of roots.

For a legacy installed Host, the owner-only compatibility command is
`python -B tools/agbrio-control/sync-pi-grants.py --database <router.db> --scope-id <uuid>`.
It previews active connections missing from that exact enabled workspace. Add
`--apply --receipt <new-retained-json-path>` to save the original policy and append
only missing active INSTANCE grant IDs in a transaction. No scope/task generation,
directory/terminal/admin capability, grant, task, message or Host process changes.
It uses the profile store because this Host has no Pi policy operation on its
current-user control pipe; never expose this local owner repair through remote MCP.
Verify with `starling_read_app({view:"FULL"}).piDelegation.workspacePolicies` afterward.
New-connection resolution in source requires a later owner-timed app update;
until then rerun this command after authorizing a new assistant connection.

### Connector discovery recovery

A connector may retain an older tools/list schema after Host updates. If MANAGEMENT is rejected by the client enum, use `starling_read_app({view:"FULL"}).management`; the current-user CLI `ReadManagementZone` remains a read-only alternative. Refresh client tool discovery without revoking or recreating the grant.

A listed tool returning `not available to the model` is not proof that Host received the request. Host Diagnostics reports local Host/adapter observations, not the client tool registry. Rediscover client tools and retry a read once; persistent failures need client-side call/time/error evidence. For writes, inspect the original action and native delivery receipts. Never resend, mint another identity or infer NOT_SENT from a client availability error.

Claude explicit QUEUE accepts up to32 independent unattempted queue entries. Physical offers are FIFO with only one outstanding delivery; SENDING/UNKNOWN blocks every later offer. This does not reopen terminal FAILED actions or authorize replay.

## Antigravity as a management-area manager

This file is installed beside `control.ps1` as `app-control/README.md`. An AGY
conversation with owner-authorized local shell access uses this current-user CLI
for CREATE/APPOINT/MOVE. MCP cannot self-appoint or transfer existing members.
The native full-access setting does not expand a Starling MCP grant.

```powershell
$control = 'D:/apps/AI Work Router/app-control/control.ps1'
& $control -Command ListManagementZones
$change = @{ action='CREATE'; name='Effects'; managerId='antigravity:<native UUID>' }
& $control -Command ChangeManagementZone -RequestId ([guid]::NewGuid()) -ChangeJson ($change | ConvertTo-Json -Compress)
& $control -Command ReadManagementZone -ZoneId '<destination zone UUID>'
& $control -Command ReadManagementZone -ZoneId '<source zone UUID>'
# Replace both revisions and the source generation with the just-read values.
$move = @{ action='MOVE'; zoneId='<destination zone UUID>'; revision=1;
  fromZoneId='<source zone UUID>'; fromRevision=7;
  threadId='<executor UUID>'; generation=1 }
& $control -Command ChangeManagementZone -RequestId ([guid]::NewGuid()) -ChangeJson ($move | ConvertTo-Json -Compress)
& $control -Command ReadManagementZone -ZoneId '<destination zone UUID>'
& $control -Command ReplaceZoneManager -ZoneId '<zone UUID>' -ExpectedRevision 2 -Provider ANTIGRAVITY -SessionId '<native UUID>'
```

Save each request ID before submitting. If a response is lost, read back the
original receipt/current members; never mint a replacement request blindly.
A transfer changes both area revisions; read again before moving another member.
A manager cannot also be an executor. Each executor belongs to one area.
Assignments preserve original conversations and do not send business prompts.

AGY managers receive fixed metadata through native SEND when idle and durable
QUEUE when busy, with exact route/generation and UNKNOWN protection. Opted-in
PatrolConfigure/PatrolEnable may select their stable manager seat; Claude remains
excluded from automatic patrol wakes. Native MCP login stays in `agy mcp`;
Starling forwards the enabled Starling HTTP config without copying credentials.

### Recover Desktop-reclaimed Claude managers

Settings → Connections → Claude 管理通知后台接收, or the owner CLI:

    ./control.ps1 -Command ClaudeManagerWake
    ./control.ps1 -Command SetClaudeManagerWake -ClaudeWakeEnabled $true

Off by default. An explicitly opted-in Host may select the exact existing native
Desktop manager when a READY/BACKLOG task notice waits, the publisher lease is
expired, and Desktop logs confirm `governor_evict` in the same offline epoch.
It may bring Claude to the foreground. It never sends a prompt, imports a copy,
changes a notice receipt or retries UNKNOWN. Current management seats are
rechecked, so replacement managers need no pinned per-conversation setting.
Each offline epoch is attempted once; each receiver has a one-minute cooldown
with a global five-second spacing. Legitimate new offline epochs are not cut
off by an hourly quota.
`OPEN_REQUESTED` only means the OS accepted the activation request.
`LEASE_RESTORED` means an original plugin heartbeat was observed; consult the
original notice for actual delivery. `NO_HEARTBEAT` stays visible after sixty
seconds and never authorizes an automatic retry. Manual pauses, archived or
ambiguous native identities and a closed Desktop are not automatically opened.

Local MCP OAuth discovery, registration and refresh use the existing exact
loopback Host entrance without the public tunnel. Native AGY retains credentials;
original grants, expiry, refresh rotation and revocation remain enforced. Owner
consent still uses the paired public page. A fresh ACP engine is not started
while the local MCP discovery endpoints are unavailable; subsequent reads can
retry readiness without resending a model prompt or a tool operation.

### Claude plugin connection on Windows

From rc.258, run `& $control -Command CheckClaudePlugin` if the publisher count
stays at zero or the original session lacks `/starling-status`. This local read
uses Desktop's strict validator on both the packaged module and user cache.
Check `enabled`, both versions and both states. A `VALIDATION_FAILED` module
needs a compatible build. Resolve an `UNCONFIRMED` check before changing any
settings. `VALIDATED` proves loader compatibility only. Check the exact session
and Diagnostics for live readiness. This check never rotates credentials.

These commands use the local owner pipe and pin the running executable and Host
instance. They do not open a model conversation. Delegated MCP has no connect
or renewal operation.

```powershell
$control = 'D:/apps/AI Work Router/app-control/control.ps1'
$connectId = [guid]::NewGuid()
& $control -Command ConnectClaudePlugin -RequestId $connectId
& $control -Command Diagnostics
```

`ConnectClaudePlugin` uses the desktop connection action. It checks the required
plugin version, installs or updates it if necessary, enables it and configures
the installed and inline identities through the official CLI. Only a missing or
expired same-Host authorization needs issuance. Configured credentials are never
exported. The response contains `authorization` (ISSUED, RENEWED or PRESERVED),
`phase` (CONNECTED or WAITING_SESSION) and non-secret policy metadata.
If the response is uncertain, inspect Diagnostics and the original request on
the same Host. Never retry using a new identity. For an already open session,
wait for idle, run `/reload-plugins` in that original Claude session and enter a
normal message there. Verify fresh `ReadConversation -SessionId <id> -Brief`
inputReady and checkedAt, plus the authenticated plugin version in Diagnostics.
A successful configuration alone cannot prove a particular session receives input.

Automatic renewal defaults to **OFF**. Only an explicit owner choice enables it.
Use a distinct saved request ID per change.

```powershell
$changeId = [guid]::NewGuid()
& $control -Command SetClaudePluginAutoRenew -AutoRenew ON -RequestId $changeId
# To disable later, save another ID and select OFF.
```

ON requires exactly one valid authorization. A fresh accepted heartbeat in its
last 24 hours extends that same authorization by the configured duration from
the renewal time. Missing heartbeats, expiry, revocation or replacement require
owner attention. OFF clears consent without shortening a current authorization.
Diagnostics exposes `claude.connectionPolicy` including `autoRenew`, `issuedVia`,
`issuedAt`, `initialDays`, `latestExpiresAt` and `lastRenewedAt` in Unix ms where
applicable. Unknown historical fields remain null.

The pinned updater accepts `-ConnectClaudePlugin` to request one connect action
after a new installation reaches verified readiness. It never changes the renewal
setting. ValidateOnly, an already installed target, or failed readiness skip the
action. Inspect `claudePlugin.state` and `requestId` separately from installation.

`-Command RefreshClaudePlugin` updates an **already installed** bridge through the
existing official Desktop engine, checks its version, and preserves configuration,
credentials, disabled state and all live conversations. It never installs Claude,
creates an observation authorization or reloads an active engine. The rc.183
wrapper performs this step after installation. Existing live Claude conversations
can load bridge 0.1.27 with `/reload-plugins`; newly recovered engines load it on
startup. Version 0.1.27 recognizes Antigravity fixed task metadata under the same
claim/nonce/native-row receipt rules as Codex, Pi and Claude Code.

Maintainers must follow [the local update contract](../../docs/WINDOWS_LOCAL_UPDATE.md), including delayed-readiness reconciliation and its required regression script.


## Refresh native Codex MCP metadata (rc.222)

`RefreshCodexMcpTools -SessionId <full-native-thread-id>` queues metadata refresh
on that thread's existing local backend. It sends no prompt, interrupts no turn,
and applies before the next ordinary authorized turn. `CodexMcpToolsStatus` reads
its result; only `DESCRIPTION_VERIFIED` confirms the live read_chat description
contains DeliveryHelp/SendConversationFallback. OWNER_NOT_AVAILABLE means no
refresh was applied; Desktop-owned threads are not silently moved or cloned.
New local backend threads also refresh once before their first turn. A metadata
refresh failure does not cancel or replay an authorized business message.
This does not repair remote gateway/network failures or automate CLI sending.

The native app/installed forceRefresh API targets that loaded thread's hosted
Apps tool snapshot on its original backend at the next turn boundary.
No configuration file is written. Status metadata is retained only while the
original thread/backend is loaded, not as a growing persistent task journal.

## Post-install state and closed questions (rc.228)

`WatchStatus` reads existing in-memory active native/ACP turns. It starts no
provider and sends nothing. The installer prints this list once after readiness;
`runningObservationAvailable:false` means the read was unavailable, not all idle.
The list does not prove who started a turn. Read it again before sending Continue.

Use `CloseConversationQuestion -ChangeJsonFile <utf8.json>` with exact
`{threadId,generation,requestId,revision}` to dismiss an optional card already
answered by ordinary SEND. It never marks a native answer as sent. In rc.228,
read_chat/ReadConversation lists these under `closedAsyncQuestions`, apart from
pending `asyncQuestions`. Blocking native questions still require a real answer.

`starling_read_app` with `view:"WATCHES"` returns a compact first page. Continue with
`offset:nextOffset` until `hasMore:false`; `limit` defaults to 32, max50 and bounded
response bytes. `state` is a top-level field; there is no nested `snapshot` here.
AGY UNKNOWN means activity could not be observed, not that it is safe to send.


### Direct updater status (rc.230)
The installer reports exact original interrupted Codex turns and current active
threads separately, from one in-memory before/after observation. No task ledger,
idle wait or automatic resume is created. Optional WatchStatus BUSY retries at
most three reads and cannot turn INSTALLED_AND_RUNNING into helper exit 1.
Missing observation is explicitly unavailable, never an empty idle claim.
For MCP idle-only continuation use SEND_CHAT mode SEND with fresh generation and
expectedTurnId; do not use AUTO. Already-active threads need no continuation.
For exact already-answered optional cards, RESPOND_CHAT input may contain only
{generation,revision,closeOptional:true}; this closes locally without an answer.


### Captured interruptions (rc.231)
The direct updater now calls ReadTurnOutcomes once for its in-memory pre-Stop
threadId/turnId pairs, independently of WatchStatus and the provider session lock.
It makes no post-update WatchStatus observation and adds no retry/background
worker. The list contains exact original turn_aborted IDs; unknown remains unknown.


### Running conversations export during update (rc.232)
The update script calls Export-RunningConversations-rc232.ps1 once before stopping
Host. It writes one UTF-8 JSON file under the D storage root's
updates/running-conversations directory, prints exact IDs/turnIds and returns
runningConversationsExport plus exportedRunningConversations in the install
result. Management checks/restores the originals manually after installation.
Read/write failure is a warning and does not block installation. No post-update
comparison or continuation is run. Codex uses native turn IDs; AGY uses its
existing managed:acp-agent observation token with its explicit source kind.
The version-pinned export script also works alone; its generated default paths
point to the existing installed runtime and the adjacent pinned reader.


### Owner operation receipts and chain patrol configuration

`ReadOwnerOperationReceipt -RequestId <original GUID>` reads the original local
owner operation's result without resubmitting that operation. It uses a fresh
query identity and the exact current Host. `REJECTED` includes the original
structured error; `RECORDED` includes its result. `UNCONFIRMED` and `NOT_FOUND`
never authorize retry. These existing receipts are scoped to the current Host
epoch; a restart does not reconstruct lost old responses.

`configure-chain-patrol.ps1` retains stdout/stderr of a failed CLI command in the
configuration directory, prints its structured error code, and saves the error
response with the attempted journal step. It never retries an attempted step.
`escalationThreadId` must name a currently appointed Claude manager, not a Codex
PM. Root and zone managers may be Codex or AGY under the existing policy.

### Antigravity CLI controls and quota (rc.233)
- `AntigravityPermissions` now also reports native CLI `queuedMessages` (`queue` or `send-immediately`).
- `SetAntigravityQueuedMessages -QueuedMessages <queue|send-immediately>` updates `~/.gemini/antigravity-cli/settings.json` atomically while preserving all other native CLI settings.
- AGY conversations now support explicit `STEER` (sends a concurrent ACP `session/prompt` without cancelling the active turn, allowing native `queuedMessages=send-immediately` step-boundary guidance; never `AUTO`-to-`STEER`) and runtime model switching (`session/set_model`) when a valid native model variant is requested.
- AGY quota refresh uses the lightweight native `agy usage --json` subcommand with bounded single retry on transient network EOF/timeout and explicit error classification.

Codex queue policy and the exact five-field `ResumeInterruptedQueue` example are documented in [Continue and queue](../../docs/CONTINUE_AND_QUEUE.md#codex-queue-batching-and-long-turns-rc265). The CLI validates these fields before Host access; preserve the original request ID on UNCONFIRMED.

Pending next release: missing/invalid ResumeInterruptedQueue input reports the exact QUEUE_RESUME_INPUT_REQUIRED/INVALID code and NOT_SENT, without IPC. Genuine UNCONFIRMED still requires original-request reconciliation.
### Chain focus patrol

`PatrolConfigure` accepts an optional absolute `config.chainRoot` to select
read-only production-chain focus inspection. Its interval is 30–60 minutes;
findings queue fixed status lists to the current Codex/AGY zone PM only. Normal
checks stay quiet. Existing node-reminder IDs and UNKNOWN fences are preserved.
`PatrolStatus` exposes `mode`, `state.chain.readErrors`, plans and original receipts.
`ProductionMonitorConfigure` owns escalation routing; Claude escalation is status
only. Installing does not enable patrol or update these owner settings.
`configure-chain-patrol.ps1 -ConfigurationFile <private.json> -ExpectedVersion <version>`
previews the exact configuration without writes; owner `-Apply` saves request IDs
before the shared CLI actions and reconciles readback without uncertain retries.
See [Patrol](../../docs/PATROL.md#chain-focus-patrol-owner-opt-in) for fields and behavior.
`ReplaceCodexGoal -SessionId <exact UUID> -GoalObjective '<new approved objective>'
-RequestId <saved GUID>` archives the old Goal, clears it and creates a new paused,
unlimited Goal. It never submits a turn. `ReadCodexGoalReceipt` reads its phases;
UNKNOWN/SENDING are never retried. Ownership, current Goal fingerprint and target
generation remain guarded. See [Goal replacement](../../docs/CODEX_GOAL_REPLACEMENT.md)
for partial outcomes, unsupported owners and explicit subsequent resume.

### Stalled execution detection and long-task exemption (rc.272)

Starling checks zone executors on the existing Host clock (no extra daemon or thread):
- Quiet `>= 60 min` without native events (`lastNativeEventAt`): notifies the zone manager once per stalled turn and surfaces on `WatchStatus` (`runningConversations[].stalled`, `quietMinutes`, `stallStatus`, `quietExemption`).
- Quiet `>= 120 min` without exemption: stops the exact `controllableTurnId`, confirms the native turn stopped, then either lets pre-existing queued replies drain, resumes the Goal the stopped turn was working on (a paused Goal last touched before that turn began stays paused), or sends one `【Starling 自动恢复】` prompt for AGY / non-Goal Codex, logging to the chain and notifying the zone manager. Each turn is recovered at most once; a post-recovery turn that stalls again only alerts the zone manager and root/owner without looping.
- Register an exemption before a genuinely long quiet run (e.g. full Unity test or build):
```powershell
$cli = 'D:/apps/AI Work Router/app-control/control.ps1'
& $cli -Command SetStallExemption -SessionId '<full threadId>' -Until '2026-12-18T18:00:00+08:00' -Reason 'Unity长回归'
# Or relative minutes (1..=1440):
& $cli -Command SetStallExemption -SessionId '<full threadId>' -Minutes 180 -Reason '大打包'
# Clear early / inspect status:
& $cli -Command SetStallExemption -SessionId '<full threadId>' -Clear
& $cli -Command StallStatus
```

### Paragraph-based IMPORTANT notification markers (rc.274)

When member notification (`SetMemberNotifications -SubscriptionReportingMode IMPORTANT`) or zone upward reporting (`REPORTING` mode `IMPORTANT`) is enabled, questions, failures, interruptions and UNKNOWN still notify. For a normal completed turn (including multi-segment AGY/ACP replies where progress lines precede the final delivery), Starling splits the final public answer into paragraphs by blank lines / native message segments and matches paragraph starts:
- Member IMPORTANT notifications trigger when any paragraph starts with `【交付】`, `【待审】`, `【卡住】`, or `【找总管理】` (plus legacy compatible prefixes `【阻塞】` and `【停…】`).
- Zone upward IMPORTANT reporting triggers when any paragraph starts with `【找总管理】`.
- Mentioning or quoting any marker in the middle of a paragraph (not at a paragraph start) does not trigger; each completed turn notifies at most once.

Direct input policy (owner 2026-12-23): use a complete verified local native ID; watching, manager membership and Bridges are not prerequisites. Claude AUTO sends when idle and steers while RUNNING; only explicit QUEUE waits for idle. Native approval/plugin readiness and UNKNOWN non-replay checks remain.

## Read-only checks

Both commands only read files on this computer. They change nothing and send no message.

```powershell
& $control -Command HandoffCheck                                  # the conversation that runs it
& $control -Command HandoffCheck -SessionId '<conversation id>'   # one conversation
& $control -Command HandoffCheck -ZoneId '<area id>'              # the manager and every member
& $control -Command TeamFolderCheck                               # ~/starling-team
& $control -Command TeamFolderCheck -Folder '<path>'
```

`HandoffCheck` counts how often a conversation was compacted and how large its record is.
`HANDOFF` means it should hand over to a new conversation, `OK` means it can continue, and
`UNKNOWN` means the application does not record compactions. Defaults: 20 for Codex and Claude
Code, 5 for Antigravity. `-MaxCompactions` replaces them.

`TeamFolderCheck` lists progress files that are missing, too long or older than their log, and
notes that are missing from the index, incomplete, nearly the same as another one, or may contain
a password or key. It names the file and never prints the suspected value.
