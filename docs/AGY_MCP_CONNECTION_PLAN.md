# AGY MCP connection: diagnosis and proposed isolated proxy

Status: design for owner choice, not deployed. Native OAuth behavior is unchanged.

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

## Proposal, pending owner's route choice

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
