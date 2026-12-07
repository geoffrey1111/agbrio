# rc.227 post-install follow-up (included in rc.228)

Tunnel findings below precede the 19:21 captured recurrence; see TUNNEL_FALSE_READY_RC228.md for the later confirmed false-readiness case.

1. The exact optional Root question was locally closed using the already-installed
   CloseConversationQuestion endpoint; no answer or conversation was sent.
   Native responseSent remains false because the answer used an ordinary SEND.
   New read_chat/ReadConversation separates local closures into closedAsyncQuestions
   instead of presenting them as pending. Blocking cards cannot be dismissed.
2. Native 01a24a96 was started by another manager's reviewed SEND action
   62289288-784b-45e0-9b55-e26d4b06af24, request
   70226b52-resume-01a24a96-grounding-1207b, at 19:00:23 SGT. General manager's
   gm-rc226-cont-4a96 arrived at 19:00:42 as STEER on that exact new turn.
   This is not automatic replay by the updater. Existing queued intents or enabled
   autoContinue can still start a turn after startup. The installer now reads the
   in-memory active set once after Start and prints runningConversations; it does
   not wait, persist snapshots, resume or send anything. The list is point-in-time;
   WatchStatus can recheck before a manual Continue. A busy read cannot fail install.
3. WATCHES uses a compact page: threadId/label/enabled/state/turnId/lastTurnResult/
   checkedAt, no full runtime catalog, Pi overview or history. Default 32/max50,
   20KB row budget, nextOffset/hasMore. state is top-level, not snapshot.state.
   AGY uses only the existing ACP sessions/permissions; it never starts a client.
   An old RUNNING with no observable ACP client is UNKNOWN, not falsely idle.
   Last terminal result is null if unavailable in the retained current snapshot.
4. Current cloudflared is 2026.8.2 over HTTP2. Repeated /ready zero/public1033
   outages are followed by graceful recovery, not a Windows crash. Windows TCP/IP
   event 4231 at 16:06:02 reports ephemeral-port exhaustion; current edge sockets
   route through the 198.18 TUN network. These are relevant leads, not proof of the
   later three connection losses. No transport-level log was retained before
   recovery; current metrics show 2 connections and 0 request errors after restart.
   The local proxy control pipe could not be read within its timeout; do not infer
   a matching route/node from IPs alone. No system, proxy or service settings changed.

Official Cloudflare issue 1772 reports silently dead HTTP2 sockets, but its
readiness stays 200/four connections. Our zero-connection incident differs, so
that report is not evidence of the same cause:
https://github.com/cloudflare/cloudflared/issues/1772

Cloudflare documents stderr-only default logs and bounded native --log-directory
rotation (one MB/current plus five backups):
https://developers.cloudflare.com/tunnel/observability/
The installed CLI advertises --log-directory. Owner approval is pending to enable
info-level native rotation on D at the next maintenance reconnect; no debug
headers or extra collector. Restore the previous service arguments to roll back.
Do not enable or restart the service merely because this proposal is written.

Knowledge receipt: Level 1 METHOD-VALIDATION-001; separate native answers, local
closure and actual send provenance. Project-specific fixes, no cross-project capture.

Validation: 14 focused Rust tests passed (3 compact/AGY no-start, 3 app projections,
1 closed-card separation, 6 local controls, 1 native ACP once-only queue). Owner
CLI question/UTF-8 and optional one-read installer tests passed. No production
send used as a test. Native ContinuedConversation already returns ALREADY_RUNNING
without sending when the target is active; for manual recovery use that control
instead of SEND_CHAT AUTO, whose documented Codex behavior can become STEER.
