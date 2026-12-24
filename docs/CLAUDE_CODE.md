## Claude QUEUE late native receipts (2026-11-25 source fix)

Explicit QUEUE can journal an independent intent while an earlier Claude offer
is SENDING. This does not dispatch it: only one physical offer is outstanding,
and active authorization, native approval and exact generation checks
remain enforced. Explicit same-generation QUEUE may retain a later independent intent; UNKNOWN still fences every physical offer. A reviewed STEER may pass a never-offered QUEUE while the native turn is RUNNING, but cannot pass an uncertain physical offer.

Plugin 0.1.34 distinguishes SUBMITTED (native submit API invoked) from SENT
(an independently stored native user row). A SUBMITTED offer keeps waiting while
its exact publisher lease stays healthy, even across a long native turn; 30 seconds
does not turn this known pending stage into UNKNOWN. An offer with no plugin
submission acknowledgement, or a lost/changed publisher, remains uncertain and
non-replayable. A late authenticated
session.append receipt for the original request may settle UNKNOWN to SENT.
Read starling_action_receipt with the original actionId and action payloadHash;
use current delivery plus nativeMessageId, not the initial result.QUEUED copy.
Never re-execute/ACK around uncertainty or copy the message into a new ID.
After the original receipt is confirmed, a later FAILED/NOT_SENT action remains
terminal; its sender may separately review a genuinely needed new request.
No Host restart or manual database editing is needed for late receipt recovery.
# Review-board status through MCP (Windows rc.161)

Use `starling_list_boards`, then `starling_read_board({boardId})` for REVIEW approvals.
Optional `group`, inclusive `since` and exclusive `until` filters accept group
ID/text and RFC3339 or date-only bounds (Asia/Singapore). Read every `nextCursor`
with the same filters; restart on revision change. `rows` retains item decisions,
verbatim comments/newlines and timestamps, including archived status. This grants
no approval or dispatch authority. Old connector schemas can omit filters and
read all pages. The running Host must be updated before this path is available.

# Reviewed assistant messages (2026-11-20)

The owner now permits Codex and Claude assistants to communicate with an existing Claude session through reviewed INSTANCE `SEND_CHAT` actions. This supersedes earlier blanket MCP-write restrictions below only for this native-plugin text path. Reuse existing management areas and grants; this development does not configure clients or dispatch real work.

Read `starling_read_chat` for exact identity, generation, history and `sendContext`. Prepare/review/execute `SEND_CHAT` as usual. AUTO requires a fresh input plugin: send when idle, STEER the exact RUNNING turn when busy. Only explicit `mode=QUEUE,queueRequested=true` waits for idle. No watch or Bridge is required for a verified local UUID. Native approval requests block delivery. Claude creation, permission answering, model/effort changes and assistant attachments remain unsupported.

A distinct durable assistant-origin record binds the reviewed action hash and grant to the native command. Authority is rechecked before its one physical offer. `starling_action_receipt.delivery` reports current delivery, and `nativeMessageId` identifies the independently stored native row. APPLIED with QUEUED only records acceptance. UNKNOWN is never resent automatically. Native permission/model settings and the generic provider adapter's `WRITES_ENABLED=false` remain unchanged.


## 2026-10-27 — Claude full connection in one guide
The Claude assistant guide keeps MCP read/dispatch and native notification/owner-phone-reply setup in one desktop page. Its native button invokes only the existing explicit desktop Connect Claude action; route selection/copy/phone/MCP cannot invoke configuration. No new remote admin endpoint. Cold setup verifies the packaged minimum plugin version against the actual installed manifest, performs one supported official user-scope update if older, verifies readback and enablement, and repairs missing non-secret hostUrl while retaining configured credentials. It never copies an existing secret or rotates it just to fill a missing address. A healthy live publisher is still reused without administrative commands. Prepared, authenticated loaded, notification tool availability and an exact WAITING registration are different gates; none establishes DELIVERED without a stored native notice row. No waits inferred from past conversation or whole-app access; no test waits/prompts on live owner sessions.
## 2026-10-24 plugin0.1.10 and guidance-first original replies

