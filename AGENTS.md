# Manager follow-up 2026-12-07: Kimodo long-turn export omission, source only

Fix the source reader's 8 MiB cutoff for watched running/action-required Codex rounds:
use their persisted state as a read-budget hint only, still prove activity from
exact native lifecycle events. A stale running snapshot plus terminal must not
be exported as active. Historical inactive sources retain the bounded scan.
No new package, installer, production update, replay or continuation is requested.
Kimodo was already restored by management. Explain captureUnconfirmedCount as
unverified sources, not the number of active conversations or pending resumes.

# Owner/manager final scope 2026-12-07: export file only during update

Package rc.232; manager installs. Reuse the finite read-only script to export
running Codex AND AGY conversation IDs and observed turnIds to one D-drive JSON
file before Stop; print the list and return file/list in the installation result.
Export failure is a warning, never an installation blocker. No session mutex,
WatchStatus dependency, extra retries, residents, idle waits, backups, automatic
post-update comparison or continuation. Management compares/restores manually.
AGY IDs use the persisted ACP observation token, not an invented native turn UUID.
The final instruction supersedes the cancellation and earlier comparison scope.

# Owner/manager cancellation 2026-12-07: stop rc.232 capture work

Stop the pre-Stop capture task. Do not package, install or publish rc.232.
Recording active IDs, comparing after update and manual continuation belong to
management's own update operation. Current production rc.231 remains unchanged.
The rc.230/231 interruption list need not be repaired; it may be retained or
removed during another authorized fix if quiet and error-free. Current uncommitted
rc.232 reader/updater edits are cancelled local WIP, not release authorization.

# Owner/manager correction 2026-12-07: pre-Stop capture must also bypass Host lock

Package rc.232; manager installs. Pre-Stop reads registered Codex native lifecycle
metadata once through the existing bundled Node runtime, not the busy Host
session or WatchStatus RPC. Pin the small finite reader and runtime bytes; no
new resident, retry layer, idle gate, backup, saved task ledger or continuation.
Current rc.231 must work as the source Host for this update. Compare the exact
captured IDs/turnIds once afterward using the existing lock-free comparison.
Prove capture against the actual old Host while its WatchStatus is BUSY. Preserve
UNKNOWN; already manually resumed production lines receive no duplicate messages.

# Manager/owner correction 2026-12-07: minimal interruption comparison

Package rc.231; manager installs. Remember active IDs and turnIds once in memory
before Stop, then compare those exact native rollout terminals once after update.
No post-update WatchStatus dependency, new retry layers, admission, backups,
ledgers, background worker or task continuation. Session BUSY must not suppress
this lock-independent comparison. The four rc.230 interruptions were already
resumed by management; do not resend to them. Copy the actual handoff to Root.

# Manager follow-up 2026-12-07: rc.229 installation feedback

Package rc.230; manager installs. BUSY optional status reads retry at most three
short reads and must never leak exit 1 after successful installation. Capture
active turns once in memory, report exact original interrupted turns and current
active threads after installation; no idle gate, backup, ledger or task replay.
Expose MCP idle-only continuation using explicit SEND_CHAT, never AUTO-to-STEER.
Optional question dismissal is explicit, revision-bound, local and sends no answer.
Keep compact WATCHES and AGY activity projections. Copy actual handoff to Root.

# Owner correction 2026-12-07: transparent maintenance, preserve Defender

Defender flagged the temporary inline PowerShell recovery command as ClickFix;
the exact rule is unconfirmed. Do not rerun it, encode/rename/split it to evade
inspection, restore the detection, disable protection or add exclusions. Routine
recovery uses existing native service APIs only. Explicit setup uses plain -File,
normal Windows UAC/execution policy and verified bundled helper bytes. Remove
encoded bootstrap and policy overrides from these setup/storage launch paths.
Package rc.229 including rc.228 repairs; manager installs. Current bridge recovered
without a rerun of the blocked command. Logging was explicitly approved and the
service arguments are configured for next start; no healthy restart for logging.

# Owner restoration scope 2026-12-07: confirmed HTTP2 false readiness

