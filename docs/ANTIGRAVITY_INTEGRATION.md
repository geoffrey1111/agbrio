# Antigravity native CLI integration

## Owner-selected transport

The owner selected official agy CLI with their own Google login on 2026-11-25,
superseding the earlier Desktop attachment plan. Starling acts as a native ACP
client over stdio. It does not extract login credentials, proxy a model API,
automate account switching, install Desktop, or require Desktop to run.
The owner completed native Starling MCP OAuth themselves.

The official ACP documentation supports CLI clients; the FAQ separately limits
consumer-plan headless wrappers. Native protocol compatibility is not a promise
that Google endorses every automated delegation under a personal subscription.
Starling retains native login, model selection, permissions and denials.
References: https://antigravity.google/docs/cli/acp/ and
https://antigravity.google/docs/faq .

## Shared lifecycle and identity

One lazy `agy acp --stdio --disable-telemetry --process-per-session` front
connection routes native per-session workers. The official HTTP MCP path requires
this flag; it is not a second model invocation. No process is started per page or poll. Resolve the installed native
executable through an explicit exact path or the owner's installation PATH;
never download or authenticate while discovering conversations.

Native `sessionId` is authoritative. Starling watch IDs are
`antigravity:<nativeSessionId>`. List and load use native ACP, never title
matching, transcript copying or lock stealing. Read-only restoration uses
`session/load`, which replays history without repeating a prompt. Successful
replay atomically replaces the observed projection; incomplete/oversized replay
cannot replace it with a truncated success. Display message IDs and control
turn tokens are labelled adapter observations, not native message/turn IDs.

## Capabilities implemented in source

| Operation | Native/shared path | Boundary |
| --- | --- | --- |
| Discover existing conversations | ACP session/list | Bounded pages, actual capability required |
| Restore and read history | session/load plus session/update | Exact native identity/project; no prompt replay |
| New conversation | Main + -> platform/project/model/effort/first instruction | Owner creation journal checkpoints native identity before first send |
| Model and reasoning selection | Native `agy models`, session/set_model | Exact native variant encodes reasoning; no invented effort or fallback |
| Title updates | session_info_update | Native title only; no extra naming model call |
| Streaming public text | user/agent_message_chunk | Bounded chronological observation projection |
| Reviewed Codex/Claude -> agy messages | prepare_action/execute_action SEND_CHAT | Existing INSTANCE grant, original hash/ID, physical claim rechecks revocation |
| agy -> Codex/Claude messages | agy's already-authorized Starling MCP | Same reviewed operations and recipient-native receipts |
| Busy follow-up | Explicit QUEUE/queueRequested:true | FIFO; no implicit queue or simulated STEER |
| Selected attachments | Existing hashed attachment cache and local file references | Native file/tool permissions remain authoritative |
| Stop | Exact adapter control token -> session/cancel | Request receipt is not completion confirmation |
| Native tool permission | session/request_permission -> offered once/reject option | No persistent grant, autoapproval or permission bypass |
| Disconnect | Durable UNKNOWN receipt | No retry, new ID, copied prompt or takeover |
| Management | Native AGY may be an owner-appointed manager or executor | Fixed metadata uses guarded SEND/QUEUE; owner CLI/desktop controls appointments and transfers |

Native subagent graphs, arbitrary artifacts, persistent permission changes,
Desktop coexistence and mid-turn steering are not advertised as available.
The CLI direction replaces the previous Desktop transport target. The conversation
capability inventory remains in scope; unsupported native controls stay unavailable
rather than being emulated through a shell.
The shared process remains resident once used; per-session idle memory release
and physical memory measurements have not been accepted.

## MCP usage

1. Read `starling_capabilities` and exact `starling_read_chat` before sending.
2. `starling_list_agent_models({provider:"ANTIGRAVITY"})` reads native variants.
3. Reviewed `CREATE_CHAT` with provider ANTIGRAVITY creates an empty native
   session, returns exact watch generation and nextActionInput; it sends no task.
4. Add the delegated text to nextActionInput and use the normal reviewed
   SEND_CHAT flow. Busy follow-up requires mode QUEUE and queueRequested true.
5. Read original action_receipt.delivery until SENT/FAILED/UNKNOWN. APPLIED
   means acceptance. SENT confirms the native prompt result, not task success.
   UNKNOWN stops later dispatch and never automatically resumes after reconnect.