The Codex command now documents reviewed CREATE_CHAT and AUTO follow-ups. It adds no new native Claude hooks or Claude MCP write/create capability. Current owner replies do not silently queue while busy/offline; Queue is explicit. Claude Bridge sends require idle/ready. Native decision/permission and UNKNOWN/no-replay protections remain. Refresh MCP discovery after updating Host to see CREATE_CHAT/current action input. The native prompt.submit contract waits for idle; this release does not simulate guidance with abort/asUser/hidden peer messages.

## Local Claude plugin authorization
On Windows, Settings → AI Assistant → Claude Code shows the last local plugin authorization's expiration. Choose 30, 90, 180, 365 (default), or 730 days. The saved duration applies to new credentials and the next explicitly opted-in renewal.
Changing the duration alone leaves existing credentials and the separate assistant MCP grant untouched.
[Local owner CLI](../tools/agbrio-control/README.md#claude-plugin-connection-on-windows)
provides ConnectClaudePlugin and SetClaudePluginAutoRenew. The latter defaults to OFF.
Legacy 30-day authorizations retain their original expiry until an owner-authorized renewal.
The 24-hour warning remains active while the credential is approaching expiry.

Only Claude task notices less than 10 minutes old may be pushed automatically. Older unclaimed notices are marked BACKLOG, including old questions. The manager can inspect them in `starling_read_app` → `management.zones[].notificationBacklog`; nothing is sent for reading the backlog. Results stay in the original conversations. Delivery with uncertain native receipts is never retried as a new notice.

## Codex result reminders

Update both Starling and its Claude plugin (0.1.9), then reload the plugin when the current task is idle. Ask Claude to notify this conversation when a selected Codex turn finishes. The native `codex_wait` tool registers one exact turn; it also supports checking and cancelling the reminder. Keep the requesting session open. The default expiry is one hour, with an explicit maximum of 24 hours. Result, attention or failure ends the one-shot wait. Cancelling does not stop Codex.

The notice contains only identity and status. Claude reads the actual result through your existing authorized MCP connection and follows only your existing instructions. Unknown delivery is not resent automatically. Updating does not create reminders for old requests.

## 2026-10-22 — Task trees and owner decisions

Plugin0.1.7 adds native owner question/permission capture through the existing authenticated exact-session adapter. Supported held native requests remain bound to native call identity, payload revision and publisher lease; unsupported/expired requests return to the native client. The reader also projects supported native next-step cards, keeps questions usable through peer progress, and retires them after a later owner message or a newer decision. Full descendant activity and derived child readers follow exact membership/canonical roots; optional child-result notification defaults off. Manual owner sends retain existing permissions/settings, independent receipt evidence and no automatic replay. Autonomous/MCP/cross-provider Claude writes remain closed.

## 2026-10-21 — Actual desktop direct-reply correction

Owner screenshot reopened acceptance: a direct reply failed before entering the plugin queue. Its prior publisher was stale; a replacement instance registered about10 seconds after the failed attempt. The UI promised queueing while disconnected but enqueue required a fresh plugin. Explicit owner intent now persists for the exact observed native session/canonical root under its authorized connection; physical dispatch still requires the live authenticated publisher, unchanged root/generation, native approval/writer fences and an at-most-once offer.

The target transcript contained only a local /starling-status command, incorrectly treated as a perpetual model turn. Status now skips local command context, preserves an earlier genuine running turn and marks only a fully read command-only transcript EMPTY/idle. A bounded/oversized scan cannot prove idle. EMPTY maps to IDLE in the composer; queued text can dispatch at that confirmed idle state. No Claude shared backend, model session launcher, autonomous/MCP write permission or uncertain-send retry is added.

Prior disposable unauthenticated CLI SENT receipts do not establish this real desktop target works. Installed signed rc33 actual-desktop acceptance passed: the exact conversation from the owner failure screenshot received the original test text once through authenticated PWA; a unique plugin-origin native user row and independent SENT receipt were observed, followed by a normal native model end_turn acknowledgement. Earlier failed attempt retained. Core242/private Host276/public Host271/WatchChat18 and signature/manifest/tamper checks pass. No new shared Claude backend or model/permission change. Hidden-page foreground emulation verified the real reply renders; physical-phone adoption and long-duration stability remain unverified. Installer is a local candidate, not a published release.

## 2026-10-21 — Transcript-owned transport recovery

The exact native session transcript owns turn/state/final replies and paged user/assistant history; tool output, reasoning and sidechain content are excluded. The plugin publishes liveness and submits owner-approved text. Plugin shutdown expires its lease, not the conversation. Unchanged transcripts recover after plugin reload; delayed shutdown from a foreign instance cannot replace the current publisher. Watch lifecycle states normalize to UNKNOWN. QUEUE can cross turn changes; SEND retains expected-turn validation. Existing owner-only Claude writes and at-most-once receipts remain.

Validation: frontend 604, Core 242 and Host 269 tests pass. Installed signed rc30 recovered previously stuck sessions and exercised direct owner reply plus owner-approved Bridge relay into a disposable unauthenticated native CLI session; both obtained stored SENT and native message identities, with no model usage. This proves native input/receipt transport, not successful authenticated model completion or hardware phone UAT. The installer remains a local candidate.

# Claude Code Desktop — quota-free engineering phase

## 2026-10-12 — Owner-authored Claude replies (released 0.1.34)

The owner now explicitly requested direct Claude Code replies and standalone conversation monitoring, with one genuinely needed owner message for real acceptance. This supersedes observation-only wording only for authenticated desktop/PWA manual text input. Do not generate additional Claude test prompts, restart/resume/abort the original task, alter native permissions/model, or enable autonomous/MCP/cross-provider Claude writes. Dot and its eight formal subscriptions are unchanged.

A provider-qualified internal chat key contains the exact native UUID (`claude_code:<session UUID>`); ClaudeCodeAdapter still verifies native UUID, canonical cwd, publisher instance and lease. Titles remain display-only. Standalone watchers share the existing notification journal, retention, pause/remove and visit-order behavior; Codex polling excludes Claude keys. Bound Bridge chat contexts pin the current binding revision and endpoint through the existing generation fingerprint.

The official plugin 0.1.3 advertises manual-input protocol 1 on its existing authenticated metadata heartbeat. Only a manual owner Send creates a command. The Host claims an offer durably before replying and never offers it twice; the plugin records uncertainty in its native persistent store before `$.prompt.submit`. Submission/HTTP 2xx is not SENT. A separate main-session `session.append` observation checks the final stored user row, pinned native UUID, own plugin origin and exact text hash before its receipt records SENT. Duplicate notifications/requests, process restart, changed instance/root/binding, revoked credentials and unknown send status cannot cause automatic resubmission. Lost receipt delivery retries only the receipt. Queueing during an observed running turn waits for that exact turn to complete; known native pending approval, failed original task and competing/unknown writers do not dispatch it. After a safe plugin reload, a fresh SESSION_START is identity proof, not idle proof: an explicit owner QUEUE uses the native prompt queue, which itself waits for the running task. Never label this as native idle or goal recovery.

Desktop/PWA use the existing quiet composer: pending/sent status on the message, no acknowledgement modal and no duplicate receipt row. Claude text replies inherit original model/permissions; attachments, native goal management, abort/steer and automatic Bridge relays remain unavailable. Only content received by this adapter is shown, not a complete historic native transcript. Input stays disabled until the new protocol is actually registered; installing a package alone is not readiness.

Agbrio0.1.34 is published and installed; official enabled user plugin0.1.3 is updated with existing credentials retained. Source Windows38252017715 and exact signed-installer Windows38255593360 both succeeded. The owner has an original task running and explicitly deferred /reload-plugins until completion. Current-session protocol readiness and genuine owner-message delivery remain OPEN; isolated tests and installation are not real-provider acceptance. Once the original task finishes, reload the plugin without --force, wait for protocol1, then open the Bridge original-chat action or the standalone watched conversation and send the actual needed text. Check the independently observed SENT receipt; an uncertain result must not be resent automatically.


## 2026-10-12 - Named conversations and explicit desktop connection (source candidate33)

Owner approved local adjustment: show the native conversation title first, directory/status second, and exact session ID in expandable identity details. Never route by display name; duplicate titles stay distinct by native UUID/root. Missing titles are explicitly unnamed. Preserve positions during the current picker visit and support arrow/Home/End keys. Desktop and PWA share this presentation.

The current Mods API does not expose a documented title getter. ClaudeCodeAdapter's Desktop leaf projects only the native session-file metadata prefix (cliSessionId, cwd, title), and only after exact registered UUID + canonical root validation. It stops before transcript/configuration/approval fields, rejects unknown prefix layouts, skips links/ambiguous names, limits discovery and caches titles for60s. Never imports private chat bodies or creates registrations from files. This is a narrowly approved display-metadata exception to older no-private-file wording; the native event stream remains the sole reply/status source.

Since Windows rc.162, metadata key order may place title before identity; both must
still appear before the payload boundary. If desktop title metadata is unavailable,
the catalog and observed-chat display may read a bounded native transcript fallback
for an already known exact UUID/root: native custom title first, then the first
public user prompt's first line (80 characters). Only head/tail 128 KiB windows and
lines up to 16 KiB are inspected; prompt fallback comes only from the head. Meta,
tool, sidechain and local-command content is excluded. Cached display titles track
file length/modification time. This display fallback creates no registrations,
provider calls, model activity or transcript/store writes and is never routing
authority. Missing or unverifiable sources stay unnamed. Desktop titles win in
list projections; existing archive/lease filters remain in force.

Desktop's explicit Connect Claude Code action discovers the bundled supported native engine and uses only official plugin administrative CLI commands. No session launch/resume, prompt, model call, force reload or interruption. Reuse a proven live publisher before any administrative command. Otherwise inspect both installed and SDK-inline configuration identities; complete saved config returns WAITING_SESSION without rotating credentials. First configuration uses stdin only, no secret argv/file/clipboard/IPC response. A refused/partial attempt revokes only its newly minted credential, retains original tasks and does not claim connected. Different Host configuration is not overwritten. Only a real fresh callback is CONNECTED. Mobile and MCP have no administrative connect surface; manual setup is hidden under connection management.

560frontend/61files,229Core/2ignored,236Host/33ignored + main1 PASS;9scoped Host cases cover identity/privacy/duplicate/failed/repeated setup. Read-only actual Desktop title projection PASS with an existing registered session, no provider/model/write. Fictional desktop1280x900/phone430x932 has no horizontal overflow, visible footer, exact duplicate-title selection/keyboard routing, connect1/manual-setup0/send0. First-time app-owned real installation/configuration and complete naturally arriving Bridge reply remain unverified. Existing caller environment's blocked agent credential-write operation was not retried or moved behind this feature; new secret-writing native checks are fixtures only. Public Windows/release/install gates pending.


Owner decision, 2026-10-12: implement Claude Code Desktop integration, but do not
send messages using the owner's Claude Code or consume the limited quota.
Agbrio0.1.32 is released and installed as recorded below. Real Claude session
activation and naturally occurring reply acceptance remain OPEN. Plugin0.1.2 is
a separate diagnostic update; successful installation is not live acceptance.

## 2026-10-12 continuation: live observation authorized

The owner is already using Desktop Code and asked to see naturally arriving replies
in Starling. Observation setup, packaging and safe activation may continue; the
original no-send/no-extra-model-request restriction remains. Do not restart the
active Code engine, force plugin reload, submit a prompt or resume a duplicate CLI
session. A pending cache-invalidating reload must be left pending. Native observation
acceptance requires an actual naturally occurring answer at the bound Bridge.

The running Desktop engine was resolved through its actual Windows process image
(not its virtualized path) and reports2.1.295. Its official strict plugin validator
first rejected an SDK helper nested inside register. Lifting SDK helpers to module
scope repaired that compatibility error; strict validation and7offline fixtures pass.
Permission observation has a native error handler that passes through unchanged.
These results prove packaging/API compatibility, not an observed real reply.

## Diagnosing an absent publisher

Claude Code 2.1.345 rejects 0.1.30 before activation because the hook passes
the SDK handle to a nested helper. Keep all helpers receiving that handle at
module scope. From 0.1.31, `/starling-status` registers before session identity
and reports missing or invalid options even if publishing cannot start.
A module rejected before activation cannot supply a command. In that case
run the local owner CLI `CheckClaudePlugin` (rc.258+) to check the package and
the user cache. After a compatible update reload the original idle session,
then check a fresh authenticated heartbeat and that session's input readiness
on its next normal turn. A transcript update alone cannot confirm recovery.

## Implemented boundary

`CLAUDE_CODE` is an exact-role Bridge provider. `ClaudeCodeAdapter` owns native
session UUID + canonical local cwd verification, supported engine version,
45-second publisher lease, publisher-instance identity and normalized events.
Display labels and Desktop panes never route. Only explicit owner binding creates
a business endpoint; catalog registration is not automatic takeover.

The official Mods plugin in `tools/starling-plugin` registers observation
hooks only. Desktop Mods require Claude Code2.1.286 or later per the current
official documentation. An executable's Desktop app version is not the engine
version and does not prove compatibility. Runtime acceptance is still OPEN.

Native `turn.start` pins a runtime turn UUID. `turn.complete` with reason `answer`,
not aborted, carries the final visible answer and the same turn UUID. The adapter
keeps the complete text/code bytes; it never reads reasoning, credentials, other
chat files, screenshots or terminal input. Empty, oversized, interrupted,
refused/error or unconfirmed-turn outcomes never become a complete source reply.
Missing content is not silently truncated. Reply identity is the native session
and turn, not an invented native message ID.

Metadata heartbeat is5s, below the existing15s UI freshness budget. It does not
read provider content or start a model turn. Event delivery is serialized,
bounded and retries the same event ID/body; SQLite digest/sequence fences survive
restart. A new publisher instance cannot replace a still-live owner. Revocation
or expiry stops observation; explicit re-pairing may reclaim the same native
identity only after the prior observation credential is inactive.

## Setup and privacy

In the binding picker choose Claude Code. Desktop's explicit **Generate
observation credentials** action creates a30-day observation-only credential.
Its hash is stored in the existing private Router database; the secret is only
returned for the owner's setup. Native connection metadata supports later
revocation. Generating/copying config does not install, start or configure Claude.
Mobile may inspect the directory/select a live session but cannot mint credentials.

The plugin's `hostUrl` accepts only a literal loopback HTTP origin and port from
Starling. Its token option is marked `sensitive` for Claude's secure config storage.
Do not paste this private setup into dot or publish it. The event endpoint rejects
browser Origin and public proxy/Cloudflare headers; mobile/OAuth credentials do
not grant event publishing. Catalog responses contain metadata only. Registered
sessions are not automatically exposed as new delegated Bridges.

Install the plugin through the owner's supported Claude Desktop plugin workflow
only after native compatibility/configuration is ready. **This task did not
install it, change Claude settings, open/start/resume a session or submit a prompt.**
No `claude -p`, model API, first-party token extraction, remote UI automation,
CLI duplicate session or permission bypass is involved.

## What can and cannot be claimed

The source candidate can bind registered sessions and read normalized completed
answers through desktop/PWA Bridge. Hook completion feeds the existing exact
ReplyObservation and reply-ready Events machinery only for active, non-trashed
bound Bridges. Duplicate callbacks do not create duplicate observations. The
existing8 real subscriptions are not edited or broadened by this implementation.
Waiting native approval is shown as ACTION_REQUIRED; resolving Claude approval,
Claude-specific decision-required event integration and Goal controls are not
implemented here.

All production Claude writes are closed by `WRITES_ENABLED=false`, the Host send
guard, the Core claim guard and disabled confirmation UI. Approving a draft is
not a physical send. No Claude writer/run, queued prompt or UNKNOWN attempt is
created by a rejected send. Other providers retain their normal approval rules.

`tools/claude-code-adapter/control.mjs` is a separate offline prototype using the
documented `$.prompt.submit` / exact-turn `$.turn.abort` interfaces. It is not
bundled in the observation plugin, registered, polled or loaded by Host. Tests
use fake API objects only. Write-ahead UNKNOWN records, request fingerprints,
concurrent dedupe and pending-approval fences are checked. ACCEPTED there is
native-protocol acceptance, **not Domain SENT**, task completion or real provider
proof. Do not enable writes just by flipping a constant.

Quota-free observation can be validated with natural replies. Real write acceptance
separately requires owner authorization to spend quota: exact disposable Desktop session/root; one reviewed prompt;
independent same-session receipt/full terminal answer; interruption and restart
without duplicate submission. Preserve current tasks and model settings. Only
after transport/receipt integration is proven may production control be enabled.
This limitation follows the owner's no-send instruction, not an SDK claim that
Desktop control is impossible.

## Persistence and verification

One feature migration backs up SQLite, extends only endpoints/handoff provider
constraints, preserves exact rows/indexes/cross-table triggers and validates FKs.
Adapter credentials/session projection/bounded event journal stay in that same
database. Provider runs/project links are not advertised as Claude-capable.
Failure rolls back and restores foreign-key enforcement; historical SENDING is
retained and never replayed. Migration was exercised on disposable fixtures only.

Offline test evidence is recorded in AI/TASKS.md and AI/DEVLOG.md. Automated
fixtures, TypeScript/build and fictional browser layout are engineering evidence,
not USER_UAT_PASS or native Claude acceptance. No app installation/release is
implied by source edits.

Official sources checked2026-10-12:

- [Desktop / shared configuration](https://code.claude.com/docs/en/desktop)
- [Mods overview / Desktop availability](https://code.claude.com/docs/en/plugins/mods/overview)
- [Mods reference / native event and API contracts](https://code.claude.com/docs/en/plugins/mods/reference)
- [Mods API](https://code.claude.com/docs/en/plugins/mods/api)
- [Plugin manifest / sensitive config](https://code.claude.com/docs/en/plugins/manifest-reference)
- [Official published type declarations](https://github.com/anthropics/claude-code/blob/main/mods/types/claude-code.d.ts)

## Native no-session compatibility gate

Engine2.1.295 native test kit caught an asynchronous clock mismatch that synchronous Node fixtures missed. Await $.clock.now before serializing completedAt; native VM test verifies numeric time and full final bytes. The earlier signed candidate is retired and must not be distributed. Signature acceptance does not prove callback semantics.

Run `node tools/claude-code-adapter/native-compat.mjs <Claude executable> <existing task scratch directory>` to create an isolated fake-config fixture and run only `claude plugin test`. No session, sign-in, real network, model call or real turn is created. Remove the printed task-owned fixture after preserving the minimal result. This native test is still a fixture, not live Bridge delivery acceptance.

## Setup correction32

Native31 installation preserved all existing data/processes, but unmanaged local observation setup failed before creating any credential: it passed an empty static directory into the deployment parser. Fixed32 setup reads the actual existing loopback listener address and packaged plugin path; it never reparses or writes deployment settings. A real fixture listener with ephemeral port and no index.html proves setup plus authenticated callback, missing resource/listener creates no credential, and no provider starts. Live Claude activation/full reply acceptance remains OPEN.

## Delivered32 / safe existing-session activation

Corrected32 passed source Windows38205960554 and exact public installer38207804623.
Normal native updating and genuine unmanaged-deployment observation setup are
verified: the existing listener's address is used, a limited credential is generated,
and the native plugin installs/enables with both secure options read back. Existing
history, OAuth, pairing and subscription rows remain exact before any explicit
endpoint change. This is not natural-reply acceptance; current-session activation
and a real reply at the bound Bridge remain OPEN until observed.

1. In desktop Bridge binding choose Claude Code, open connection settings and
   generate one observation configuration. Keep it local and private.
2. Add the shown packaged plugin directory as a local marketplace:
   `claude plugin marketplace add "<plugin-directory>"`.
3. Install `claude plugin install starling-agents@starling --scope user`.
   This administrative command does not start a model session.
4. Fill `hostUrl` and the sensitive `token` in the native plugin configuration
   dialog. A trusted local tool may use `plugin configure ... --values-stdin`;
   do not put the secret in command arguments, files, AI prompts or public logs.
5. In the already-existing Desktop Code conversation, run `/reload-plugins` when
   safe. Do not use `--force` or spend an uncached request just for validation.
   If warned about cost/cache or restricted policy, leave activation pending.
   Never start/resume a duplicate CLI task to work around it.
6. Select the published native session UUID + canonical root in Starling, explicitly
   save the chosen role, then verify the next naturally occurring complete answer.
   No test message is needed. Binding changes revision; old scoped event filters
   require an explicit client update and cannot be silently treated as current.

Revoke the limited connection or disable the native plugin to stop observation.
The observation plugin does not automatically bind sessions, submit prompts or
forward replies. Existing assistant delegations and subscriptions retain their
separate authorization rules; this setup does not broaden them.

## Diagnostic plugin0.1.2

Observed defect: callback/init errors were swallowed, leaving no visible failure
phase. Plugin0.1.2 records sanitized identity/API/delivery stages, HTTP status and
bounded queue counters; reports only changed failures through the native log; and
adds immediate `/starling-status` without a model/prompt/control call. Initialization
errors pass the original session through. Credential/public-callback guards and
production write-disable remain unchanged. Loader refusal precedes this command,
so an absent command requires the actual reload result/load error, not speculation.

Node10 and nativeVM2 checks pass, including fail-open identity errors, secret/raw
exception omission and stable-ID retry. These are fixtures, not the current Code
session. Do not restart/force reload or send a prompt to test activation. Keep
original binding while genuine publisher registration/full reply are unproven.

## Cross-project completion correction (source only)

Completion ingestion now uses the resident owner-wide active-workstream index,
not the selected-project UI snapshot. A regression switches to another project
and requires the exact reply observation before any explicit chat read; it fails
on the former code and passes after correction. Native setup plus callback tests2
PASS; no provider runs. Installed0.1.32 is unchanged and does not contain this
separate Host correction yet. Source publication is not desktop installation.

## Desktop directory-loaded configuration identity: observed gap

A live Desktop engine2.1.295 loads local plugin directories through Agent SDK
initialization. The same cache directory has two administrative configuration
identities: installed `starling-agents@starling` reports hostUrl/token
configured, but `claude --plugin-dir "<exact-plugin-directory>" plugin configure
starling-agents@inline --json` reports both unset. This is a verified configuration
namespace difference; fixing it still requires genuine publisher acceptance and
must not be called the proven complete root cause before that result.

An actual Desktop `/reload-plugins` local-command result was recorded, but no
publisher registration followed. `/starling-status` subsequently appeared as plain
user text with no native local-command receipt and encountered the plan limit.
Do not recommend this slash diagnostic in the current Desktop integration until
the running command registry is independently proven. Do not use a prompt or
wait for quota reset to test a command; preserve the owner's original unfinished
task. A usage-limit card does not prove which task automatic resume will retry.

The owner explicitly authorized reuse of only the existing observation credential
for the same plugin's directory identity. Automated private configuration was
refused by the tool approval system before execution, including the normal
re-attempt after that explicit grant. No credential read/mutation ran. No alternate
script, plaintext config write, credential export or approval bypass is permitted.
This is an automation-environment limitation, not a claim that the official local
client configuration operation is unsupported. The real connection remains OPEN.

Source Windows38214509328 for af12e235 PASS (frontend, Core, native and installer
build). Installed desktop remains the earlier exact signed0.1.32. The cross-project
Host correction is published source only; no replacement installer was released.

## Live publisher registration after owner-local inline configuration

The owner saved hostUrl/token under starling-agents@inline using official CLI stdin locally; no secret was submitted to the assistant. The Host now records the exact original session/root, engine2.1.295 and a continuously refreshed publisher lease. This is genuine callback registration, beyond installation or fixture proof. No complete natural reply is recorded yet. Numeric binding remainsrev1 with its former Codex sides and8ACTIVE event subscriptions unchanged; native selection/save and natural reply acceptance remain pending. Rebinding changes revision, so old event filters need an explicit client update. No agent prompt, model request, engine restart or auto-resume modification occurred.

## Selected files and completion notices

Phone and desktop owners can attach selected images/files to an existing Claude Code conversation. Up to four files, 10 MiB each and 40 MiB combined. Images are read through verified local references using the conversation's existing file permissions. Bridge/MCP file writes remain unavailable.

Plugin0.1.11 supports128 simultaneous exact-turn completion waits; settled history no longer blocks future notices. Unknown delivery is never retried. Update the installed plugin and reload only while the conversation is idle; application installation alone does not update a running plugin. Authenticated heartbeat diagnostics report the loaded version when available.

For an existing official directory installation, refresh only the Starling marketplace and update its plugin:

```powershell
claude plugin marketplace update starling
claude plugin update starling-agents@starling --scope user
```

Then use Claude Code’s official `/reload-plugins` when the conversation is idle. Never stop a running task merely to update a plugin. The CLI cache version does not prove an already-open session adopted it.

Plugin 0.1.26 keeps observation delivery independent of a queued native prompt's
completion. The bounded queue (64 content events / 4 MB, plus one coalesced
heartbeat) reports `AGBRIO_ADAPTER_QUEUE_FULL` and `droppedEvents` instead of
permanently stopping the publisher. Already admitted event identities remain
queued and retry on subsequent activity; excess new observation events are
rejected visibly. This does not discard Host task notices or resend prompts.
For an affected 0.1.25 session, update the plugin using the official command
above, then reload in the original session and verify `/starling-status` reports
0.1.26 and advancing delivery counters. Verify a fresh Host session lease;
installation alone is not recovery. Host BACKLOG notices remain available for
read-only review, and UNKNOWN native attempts are never automatically replayed.


## 持续接收 Codex 任务提醒

加载 Starling 插件0.1.15后，管理助手可对已经明确委托的 Codex 原生目标使用 `codex_wait` 的 `followGoal: true`。新问题单独提醒，目标最终完成或受阻另行提醒，中间普通进度不打扰。订阅由电脑Host持久保存，重载插件后继续核对，不必每轮重新注册。目标发生替换时只提醒原订阅范围已变，不自动跟随新目标。

MCP连接可读写获授权的Codex对话，但不等于Claude原生通知组件已加载。更新后打开原管理会话；会话仍使用旧插件时，待空闲执行 `/reload-plugins`。重载不等于安装，首次使用请在应用内完成「安装并连接 Claude 完整功能」。原生会话和电脑都需在线；提示已待发不代表实际送达或助手已处理。UNKNOWN不自动重试，只有对应原生用户行回执证明送达。原生提问的回答、任务控制和其他写权限仍受原有授权约束。


## 资源告警过期保护

插件0.1.17对自身持久资源记录做2分钟采样期限校验，包括原生提示真正进入处理前的门。过期只回报失效，不重发；未知的历史发送保留原回执边界。该门不阻止用户直接输入、手机用户回复或Codex任务通知。管理装后查看 Diagnostics 的在线心跳版本，等待会话自动加载新版；不要要求用户逐个会话执行 reload。已在线连接可能被复用，点击连接不等于升级了插件缓存；使用Claude插件管理的更新操作或官方 `claude plugin update starling-agents@starling --scope user`。

## 2026-11-26 owner default: queue all new Claude messages
Owner 2026-12-23 supersedes the old QUEUE default: ordinary Claude messages use AUTO (idle SEND, busy native STEER). Only explicitly requested QUEUE waits for idle. Preserve original reviewed payloads and UNKNOWN identities.

## 原生管理会话离线与待送达提示

Claude 通知接收依赖原管理会话中运行的插件和有效心跳租约，独立于 MCP 授权。
未打开原会话时，Desktop 可能没有该会话的活动插件；Host 无法把持久排队等同于
原生送达，更不能证明模型开始处理。管理区显示接收在线状态、等待送达和 UNKNOWN
数量。接收离线且完成通知积压至少一分钟时，Host 会发一次本地桌面提醒；无需开启
巡检，不调用 Claude API，不自行打开/聚焦原生窗口。操作系统可能屏蔽桌面提醒，
管理区状态仍可查看。恢复方式是在 Claude Desktop 打开原管理对话，核对插件心跳。
Host 保留原通知身份；UNKNOWN 不因重连、提示或刷新自动重发。此提示和告警不代表
Claude Desktop 的后台会话保活问题已解决。

## 0.1.30 原会话恢复

在本机所有者 CLI 执行 `ConnectClaudePlugin` 并检查插件更新到 0.1.30。升级时已指定 `-ConnectClaudePlugin` 的，先核对该次结果，不重复调用。
待原会话空闲，在该会话执行 `/reload-plugins`。如果重载没有触发会话开始事件，
在同一原生会话输入一句话，主回合开始或结束都能补建身份。只有回合结束时，
缺少匹配开轮证据的答复保留为待核实。子会话不能唤醒主会话。每个插件实例只建
一组定时器。已停止实例等同一原生会话重新活动才恢复。

`Diagnostics` 的 `claude.connectionState` 和 `latestExpiresAt` 描述 Host 的授权。
`ReadConversation` 的 `inputReady` 和 `inputBlocker` 描述这条对话。
授权有效时，短暂断线由心跳恢复。若 Host 明确拒收心跳并报告缺少注册，
插件最多补注册两次，直到心跳成功才重置次数。授权过期必须由所有者重新连接。
手机和桌面的对话框会显示原因。已续权仍使用旧授权的实例需要重载。
检查原会话的心跳时间重新推进、`inputReady=true`，并确认已加载版本。
安装、重载和续权都不重发业务消息，UNKNOWN 保留原回执等待核对。

Direct input policy (owner 2026-12-23): use a complete verified local native ID; watching, manager membership and Bridges are not prerequisites. Claude AUTO sends when idle and steers while RUNNING; only explicit QUEUE waits for idle. Native approval/plugin readiness and UNKNOWN non-replay checks remain.