The ongoing owner instruction to restore the failed bridge includes the observed
false-ready case: public exact Cloudflare 1033, healthy exact local Host, same
connector claiming ready while HTTP2 frame readers are stuck; one exact service
reconnect restored public 200 without changing proxy/network settings. rc.228
adds this failure mode to the existing 120-second/fresh-check/PID/cooldown/rate
limits. Public healthy, generic 502/network errors or missing identity never stop
a running service. Reuse the same worker; no new daemon, polling frequency,
backup or automatic conversation replay. Include the rc.227 post-install repairs.
Manager installs. Service log configuration still requires actual owner approval.

# Manager follow-up 2026-12-07: rc.226 post-install repairs

Package rc.227, manager installs. Close the exact already-answered optional Root
card locally, never resend its answer. Distinguish another manager's SEND from
Host automatic replay. Add one optional post-install in-memory active-list read,
not admission, pre/post snapshots, persistence, backup or automatic continuation.
WATCHES must be compact, paginated and show AGY activity without starting ACP.
Continue read-only tunnel diagnosis; do not change Windows/network settings or
restart Host/providers. Production business messages are not test fixtures.

# Owner authorization 2026-12-07: publish rc.226 and generic web setup

Finish the eight-item maintenance and add generic web AI custom-MCP setup in the
existing MCP & CLI dialog. Publish the updated open-source Windows package.
Public source must exclude local incident/native-ID records and credentials.
Manager still owns production installation. Owner also requests immediate tunnel
restoration; only the verified failed Cloudflared service may reconnect, never
Host/providers or unrelated processes. Original READY action stays unexecuted.

# Owner/manager 2026-12-07: eight-item outage follow-up

Finish rc.226: optional questions do not block FIFO; failed native terminal turns
release accepted queues; add exact local answer/dismiss and delivery-notice CLI;
fresh idle send anchors, UTF-8 output and verified live snapshot publication.
Reuse existing queue/notice workers, keep blocking approvals, active/retrying
turns, FIFO and UNKNOWN protections. No Host/provider/process restart by this
maintenance. Manager installs; copy installation handoffs to Root 01a24c50 through
local CLI. Withdrawn 57cb355f and 944f942d never replay. c9cb5277 is already
ACKNOWLEDGED and its linked continuation ae4931be is SENT; do not send it again.

# Owner request 2026-12-07: restart FIFO repair

Fix accepted Codex QUEUE dispatch after reconnect without replayed terminal
notifications, and preserve ResumeInterruptedQueue errors in owner CLI. Package
rc.225 for manager installation; no Host/provider/process restarts by maintenance.
The requested reply 57cb355f is already CANCELLED and Root is running; do not
resend that withdrawn message. Preserve FIFO, original hashes and UNKNOWN fences.
See docs/QUEUE_RESTART_RC225.md.

# Owner authorization 2026-12-07: restore 530 and light dead-tunnel recovery

The owner requests immediate restoration plus automatic recovery without CPU/UI
regressions. One manual restart of the exact Cloudflared service restored the
zero-connection outage; do not restart Host/providers or replay business messages.
Supplement the earlier start-only rule: healthy running tunnels must never stop.
A running tunnel may reconnect only after the same connector has explicit zero
connections plus public Cloudflare 1033 and healthy local Host for 120 seconds;
freshly recheck all facts and service PID before Stop. Keep 10-minute cooldown,
max two attempts/hour, bounded waits, existing 15-second loop, no new daemon,
history scan, credentials/routes or Windows settings changes. Package rc.224;
the manager owns installation using the existing direct Force/no-backup flow.

# Owner/manager authorization 2026-12-07: performance repair, manager installs

Fix UI blocking/history reads and unnecessary queue scans, then package rc.223.
Do not install or restart the production Host/providers from maintenance. Give the
manager one direct Force command; no idle admission, preflight busy/UNKNOWN gate,
profile backup or automatic task continuation. Preserve request/turn identities,
FIFO and UNKNOWN protection. Do not publish this candidate without authorization.