The owner New conversation form sends the first instruction through the same
adapter under a separate durable owner creation receipt. Codex and Antigravity
support owner creation. Claude Desktop creation is not supported; existing
Claude conversations retain plugin-based bidirectional text messaging.

## Verification boundary

Local fictional ACP subprocess tests cover exact one-send identity, explicit FIFO
queue, native permission choices, disconnect UNKNOWN and grouped history replay.
An MCP integration fixture also checks reviewed action provenance and revocation
before a delayed native offer. No real model quota is used by these tests.
Native CLI installation/login/MCP discovery and model catalogs were observed;
real model round trips, real title changes and physical-phone acceptance remain
separate acceptance steps requiring the owner's test-quota permission.


## Real-provider acceptance boundary

A real Codex creation and reply passed. One real Antigravity attempt created a
native session, updated its native title and reached an ACP permission request.
That request was not approved, so a completed model/MCP round trip is not yet
established. Do not replay an uncertain original attempt. Independent Claude CLI
login is not required for existing Claude Desktop plugin-based messaging.


## Owner default permission mode

The current-user owner CLI exposes `AntigravityPermissions` and
`SetAntigravityPermissions -PermissionMode FULL_ACCESS` (or `ASK`).
The default for installations without an explicit owner choice is ASK.
An owner choice is persisted across Host restarts; all subsequent native ACP
processes inherit it, so it is not a per-conversation toggle. FULL_ACCESS uses
agy's native `--dangerously-skip-permissions`, not synthetic approval replies.
This is local tool approval, not Windows elevation or an Starling MCP grant.
Only the owner control surface changes this setting; assistant actions cannot.
Changing it never restarts a running native process. The read response reports
`defaultMode`, `runningMode` and `pendingNextLaunch`; an already-running process
keeps its original mode until its next launch. Finish active tasks before an
owner-chosen restart. Default changes do not resend any original task.

The desktop Settings > Connections > Antigravity (AGY) panel exposes the same
owner setting, its saved default, actual running mode and pending-next-launch
state. Saving never restarts AGY. On an uncertain save, refresh reads the actual
preference before another write is permitted.

## Titles, progress and client discovery

Reviewed CREATE_CHAT label is applied to the watch before the first instruction;
native session_info_update titles may subsequently replace that initial label.
read_chat.state.progress reports lastNativeEventAt, lastPublicTextAt, activeTools,
latestToolStatus, promptPending and transportConnected. No reasoning or tool
arguments are exposed. A fresh connection observation is not model progress;
silence never confirms failure and does not cause automatic retry or stop.
SENDING remains pending until the exact native session/prompt result arrives.

starling_capabilities.tools and MCP tools/list share one scoped registry, including
starling_list_agent_models for INSTANCE/OWNER (not legacy BRIDGE scope). If Claude
still lacks a tool returned by that registry, refresh its MCP discovery when safe;
this does not require an Starling Host restart, OAuth reset or replay of any action.
The server cannot guarantee when a third-party client refreshes cached schemas.

## Explicit reviewed management membership

A shared INSTANCE grant does not attest which native manager called CREATE_CHAT,
so Starling does not guess a creator zone. After creating a chat, read management
with read_app FULL/MANAGEMENT, then prepare/review/execute ENABLE_WATCH with:

```json
{"threadId":"antigravity:<exact-native-id>","management":{"zoneId":"<exact-zone-id>","revision":53,"managerId":"claude_code:<exact-manager-id>","generation":1}}
```

Use actual revision and generation, never the example values. This reuses the
existing operation and permissive input object for cached clients, not a new
tool name or operation enum. Only APPLIED CREATE_CHAT results from the same
active grant are eligible. The atomic write rechecks grant/review provenance,
manager/revision, source generation and existing membership; no transfer, manager
appointment, permission changes or native message submission is performed.
Read the original action receipt after uncertainty; never repeat UNKNOWN.

AGY management TURN_RESULT uses the existing passive notice pipeline and exact
managed:acp-agent:<original-reply-id> only after that original receipt is SENT.
The exact subscription/turn/state notice identity deduplicates repeated scans;
old UNKNOWN notice claims stay fenced. Completed joined chats can be discovered
once on a later scan; this is metadata notification, not business task replay.
AGY sources are excluded from the native Codex thread poller.


## Subscription quota (desktop and paired phone)

