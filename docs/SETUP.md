# Complete setup and everyday use

Open the Windows app and follow the first-run guide. Choose Codex, Claude Code, or both; the guide prepares supported connections and phone pairing. You can skip and reopen it from Settings. The sections below also explain the manual routes.

[简体中文完整教程](SETUP.zh-CN.md) · [FAQ and troubleshooting](FAQ.md) · [Home](../README.md)

## 1. Choose a version and install

Use the [latest Windows release](https://github.com/geoffrey1111/agbrio/releases/latest). The installer provides the app and generic board viewer without your private project content or accounts.

1. Use Windows x64 with your own official Microsoft Store Codex Desktop. Complete official installation/login first if needed. Agbrio does not bundle Desktop or provide an account/quota. The light connection only trusts the Store build and fails closed on any other.
2. Download the installer from the selected release. Compare `Get-FileHash -Algorithm SHA256 -LiteralPath 'full installer path'` with its `SHA256SUMS.txt`; stop on mismatch.
3. Save work. Quit Agbrio through its tray menu before updating; do not run two instances.
4. Install while retaining data, login, Bridges, drafts and pairing. Personally review Windows confirmations. The updater `.sig` is not a Windows Authenticode signature and does not promise no SmartScreen warning.
5. Open Agbrio and check Settings/About.

Closing the Agbrio window normally leaves the Host in the tray; quitting there stops it. Remote access needs the computer awake and online. Settings → Language offers English, 简体中文, 繁體中文 or system default. Desktop and phone retain their own choice; messages are not translated. Japanese/Korean currently have README introductions only.

Windows checks for updates shortly after startup and about every four hours. Settings shows a dot when a new version is available. Signed updates download in the background; choose **Settings → Version and updates** to install, or turn on automatic installation. With automatic installation enabled, close the dashboard and leave Agbrio in the tray. Agbrio backs up its data and restarts only after it can confirm task activity is idle. If it cannot verify the signature or confirm that it is safe to restart, it leaves the current app running.

## 2. How Agbrio connects to Codex

Official Codex Desktop is your existing application. Agbrio Host provides local Bridge/API/mobile service. On Windows the Host connects by itself: open Codex as you normally do, from any entry. There is nothing to prepare, no quit-and-reopen, no special shortcut and no resident background process. Settings → Codex shows the actual state.

This is an alpha compatibility integration, not an official OpenAI remote-control feature or an ordinary MCP connection. Interface changes may make it fail closed. [How the connection works and what it cannot do](CODEX_LIGHT_CONNECTION.md): changing a Goal from Agbrio, administrator launch and tasks continuing after Desktop quits are not available.

Connected Codex, paired phone and authorized assistant are three different checks.

## 3. Upgrading from a version with the shared connection

Earlier versions used a resident shared backend and Start Menu entries for it. The upgrade removes those entries. If that backend is still running, Agbrio stops it once:

- If nothing is using it, Agbrio stops it by itself.
- If a task or a Codex window is using it, Agbrio asks first, and says how many tasks would be interrupted. Interrupted tasks are not resent. Quit and reopen any Codex window that was using it. If you choose later, Agbrio cannot reach Codex until the backend stops, and the same action stays in Settings → Codex.
- An administrator backend also asks for Windows consent. If you decline, or the stop fails, the code is shown in Settings → Codex and Agbrio tries again the next time it opens.

Only processes the backend verifies as its own are stopped, never by name, and Codex Desktop itself is not one of them. Never kill all Node processes to speed this up.

Once it has stopped, Agbrio removes `%LOCALAPPDATA%\AIWorkRouter\codex-shared`, the downloaded browser and the caches inside old browser profiles. Those profiles stay, so sign-ins are kept: cookies, saved passwords and local storage are not touched.

### Bridges bound to ChatGPT

The ChatGPT browser feature was removed, along with the Router browser and its Chromium download. A Bridge with a ChatGPT end keeps its saved replies but reads and sends nothing there; rebind that end to Codex or Claude Code. Nothing is deleted, so its old data and any downloaded browser files stay under `%LOCALAPPDATA%\AIWorkRouter`. Connecting ChatGPT as an assistant through MCP is a different feature and still works.

## 4. Daily startup, reboot and official updates

| Situation | Action |
| --- | --- |
| Daily use | Open Codex your usual way. The Host must run for Bridge/mobile. |
| Reboot | Sign into the same Windows user. Do not recreate Bridges or pairing. Automatic startup is not guaranteed. |
| Official Codex update | Update through official channels. If the new version's private interface differs, sends to threads Codex holds stop rather than guess; reads continue. No guarantee for every future version. |
| A chat "opens in another app" | A task started from your phone is running on it. It opens once that task ends. |

## 5. Create a Bridge and send one handoff

1. Prepare the two actual conversations, such as project management and implementation. No billed test prompt is required for connection setup.
2. Create a Bridge and select control/execution conversations. Check title, project and identity details. Routing uses stable native IDs, not names; equal titles are not equal chats.
3. Save and inspect both sides. Cache is not proof of live connectivity. Rebinding requires another identity/direction check; do not steal another valid Bridge's endpoint.
4. Wait for a complete source reply. Choose instruction/result blocks and necessary files; not all analysis needs forwarding.
5. Edit and preview the complete outgoing text, exact destination, direction and files. Confirm send once and check its original record/receipt; no success-dismiss acknowledgement is required.
6. `SENT` confirms that handoff's delivery, not completion of the target task. Follow execution and the next complete reply.
7. Timeout or `UNKNOWN` is not proof of non-delivery. Read the same request receipt and exact target history before another action. Do not create another request to hide uncertainty or resend on duplicate notifications.

Selected Codex files are copied to the target project's `.aiwr/incoming/<handoff-id>/`, with paths/SHA-256 in the message. This is not proof that every model received a visual image input. Check supported content in the preview.

Deleting a Bridge removes local association, not native chats. A deleted Bridge still claiming a chat is a bug to report, not a reason to edit the database.

## 6. Monitor, receive notifications and answer questions

Monitoring follows a single native chat without a two-ended Bridge. Pause does not delete it; paused entries sort below active entries, with order stable during a visit. Notifications link to exact chats; historic notifications and dots are not delivery receipts.

For supported Codex question cards, choose or supplement an answer after checking the role/request. Unsupported approvals/actions stay in the native app. Goal status synchronizes the native objective and accounting; Goal, turn, pending decision and send states differ. On Windows, change a Goal in Codex itself; the light connection does not write Goals. [Goal controls](GOAL_RECOVERY.md).

An **AI assistant handled** transition label does not replace the independent receipt. An executing target can still show its previous complete reply; do not treat it as new work.

## 7. Add a phone (optional)

1. Keep Windows, Agbrio Host and required provider connections awake and online. PWA installation does not move the backend to the phone.
2. Settings → Devices: select your own HTTPS/Cloudflare/Tailscale entrance or an optional separately supplied hosted code. Self-deployment requires no code.
3. Use **Copy deployment instruction** for the provider/actual port. Verify HTTPS reaches this exact Host before saving; never expose unauthenticated chat access or share credentials.
4. Open the displayed mobile URL, generate a desktop pairing code and enter it there. Do not use someone else's installation/code.
5. On iPhone, add to Home Screen from Safari and allow notifications when supported. Other devices follow their own installation/notification controls. Pairing does not grant push permission automatically.
6. Changing HTTPS origins requires pairing and push registration at the new origin.

[Phone deployment and pairing](PHONE_SETUP.md) covers providers, TLS/Host checks, limits, renewal/revoke/replace and commands. Real Tailscale-account end-to-end acceptance is not claimed. Cached content offline is not a live status.

## 8. Connect an assistant (optional)

1. Settings → AI assistant: choose **ChatGPT / dot cloud** or **Codex local**, copy this instance's instructions and use the intended actual client.
2. Complete personal consent without publishing credentials. Rediscover tools and perform a real read-only check in that client. Desktop-ready is not remote-connected.
3. Explicitly delegate Bridges, directions, task, must-ask cases and stop conditions. Application-wide access does not delegate all projects.
4. Routine delegated handoffs keep prepare → review → send → receipt and deduplication. Conflicts, scope changes and decisions still require the owner.
5. **Events** need platform support, real subscriptions and wake acceptance. Ordinary MCP tools do not create subscriptions. Event-detail injection still has a known gap; only an explicitly preauthorized delegated-scope scan fallback may process a wake without details. Never add polling/new Bridge scope silently. [Events workflow](MCP_EVENTS_WORKFLOW.md).
6. **Daily reports** follow read-only acceptance: choose time (suggested local 22:00), timezone, destination and scope; explicitly submit. Verify real scheduling tools, update/reuse existing reports and verify the saved task. Unsupported means not enabled. OAuth consent alone does not authorize schedules. [Accounting and continuous windows](DAILY_REPORTS.md).

[Assistant walkthrough](ASSISTANT_CONNECTION_GUIDE.en.md) · [简体中文](ASSISTANT_CONNECTION_GUIDE.zh-CN.md) · [繁體中文](ASSISTANT_CONNECTION_GUIDE.zh-TW.md). Historical Events acceptance does not provision subscriptions for new users.

## 9. Claude Desktop Code (optional)

Select Claude Code in a Bridge role or watched-chat picker. First configuration uses desktop **Connect Claude Code**; mobile selects already-connected sessions. Reuse existing configuration, wait for real publisher registration and check title/root/native session ID. Configuration-saved is not session-connected.

If reload is needed, wait for the original task to finish and use built-in `/reload-plugins` in that session, without `--force` or diagnostic/test prompts. Stop on extra-cost/forced-load warnings. Only observed status/replies are shown; full pre-connection history is not promised.

Authenticated owner text replies require plugin 0.1.3 actually advertising manual-input protocol 1. Use **Reply to original chat** and verify independent stored-native-row `SENT`, not submit/HTTP success. Unknown sends do not automatically repeat. Autonomous/MCP/cross-provider Claude writes, attachments, Goal control and abort/steer remain unavailable. [Claude contract](CLAUDE_CODE.md). Installed/reloaded does not equal real-provider send acceptance.

## 10. Updates, recovery and support

Optional owner automation: [Host-local Codex idle patrol](PATROL.md) documents
`PatrolEnable`, `PatrolStatus` and `PatrolDisable`, private configuration and
receipt-safe recovery. It is disabled until explicitly configured; it never
messages Claude or calls Claude APIs.

- **Windows:** check app updates or use the latest release page. Keep data; 0.1.34 is historical.
- **Phone interface:** use About's interface-update control. Web-shell updates do not update Windows Host. Do not clear pairing/drafts to update.
- **Feedback:** include Agbrio/Codex/Windows versions, entry, connection type, failing step, exact error/time and active-work status. Redact private text, username paths, full callback URLs, tokens, codes and keys. [Report a bug](https://github.com/geoffrey1111/agbrio/issues/new?template=bug_report.yml).

Bounded Windows/package/native/live-connection checks do not certify every history, Desktop Code Mode, future update, crash case or physical-phone experience. macOS is not an accepted release target. [FAQ](FAQ.md) · [Release evidence](RELEASE_0.1.35-rc.57.md) · [Build](BUILD.md).

## Windows storage (owner policy, 2026-12-02)

Agbrio defaults to `D:/apps/AgbrioData/<Windows user SID>` for its own data,
WebView, caches, logs, updates and temporary files. `AGBRIO_STORAGE_ROOT` may
explicitly choose another absolute non-system-drive directory. The normal
Windows/provider AppData and native account homes are not globally changed.
PowerShell 7 is required for first-launch storage preparation and local updates.
Existing C profile paths become exact compatibility junctions to verified D
contents, keeping existing plugin, attachment and receipt paths valid without
changing their identities. Junctions retain only filesystem redirection metadata
on C; their file payload lives on D. Fresh default program installation is
`D:/apps/Agbrio`; registered or explicitly chosen install directories are kept.

For an existing real C profile, use the independently launched pinned updater.
It estimates backup plus migration capacity before stopping the exact Host,
backs up on D, waits for its WebView to exit, verifies the complete copied tree,
then switches legacy paths. Original trees move into the user's `_trash`;
installation temporary files use D. A partial destination or unexpected link
stops migration rather than overwriting an original. Starting the new binary
against an unmigrated real C profile fails closed. Normal startup checks only
the links; it does not re-enumerate or copy profile contents.