# Owner authorization 2026-12-06: rc.222 tunnel and MCP metadata repair

Code and signed package only: do not install, restart any Host/provider or change
Windows service settings. Tunnel recovery must never stop a running service.
Refresh hosted Apps metadata on the exact original backend at an authorized
turn boundary; never open a replacement backend or replay a business message.
Keep the signed rc.221 installer/source for explicit owner rollback. No public
release is authorized by this repair task. Owner chooses installation time.

# Owner decision 2026-12-06: free hosted access

Hosted connections use the author's server for free, with no activation code,
trial expiry, renewal or payment UI. Preserve tenant/device isolation, phone
pairing, OAuth grants and existing UNKNOWN protection. Do not restore billing
features without an explicit owner request. Owner authorized publishing the
current open-source Windows release directly with essential build/package checks.

# Owner decision 2026-12-04: native iOS cancelled; mobile uses PWA

The owner cancelled the entire native iOS client and requested retirement of all
its packages/versions. Do not resume UIKit/IPA development, native-app notification
handoff, APNs or AltStore/SideStore distribution from the superseded briefs.
The existing complete PWA and Web Push are the mobile product. Preserve its
subscriptions, authentication, conversations and controls. Keep independently
useful desktop fixes; do not roll back the repository wholesale.
See docs/IOS_NATIVE_RETIRED.md for the local retirement and device boundary.

# Local update preparation is mandatory

Owner final decision 2026-12-05: manual direct updates do not wait for turns,
do not back up installation/profile, and do not snapshot or automatically resume
tasks. Keep exact package/hash/version, one Start and readiness reconciliation.
Explicit manual Force may close only the verified installed Host PID when its
old busy guard refuses exit. Never kill another app or a process tree.
INTERRUPTED is terminal for already accepted FIFO entries; no owner review is
required. Manual Continue uses the same native conversation and send path.
Claude never-attempted QUEUE expires after 30 minutes; SENDING/UNKNOWN never
expire or replay. Chain autosync INTERRUPTED performs no operation; PM_REQUIRED
and ROOT_REQUIRED do not send management messages.

Owner override 2026-12-05: manual Update-Agbrio -Force skips idle/UNKNOWN/watch
admission and waiting. Owner supersedes the manager's zero-busy installation gate;
do not add new recording or inspection flows. Keep package integrity,
exact Host identity and one-Start readiness reconciliation. Never replay tasks.

Historical policy, superseded by the owner final decision above:
Owner correction 2026-12-05 after rc.210 interrupted five native Codex turns:
updates must wait for an idle window. Busy/uncertain native work cannot be
overridden by the former desktop force-confirmation path. Pin the original Host,
list blockers before Stop, preserve pre/post task observations, and use the
atomic shutdown guard where supported. Legacy Hosts need the owner's explicit
idle-window confirmation and conservative preflight, not a fictitious native
guard. Owner/manager supplement 2026-12-05 permits a verified independent local install
without another confirmation only when fresh read-only preflight proves zero
running and zero uncertain turns. Otherwise defer; never stop execution lines.
Read back original native turns after installation for interruptions. INTERRUPTED does not silently resume
old FIFO entries: review their original identities/content and use owner release
or cancellation; never clear UNKNOWN. See docs/UPGRADE_INTERRUPTION.md.

Owner correction 2026-12-05: build targets must not accumulate on D. Once the
round's tests, signed package, packaged-native proof and retained installer
handoff are verified, exact-move disposable Cargo targets/intermediates into the
manager-designated _trash during that same round. Do not retain an entire target
as a reproduction dependency: source, verified packages and small evidence suffice.
First confirm no process/build uses that exact target. Preserve the installed
Host/resources, current and pending installers, pinned wrappers, native hash
proofs, update backups and signing material. Never stop a process to clean,
move cache to E, or claim a same-volume Move released space. Manager performs
permanent disposal of the designated _trash.