Settings > Usage shows native AGY model-group five-hour/weekly remaining
percentages and reset times. Opening the page, visibility events and automatic
checks read only a bounded (64 KiB) sanitized local snapshot. They never start
agy or acquire the ACP/session gate. A snapshot keeps its original observation
time, is labelled stale after five minutes and expires after 24 hours. A real
zero remains zero; disabled windows are omitted.

The explicit refresh button invokes `antigravity_quota_refresh` (desktop)
or paired authenticated POST `/v1/mobile/antigravity-quota`. GET and
`antigravity_quota_read` immediately return the bounded cache and may schedule
one isolated background refresh: successful observations last fifteen minutes,
automatic failures cool down for five minutes. The native refresh has single-flight
admission, a five-minute successful-result cache and five-second manual spacing.
Phone refresh is a bounded passive observation, not a business command, and is
never automatically replayed.

The hidden helper runs below normal priority in an Starling-owned isolated profile
and working directory, overriding USERPROFILE only for that child. Native Google
login stays with the native CLI; Starling does not read or copy authentication
files. A native `mcp list` preflight must report no configured servers before
`usage --json` can run. Unexpected MCP discovery or profile reparse points
fail closed. Existing global/native MCP configuration and business sessions stay
untouched. Do not replace this with a normal-profile headless probe: that path
initializes global MCP authentication.

The lightweight native usage subcommand has a 35-second timeout and one retry
only for transient network EOF/timeout, a 64 KiB stdout bound and bounded,
classified stderr. It does not start a print-mode session. Acceptance requires
`command.name=usage`, `num_turns=0` and an empty `conversation_id`; raw responses,
identity, descriptions and credentials are never cached or exported. Only
validated group names, remaining fractions, reset times and observation time
are stored in the physical D-drive app data root as `data/antigravity-usage.json`
(the legacy `%LOCALAPPDATA%/AIWorkRouter` spelling resolves to that same root).
Failures do not imply expired login or exhausted quota; prior readings retain
their timestamp. No native model inference, task interruption or OAuth replay
exception is authorized by this feature.

In rc.269, profile validation streams every entry without following links, queues
only directories, and bounds the directory structure at 512 plus a two-second
scan deadline. Ordinary retained native logs do not consume a directory budget.
The old rc.234 total-entry limit could reject a healthy profile once its normal
logs filled the 512-entry budget. Real reparse points still fail closed;
directory/deadline exhaustion reports `QUOTA_PROFILE_CHECK_LIMIT` or
`QUOTA_PROFILE_CHECK_TIMEOUT`, not an authentication failure. The UI labels prior
values as last read when validation or cache persistence blocks a refresh.

## ACP MCP connection and management automation

Before `session/new` and exact `session/load`, Starling forwards the enabled
`starling` HTTP endpoint (or an entry still named `agbrio`) from the native `.gemini/config/mcp_config.json` as ACP
`mcpServers`. The official native per-session worker resolves its existing OAuth.
Starling does not copy token files or Authorization headers. A missing/disabled
entry stays absent. Finish `agy mcp` authentication in native AGY if required;
permissions and native denials remain visible and are not silently approved.
See https://antigravity.google/docs/ide/extensions/acp/ and
https://agentclientprotocol.com/protocol/v1/session-setup .

AGY can read and send reviewed messages with its existing MCP grant. Management
appointment and cross-area transfer intentionally use the current-user owner CLI,
not a new self-appointing MCP permission. See [management areas](MANAGEMENT_AREAS.md)
for exact commands. Native full access does not grant extra Starling MCP scopes.

Native confirmed terminal results also reach standalone `codex_wait` TASK/TURN
subscriptions. Recovery uses the original SENT receipt with exact generation,
project and current subscription; no UNKNOWN is declared completed or replayed.

## Independent MCP broker (owner choice 2026-12-02)

The owner opted into `tools/agy-mcp-proxy`, a separate standard OAuth client,
not a model proxy or extraction of native credentials. See
[AGY_MCP_CONNECTION_PLAN.md](AGY_MCP_CONNECTION_PLAN.md). After real owner consent,
the exact hash-pinned stdio bridge may replace only the enabled Starling entry.
Native ACP per-session workers, identities, permissions and task receipts remain.
Other MCP servers and native provider authentication are unchanged. Existing
active prompts are not silently migrated or replayed. Host updates leave the
independent broker and its D-drive DPAPI credentials running.
