# Confirmed dead-tunnel recovery — rc.224

## Incident restored, Singapore time 2026-12-07

At 14:20 the installed rc.223 Host PID 73344/instance
098ad5ef-6411-462e-ab86-52e68baffca8 was healthy. Cloudflared service PID 27288
reported Running, but its loopback /ready returned HTTP 503 with readyConnections=0;
public OAuth metadata returned HTTP 530/error code 1033. The old watchdog had
repeated RUNNING_LEFT_UNCHANGED observations: start-only service recovery did not
cover a process with no live edge connections. Native HTTP2 reconnection did not
restore this outage; existing Windows events do not establish why the network
connections were lost, and no unproven caller or Cloudflare bug is asserted.

Under the owner's explicit restore request, exactly one manual restart of the
Cloudflared service was performed. Graceful stop began 14:21:44, completed
14:22:14, and the retained service configuration started PID 67720. At 14:22:33,
/ready returned 200/two live connections and public OAuth metadata returned 200.
A real read-only MCP capabilities call then succeeded with appVersion rc.223.
Host/providers/execution lines were not restarted; no task was replayed, no
UNKNOWN was cleared, no Windows settings/routes/credentials were changed.

## Automatic recovery rule

Healthy running tunnels must never be stopped. Extend the existing start-only
watchdog only for the same connector UUID continuously satisfying ALL conditions:
healthy exact local Host, /ready HTTP 503 with explicit zero connections and valid
connector identity, and public Cloudflare HTTP 530/1033. A 120-second continuous
failure is required. Ordinary timeout, DNS/Access/origin failure, bad metric JSON,
missing identity, or a new connector starts no restart and resets the failure
window. A new connector receives a fresh grace window.

Before Stop, repeat local/edge/public checks and pin the exact running service
PID. If health returns or the PID changes, do nothing. Otherwise issue one graceful
service Stop, poll state with 1-second sleeps for at most 90 seconds, and Start
once only after Stopped. Never terminate a process, restart Host/provider, alter
Windows policy, read tokens or replay a request. External restart is respected.
Missing existing service Stop rights fails without elevation or configuration.

Attempt budget is in-memory per Host: 10-minute cooldown and at most two attempts
in a rolling hour; failed or skipped attempts consume the budget too. Recovery
does not reset that hourly budget. Stopped-service start-only recovery keeps its
separate short failure backoff and is not blocked for an hour by this budget.

## Resource bounds

Reuse the existing approximately 15-second health loop and existing HTTP clients.
No new timer, daemon, provider inference, transcript/database scan or scheduled
task. Native /ready JSON reads cap at 4 KiB; the public 1033 page was already
bounded at 8 KiB. Additional policy state is one connector identity, timestamps and
at most two attempt timestamps. Recovery history keeps the existing 16-row cap.
Repeated unchanged-running observations are coalesced so they do not bury real
recovery outcomes. A recovery wait sleeps; it does not spin. Extra health requests occur only before
a qualified restart, not on each background tick.

## Delivery and validation boundary

rc.224 is a signed candidate for the manager to install, using the maintained
direct Force updater (no idle gate/backups/automatic task continuation). Updating
Host may interrupt Host-owned turns. Maintenance does not install it or re-break
the real tunnel for testing. Keep rc.223 installer/source b9af4e0 as the previous
version; no schema or Windows setting needs reversal.

Isolated tests cover the health predicates, same-connector grace, cooldown and
hourly budget across recovery, fresh-health/PID changes, cancellation, graceful
stop/start once, external restart and bounded timeout. Those tests do not claim
production autonomous recovery already ran. The manual incident restoration and
automatic policy validation are different evidence.

Knowledge receipt: Level 1, existing METHOD-VALIDATION-002: verify exact health
and lifecycle boundaries; no new cross-project capture, project-specific repair.