Owner decision 2026-12-02: implement the independent AGY MCP OAuth broker and
finish code, fixtures and pinned package before requesting first OAuth consent.
This supersedes native HTTP-only forwarding for the owner-activated, hash-pinned
Agbrio stdio bridge only. No extraction of native AGY credentials, scope increase,
hidden session migration, refresh-token replay or uncertain tool replay is allowed.
Broker files and versioned executables live under the D storage root and survive
Host updates. Existing running native sessions remain untouched until a safe idle
boundary; consent is still a real owner action and may not be self-approved.

Before packaging or handing over any Windows update command, read
[docs/WINDOWS_LOCAL_UPDATE.md](docs/WINDOWS_LOCAL_UPDATE.md) and follow its
executable gates. Generate scripts from maintained sources, pin exact bytes,
run affected regressions and full ValidateOnly, and keep installation and
readiness as separate durable stages. Never retry an uncertain Start write.

# Owner supplement 2026-12-02: default AGY orchestrator

For new AGY tasks without an explicit model choice, follow native CLI settings:
model gemini-pro-orchestrator-neon; orchestrator.planner gemini-4-neon-high;
orchestrator.executor gemini-4-hydrogen-high. Existing sessions retain their
verified model unless owner explicitly requests a change; do not interrupt them.
Do not confuse this model orchestration with permission mode or native STEER.
Manager-facing MCP model discovery and owner CLI ConversationOptions must expose
this default and the explicit override: judgment-only work may select ordinary
Neon High without orchestration; multi-stage planning/execution may use the
orchestrator. Omission means the owner default, never a mandatory mode.

# Owner supplement 2026-12-02: keep Agbrio-owned bytes off C

Owner: "之前有在C盘写入什么吗 有的话也清理掉 agbrio全部默认不写C盘".
Default storage is D:/apps/AgbrioData/<current Windows SID>: runtime data,
WebView, logs, caches, update backups and installer/child-process temporary files.
Do not globally redirect LOCALAPPDATA, USERPROFILE or other native providers'
authentication homes. Preserve legacy absolute references through exact junctions
whose payload is on D; never rewrite message/receipt/OAuth/UNKNOWN records for a
filesystem migration. Existing active data moves only with Host and its WebView
closed by the independent pinned owner updater. Verify copied bytes before the
path switch, retain originals via exact Move, and check per-volume capacity
before requesting Host exit. Historical C update backups were about 42.8 GB;
the current task retains them as an E:/AgbrioBackups/geo recovery archive rather
than dropping unique recovery copies. Public release remains separately gated.

# Owner supplement 2026-12-01: Claude journal maintenance

Owner requires Claude event journal cleanup at most once per 24 hours, outside
event acceptance. Persist the daily claim across restarts; keep indexed bounded
batches, yield the database to active work, and preserve native replay fences.
For rc.186 the owner requests a pinned independent PowerShell update command;
do not stop the live Host while preparing it.

# Owner supplement 2026-12-01: automatic local update handoff

Correction after the first automatic attempt: the Codex tool worker is a child
of Agbrio, so an in-app updater can be terminated by its own Host shutdown.
For the current rc.185 update the owner explicitly chose an independent manual
PowerShell command. Do not launch another shutdown from this agent. Future
automatic updates require an independently desktop-owned updater, an early
durable log and verified post-update continuation outside the old Host's process
tree. The manual wrapper rejects Agbrio ancestry before requesting shutdown.

Owner now authorizes the development agent to perform a verified local update
after finishing the requested fixes, without asking for another update command.
This supersedes the default owner-run timing requirement below for future local
updates. Use the same signed, version-pinned installer and exact-instance CLI;
do not force-kill native agents or bypass receipts. Before shutdown, retain a
checkpoint of every currently executing watched conversation: exact provider,
native ID, cwd, generation, current native turn/reply, observation time and live
read evidence. Cached RUNNING alone is not a live execution checkpoint.

