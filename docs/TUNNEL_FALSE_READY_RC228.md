# rc.228: confirmed HTTP2 false readiness

At 19:21:34 SGT the public OAuth discovery returned exact Cloudflare 530/1033,
while the unchanged cloudflared PID 31620 reported /ready 200/two connections.
Two HTTP2 readFrames goroutines had been in IO wait for eight minutes. Sanitized
function-name-only evidence is retained in the task artifact; no credentials or
request headers were captured. A graceful reconnect of this exact service yielded
PID 21332 and public 200 at 19:23:20, without Host/provider/proxy setting changes.

This directly establishes false local readiness during the outage and a gap in
Agbrio's zero-connection-only recovery guard. It matches upstream issue 1772:
https://github.com/cloudflare/cloudflared/issues/1772
It does not prove what originally caused the TCP edge path to stop delivering.
The earlier port-exhaustion/TUN observations remain leads, not established causes.

rc.228 adds explicit public Cloudflare 1033 with a valid same ready connector as
an eligible failure, alongside exact zero connections. The existing policy still
requires continuous 120 seconds and a healthy exact local Host. It rechecks
public/local/connector identity and service PID immediately before graceful Stop.
Generic 502, HTTP errors, authentication/DNS failures or healthy public responses
never qualify. Ten-minute cooldown, max two attempts/hour per Host, 90-second
bounded transition wait and original 15-second worker cadence remain unchanged.
No extra requests, process, history scan or persistent recovery ledger is added.

Includes the rc.227 post-install repairs described in POSTINSTALL_RC227.md.
The internal rc.227 build is superseded and is not delivered for installation.
Service log-directory configuration remains optional and was not changed here.

Knowledge receipt: Level 1 METHOD-VALIDATION-001; capture actual failing consumer
and counterfactual recovery before changing the guard. Project-specific repair,
no cross-project capture or extra installation admission.

Validation: 26 focused Rust tests passed, including 12 tunnel recovery checks and
14 post-install/MCP/ACP checks. Generic 502/HTTP/network failures, healthy public
responses, changed PID/connector and permission cancellation remain negative
cases. Exact owner CLI/UTF-8 and optional post-install one-read checks passed.
The diagnostic outcome for false readiness uses the existing DEAD_TUNNEL category.
