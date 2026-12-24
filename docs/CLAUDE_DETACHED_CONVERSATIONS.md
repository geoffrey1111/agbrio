# Claude Desktop detached conversations (rc.220)

Observed native identity: claude_code:70226b52-a8cd-4686-94e8-71ca305b3e46.
Desktop metadata explicitly has lineageDetached=true while preserving the old
spawnedFrom.sessionId as provenance. Starling previously stopped reading at
spawnedFrom, ignored the separation flag, kept that session under the old parent,
and renewed its temporary negative-generation child context. Watch candidates
then excluded that same context, making the independent chat unsearchable.

The bounded task metadata reader now accepts lineageDetached before or after
spawnedFrom. Once both are known it stops immediately; private payloads remain
unread. Detached incoming edges are excluded from parent aggregation, while the
new independent root retains its own descendants. Conflicting native metadata
is not guessed. The existing five-second metadata cache is shared with watch
candidate discovery; no extra poller or model call.

An explicitly detached native session is not hidden merely because a temporary
child context has not expired. Normal explicit Enable Watch adopts its same
native identity using existing actions. No automatic watch, manager transfer,
new conversation or edits to Claude's metadata occur.

Validation: five isolated task-tree regressions, one exact owner-native read-only
metadata/catalog acceptance for 70226b52, one existing candidate archival guard,
and eleven picker UI tests passed. This is source/package validation, not an
assertion that an uninstalled build has changed the running desktop UI.

Separate remote incident: on 2026-12-06 Cloudflare returned HTTP530/error1033.
Cloudflared service was Stopped, startup type Auto, exit code 0, while local Host
rc.219 PID23540 was running. Starting that existing service restored both OAuth
metadata endpoints to200 by17:44:55SGT; authenticated remote MCP then returned the
same Host identity. No Host restart, other process stop or system setting change.
The service-stop initiator is not established by the bounded event-log checks.

Kimodo mgmt03-kimodo-token-ready-1206 has zero assistant action records;
8e3c2b1a-6f4d-4c7e-9a51-1206a0b0c0d1 has zero send rows. The reported fallback
error is raised before reading/sending; this request was not sent. Absence of a
receipt alone is not treated as proof, and maintenance did not resend it.

Knowledge: Level0 local fix under clear native evidence/current authority;
no capture because this is a project-specific parser/selection bug, not a new
cross-project decision rule.