After readiness, compare each original conversation. Leave still-running and
successfully completed originals alone. For an independently confirmed original
interruption, owner authorizes one new literal `继续` to that exact conversation
through the normal reviewed/idempotent send path (Claude always QUEUE). Retain
one request/action/receipt identity per checkpoint target; never retry UNKNOWN,
clear its fence, resend the old business prompt, clone, change membership, resume
an explicitly paused watch or answer permissions. Record blocked/uncertain cases
instead of pretending every native task resumed. Retain the signed wrapper,
checkpoint, comparison, continuation receipts and latest recovery backup.

After successful installation/readback, move exact obsolete installer packages
and task-created disposable build artifacts into the designated global _trash;
preserve the installed resources, latest recovery backup, signing material,
source, evidence and others' active build dependencies. Same-volume moves do not
free disk space. Public publishing still requires its own authorization.

# Owner supplement 2026-11-30: recover reclaimed Claude managers

Owner explicitly allows bringing the exact existing Claude Desktop management
conversation to the foreground when pending native task notices cannot reach it
because Desktop governor eviction disposed its engine. Owner-only opt-in,
current-seat/native UUID/canonical-root checks, exact local ID, durable offline-
epoch claim and cooldown are required. Never use `last`, import/resume copies,
patch the governor, manufacture a task, override a manual stop or reinterpret an
open request as a delivered notice. Existing UNKNOWN/nonce/native receipt
protections remain unchanged. Deployment uses the deferred owner-run updater.

# Owner supplement 2026-11-30: AGY managers

Owner supplement 2026-12-01: Antigravity managers must support the same owner
IMPORTANT upward reporting rule as Codex. Classify the exact ACP prompt's public
assistant answer only after its original SENT receipt; never thoughts, previews,
another turn, or user instructions. Keep questions/failures/UNKNOWN visible and
retire equivalent legacy full-result subscriptions without replaying attempts.
Pausing a watch is not stopping the native agent: present live prompt state
separately and never automatically re-enable an explicitly paused watch.

Owner permits exact native ANTIGRAVITY conversations as management-area managers,
fixed metadata notifications through their guarded native ACP queue, and opted-in
idle patrol wakes under the same stop, hourly, topology and UNKNOWN guards as Codex.
Do not message Claude or call Claude APIs during this acceptance. Appointment and
member transfer remain owner CLI/desktop actions; MCP grants cannot self-appoint.
Forward only the owner's enabled native Agbrio MCP configuration into ACP, using
native OAuth without extracting credentials. Preserve active sessions; installation
is deferred to the owner's pinned update command.

﻿# 2026-11-04 — Owner-selected management areas (Windows task)

Owner requests multiple management areas, Claude Code or Codex managers, one area per executor, and owner UI appointment/atomic transfer without manual subscription churn. This authorizes fixed task metadata notifications to the exact selected manager through the existing Claude plugin or guarded Codex writer; it does not authorize arbitrary result/body relays, business prompt replay, native task interruption, account changes or permission expansion. Preserve original Pi parents and native identities. Owner desktop/PWA operations are revision-bound and idempotent; MCP may read the associations but cannot appoint itself or edit them. Assignment is not authenticated native MCP caller attestation. Keep UNKNOWN native attempts fenced; only an atomically journalled never-admitted metadata intent may continue under the same request ID, with the current route rechecked inside the physical writer claim. Follow the owner’s current release instruction; preserve the unrelated Mac work.

Owner subsequently selected fixed metadata at the next original Claude main-session text tool-result append while busy, with idle plugin prompts as fallback. Preserve all original tool bytes and fields, native denials, other plugins, descendants and stopped-session behavior. Append only Host-authenticated fixed task notices, not business results or owner decisions. Claim/nonce/native-row receipts fence both paths; an ambiguous append is never resent. This exception does not allow arbitrary tool-result rewriting, asUser, model helpers or permission changes.

# Agbrio source development

Owner brief 2026-11-29 permits owner-configured upward metadata reports between
management-area seats. Codex sources may notify the current receiving manager of
questions, failures/unknown states and final answers whose first line starts
with `【找总管理】`; ordinary successful turns stay quiet in IMPORTANT mode.
Preserve reviewed direct messages, exact native identities, UNKNOWN receipts,
deduplication and cycle prevention. This does not authorize reply-body relays,
assistant-controlled appointments or live maintenance. Configuration is shared
by owner CLI, desktop and paired PWA and survives manager handover.

