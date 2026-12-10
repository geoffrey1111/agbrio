# AGY MCP connection: diagnosis and proposed isolated proxy

Status: independent proxy implemented and rc199 signed package verified; real owner consent, installation and AGY-native acceptance are pending. Native OAuth behavior is unchanged until owner activation.

## Evidence and current limit

The native worker log contains invalid_grant. The local authorization journal has
a refresh family of twelve records revoked at 2026-12-02 08:38:41 UTC while its
owner grant is still valid; the only family-revocation path is bound-token reuse.
This agrees with the open native CLI issue:
https://github.com/google-antigravity/antigravity-cli/issues/1707

The report describes separate AGY processes retaining stale refresh tokens in
memory and overwriting shared token storage after another process rotates them.
It also reports that re-authenticating while stale processes remain can be undone.
This is a strongly matching diagnosis, not a new destructive reproduction against
the owner's active sessions. No tokens or credentials were copied for diagnosis.
Latest release 1.5.22 notes do not claim to fix this issue. The public repository
contains no native Go implementation that can be patched locally.

## Owner-selected architecture

An Agbrio-owned independent MCP proxy would hold one standard OAuth client and
serial token refresh. Native AGY would connect through a credential-free local
stdio bridge instead of sharing its own rotating HTTP token cache across workers.
The proxy would have its own OAuth authorization, never copy AGY's credentials,
and retain existing delegated scope, expiry, revocation and reviewed write APIs.
First setup requires the owner's explicit OAuth authorization once.

- Keep the same native conversation IDs, files, history and generation fences.
- A valid connection is not business-task success; UNKNOWN writes stay fenced.
- Never automatically replay tools/call or business messages after uncertainty.
- Back off on 429/503 without treating them as authorization revocation.
- Keep proxy lifecycle independent of Host updates, with versioned verified
  executable/resources on D, restricted to the current Windows user.
- Do not expose owner CLI operations or pretend proxy identity attests a native
  conversation. All brokered operations remain delegated grant operations.
- Migrate only at a safe idle boundary; retain native configuration for rollback.
- Never silently switch existing sessions, disable refresh reuse detection, use
  long-lived bearer tokens as a shortcut or change permissions to suppress errors.

Before implementation must settle the standard OAuth client/callback and local
IPC contract, then prove independent grant revocation, concurrent refresh,
restart continuity, expired authorization and non-replay of uncertain writes.
This document is not evidence that the native-client defect is repaired.

## Owner-selected implementation 2026-12-02

The owner chose the independent proxy and asked to finish before consent.
`tools/agy-mcp-proxy` is a standalone, locked-dependency Rust executable. The
current-user named pipe has a protected SID-only DACL and rejects remote clients.
One exclusive lease owns DPAPI-encrypted OAuth credentials under the D storage
root; no native AGY token store is read. Each AGY stdio client only forwards JSON
RPC to that owner-local pipe. It has no bearer token, owner CLI or model API.

Authorization uses dynamic client registration, S256 PKCE, a random loopback
callback path and state, exact callback Host/path and a five-minute pending limit.
The owner chooses an existing delegated grant on the usual consent page. The
server still enforces scope, expiry, revocation, review and all UNKNOWN fences.

Token refresh is mutex-serialized. A durable spend fence is saved before token
exchange; a lost response or crash cannot reuse the spent token. Known connection
establishment failure during Host downtime retains the existing authorization;
explicit temporarily_unavailable/slow_down errors retain it with cooldown.
An actually uncertain refresh still needs owner reauthorization: the proxy cannot
safely manufacture a replacement token. Tool RPC has one HTTP attempt, with no
replay after 401, 429, 503, disconnect, mismatched ID or timeout. Upstream 429/503
uses cooldown without rotating credentials. Agbrio's JSON stateless MCP endpoint
is supported; this is not a general third-party SSE proxy.

Versioned independent binaries, launcher, logs, configuration and credentials are
on D. The optional owner-run activation registers a Windows HKCU Run entry pointing
to the D launcher. Host updates neither replace the running proxy image nor own
its process lifecycle. The async runtime has one I/O thread and no idle polling.

The adapter only forwards a stdio command matching the owner activation manifest,
exact stdio args, empty environment, protected version directory and SHA256. Native
HTTP configuration continues unchanged until owner activation. Activation backs up
native configuration on D, checks its hash before replacement and does not restart
native agents. The final pinned owner command obtains actual consent, activates
configuration and runs the verified Host update; that update must complete before
new Agbrio AGY connections use the stdio entry. Existing active prompts are not
silently reloaded, cloned, interrupted or resent.

Acceptance so far: seventeen tests cover concurrent rotation, persisted restart,
crash fencing, offline Host, grant rejection, service backoff, no tool replay,
response IDs, DPAPI tamper, lease exclusion, owner pinning and OAuth/PKCE callback
flow against local fixtures. A real unauthorized broker/stdio process round trip
returned OWNER_AUTHORIZATION_REQUIRED for the original request ID; no OAuth was
started and native configuration was unchanged. Two-second idle sample: 0 CPU
seconds and about 10.2 MiB working set. This is a short idle measurement, not a
long-term performance guarantee. Real owner consent and AGY-native tool discovery
remain acceptance gates; fixture success is not deployed connection success.

Primary transport references: https://agentclientprotocol.github.io/typescript-sdk/types/McpServerStdio.html
and https://antigravity.google/docs/mcp/ . Native AGY remains the model/runtime owner.

The stdio bridge retains its negotiated MCP protocol per client, including 2026-07-28 Events, instead of pinning all upstream requests to a legacy protocol. Unsupported protocol/header injection is rejected before dispatch. This header behavior has an actual HTTP request assertion in the local fixture.
