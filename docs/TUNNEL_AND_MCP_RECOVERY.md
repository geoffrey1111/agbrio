# Tunnel and MCP metadata recovery — rc.224

Owner authorization 2026-12-06: code and package only. Do not install, restart a
Host/provider or change Windows service settings during this maintenance task.

The resident tunnel watchdog never sends Stop to a healthy running Cloudflared service.
rc.224 adds narrowly gated recovery for a continuously zero-connection connector;
see TUNNEL_DEAD_RECOVERY_RC224.md for the 120-second/fresh-check/rate-limit rules.
It reuses current query/start permissions, starts an already-stopped service, and
waits up to 90 seconds for an existing transition with a final status check.
Failed starts retry with 15/30/60-second backoff, not the former one-hour delay.
The current Host loop is reused. At most 16 fixed recovery phase records appear
in owner Diagnostics; no transcript, token, new daemon or scheduled task.

Native Codex backend turns queue hosted Apps tool-snapshot refresh once on the exact
original connection before their first authorized turn. Manual owner CLI:

```powershell
pwsh -NoProfile -File "D:/apps/AI Work Router/app-control/control.ps1" RefreshCodexMcpTools -SessionId <full-native-thread-id>
pwsh -NoProfile -File "D:/apps/AI Work Router/app-control/control.ps1" CodexMcpToolsStatus -SessionId <full-native-thread-id>
```

The queue creates no turn, steer or continuation message. The original authorized
turn still submits exactly once if metadata refresh fails. The native `app/installed {threadId,forceRefresh:true}` API refreshes the actual
loaded thread's hosted Apps tool snapshot before its next authorized turn; no
config file is edited. Plain config/mcpServer/reload is insufficient when the
connection configuration is unchanged, as the native negative fixture confirms. Desktop-owned/unloaded targets return OWNER_NOT_AVAILABLE
rather than creating a different process or claiming that owner was refreshed.
Only DESCRIPTION_VERIFIED proves that the returned native read_chat descriptor
contains DeliveryHelp and SendConversationFallback. A reload acknowledgement by
itself does not prove tool freshness or cure an upstream gateway/network failure.

After installation, local-backend execution threads see the refreshed description
on their next normal turn, when discovery succeeds: read-only pre-prepare failures
may use owner-local DeliveryHelp/SendConversationFallback with one stable request
identity; any attempted write or UNKNOWN must reconcile its original receipt.
This is not an automatic cross-channel sender and never replays old messages.

Metadata refresh itself interrupts no turn. Installing the package restarts Host,
which can interrupt running Codex/AGY prompts owned through it. The owner chooses
timing; the direct updater does not wait for idle, back up profiles or automatically
resume/replay tasks. Use the existing Continue control after an actual interruption.

Rollback: retain source tag v0.1.35-rc.221 and its signed installer. No schema or
Windows service configuration change is needed. The ordinary forward updater
rejects a downgrade; the retained rc.221 installer can be explicitly installed by
the owner into the same path with Host closed, without removing profile data.
Do not use the old updater wrapper as a fictitious automatic downgrade facility.

Validation: the installed native Codex executable was exercised with a synthetic
ChatGPT auth fixture, local-only hosted Apps MCP server and isolated CODEX_HOME.
The same process/thread first returned the old read_chat description, then
app/installed(forceRefresh=true,threadId) returned successfully and the native
mcpServerStatus/list readback contained both fallback names. No real account,
production thread, provider request or production process restart was used.
The corresponding generic config/mcpServer/reload negative fixture retained the
old descriptor despite acknowledging reload. Production threads remain untested
until the owner installs and their next authorized normal turn occurs.