Owner brief 2026-11-29 permits an explicitly owner-configured Host-local idle
patrol to send the fixed wake instruction in docs/PATROL.md to its exact Codex
zone manager. This is a separate owner opt-in, not permission for result relays
or other autonomous senders. Patrol must never message a Claude conversation
or call Claude APIs. Keep stop markers, durable once-per-idle intent, hourly
limits, native idle/writer checks and UNKNOWN non-replay protection. Prepare
local update/configuration for the owner to run; do not maintain the live Host.

Owner supplement 2026-11-30 permits a fixed member-ID/blocker-kind suffix on
the existing idle wake when only members have pending requests or receipts.
Root's own pending request or UNKNOWN still prevents its wake. Summaries stay
in owner status/toasts, never in the wake prompt. Never-attempted managed
backlog may resume under its original notice identity after source/route
verification; UNKNOWN and native stopped-session behavior remain fenced.

Owner correction 2026-11-27: preserve the conversation list's execution-first
groups and separator. Fix provider message timestamps within those groups;
a sorting bug does not authorize removing the established grouping behavior.

Owner decision 2026-11-22: every active INSTANCE assistant connection may create
and manage Pi conversations inside existing owner-authorized workspaces. Do not
pin Pi access to an old Claude connection. Keep grant revocation/expiry, reviewed
actions, task directory ceilings and UNKNOWN receipts enforced. Existing local
profiles can receive an additive grant-list repair without changing scope/task
generations or restarting Host; use the retained owner-only repair CLI below.

## Local package updates (owner decision, 2026-11-20)

Prepare the new local installer and verify its version, updater signature and exact installer/native hashes before asking the owner to run anything. The pinned native hash must identify the executable inside the NSIS installer, not the unbundled compiler output. Tauri changes its unique bundle marker from UNK to NSS; verify every other byte and derive or extract the packaged executable before pinning the hash. For local updates, provide one ready-to-run PowerShell 7 command invoking a retained, version-pinned wrapper around `tools/agbrio-control/update-local.ps1`. The owner chooses when to execute it; do not quit, install or restart the live app while preparing the handoff. Publish only if separately requested.

The command verifies the package, discovers the current Host at execution time, exits it through the current-user CLI with its exact instance ID, waits for all exact installed-image processes to exit, backs up the installation and profile, installs silently into the same directory, verifies native bytes/version, starts via the CLI's independent desktop launch and checks live readiness. A running newer version, checksum mismatch, uncertain shutdown or remaining process blocks installation. Never force-kill agents, bypass write fences or automatically replay interrupted tasks. Preserve user data, pairing and configuration. State that Host restart can interrupt tasks and that stored conversation state does not prove model execution resumes.

Keep the installer, pinned command/wrapper, hashes and necessary source until the owner completes the update; clean disposable build caches. Document whether the package is merely prepared or actually installed. Future local updates use this deferred owner-run workflow by default unless the owner explicitly requests immediate installation.

Read README.md and docs/SETUP.md before setup. Windows + Codex + PWA is the current alpha scope; Mac and other agent adapters are not accepted runtime targets yet.

- Prefer a documented MCP or CLI operation in every Agbrio workflow, including product entry points, documentation, prompts sent to assistants, engineering tasks, diagnostics and acceptance. Discover MCP capabilities for delegated operations; use the current-user CLI for local owner operations. Add missing authorized script coverage through the shared application action before treating visual automation as the normal route. Keep the desktop/PWA as a human interface and preserve the existing authority, review, exact-identity and receipt boundaries on every surface.
- Preserve user's live desktop/agent processes, data and paired devices. Never force-quit agents or install/start a second Codex Desktop.
- Route by exact native thread/conversation IDs. Titles and screenshots are presentation, not routing authority.
- Keep provider details inside adapters. Core remains independent of desktop/DOM/HTTP transport payloads.
- Manual handoffs require visible content/destination confirmation. Optional assistant MCP delegation requires an explicit revocable owner connection; new connections use conversation review, while legacy brief-rule grants remain unchanged; unresolved decisions require an owner answer. Never grant an executing agent authority to approve its own outcome or allow implicit autonomous relay loops.
- Failed/ambiguous sends are UNKNOWN; do not blindly retry or mint another request identity.
- Mobile listener is loopback-only. HTTPS entrances preserve exact Host/Origin and paired-device authentication. Optional Cloudflare Access does not replace device authorization for generic providers.
- Never commit credentials, private keys, personal conversations, runtime/profile data or attachments. Test artifacts remain ignored.
- Validate affected tests and real paths where feasible. Unit/browser/screenshot checks are not physical-device acceptance. Report unavailable platforms and account/security steps honestly.

- Claude Code observation routes by native session UUID + canonical local root, fresh publisher lease and exact turn. Owner decision 2026-11-20 permits reviewed INSTANCE assistant text SEND_CHAT into an existing Claude session through its authenticated native plugin, with separate durable assistant provenance, revocation checked at physical offer and independent stored-row receipt. AUTO/SEND requires idle and input readiness; QUEUE is explicit. Reuse existing management areas and grants; no new per-executor scope, real business dispatch/configuration or autonomous relay loop is authorized by this development request. Other Claude adapter writes remain closed; authenticated owner manual text replies use a durable command and independent stored-row receipt; never submit test prompts without owner quota permission. Follow docs/CLAUDE_CODE.md.

Owner decision 2026-11-25: reviewed INSTANCE assistants may explicitly attach
conversations created by their same active grant using ENABLE_WATCH.management
with exact zone/revision/manager/generation. This is an explicit association,
not native caller attestation or implicit creator-zone inference. No transfers,
manager appointments, cross-grant creations or scope changes through that path.
AGY terminal metadata uses existing deduplicated TURN_RESULT notice receipts;
UNKNOWN never proves completion and never triggers a duplicate notification.

Owner decision 2026-11-26: all new ordinary messages to Claude default to QUEUE, including desktop/PWA and reviewed MCP/CLI sends. Normalize new delegated payloads before review; preserve existing request payloads/receipts. Wait for the original turn without interrupt/steer; retain permission, generation, grant and UNKNOWN fences. No live Host/plugin maintenance is authorized by this policy change.

# Owner request 2026-12-03: notifications wait; autonomous local update

The owner authorized this maintenance request and an autonomous verified local
update, followed by a completion report to claude_code:7fe551d9-650a-4821-8411-75b162997e19.
Automatic execution-line metadata must wait while a Codex manager is running;
never use STEER for that path. Human/reviewed correction STEER is unchanged.
Member notification policy is owner-configured ALL/IMPORTANT/OFF. Important
final-result markers are metadata classification, not dispatch authority.
Claude QUEUE may journal an independent, bounded intent behind a prior uncertain
send in the same exact target generation. UNKNOWN still unconditionally fences
physical offers. Cross-generation uncertainty, native approvals, revocation,
FIFO and immutable original attempts remain protected; never replay old failures.
Use the current-user desktop Explorer to own a pinned updater outside this Host's
job. Checkpoint active exact conversations first; compare after readiness and
leave unknown or permission-blocked originals untouched. Send only the actual
requested completion report, never test messages to real user conversations.

## Owner dispatch 2026-12-05: production monitoring

The exact owner-configured production-monitor roster may notify its appointed
Root once per stalled native round and escalate once to the appointed Claude
manager after confirmed native delivery plus 30 minutes of continued inactivity.
This narrow escalation and the requested maintenance completion report to
claude_code:7a19f0c7-6347-43b7-a372-2c42af58f733 are authorized; Claude polling is not.
Use QUEUE, durable claims and UNKNOWN non-replay protection. The original board
launcher may recover a missing chain only through ChainOnly; never stop/restart
the board or an execution line. Review continuation is a separate default-off
member CAS policy; the initial owner opt-ins are G3 and AI V2 only. Retain the
independent pinned owner-run update workflow while preparing this task.
