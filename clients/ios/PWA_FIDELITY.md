# PWA fidelity restoration — 0.2.1

Scope: preserve the owner's existing PWA while replacing app-owned widgets with
UIKit. 0.2.0 was rejected; this is a corrective preview awaiting device acceptance.

| Surface | Incumbent source | Restored native content and interaction |
|---|---|---|
| Conversation directory | ConversationHome.tsx, conversationRows.ts | Management entry, persistent search, all/running/Bridge filter and count; original avatars/provider badges, titles, preview, model/effort, time, neutral unread-result indicator |
| Ordering and old conversations | conversationRows.ts, watchPresentation.ts | Execution-first groups and original recency; three-day fold; search/deep-link lookup; move back to recent |
| Delegated work | childTree.ts, piDelegations.ts | Original reviewed parent associations, inline child expand/collapse, child state and exact child opening |
| Creation and existing threads | NewConversationForm.tsx, conversationCreationApi.ts | Existing provider/project/catalog/native identity; explicit orchestrator override; native choice search; durable creation receipt |
| Chat | WatchChat.tsx, chatTimeline.ts | Original native chronology and receipt attribution, owner/assistant arrangement, full selectable content, message copy/read actions, older paging without cursor reset or forced jump while dragging |
| Rich messages and files | MarkdownMessage.tsx, remark-gfm | Same CommonMark/GFM parser family; native virtualized tables, visible image thumbnails, exact-scope local file links, native reader navigation and full originals |
| Composer | WatchChat.tsx | Text area; attachment, permission, steer/queue, options and send/stop controls; retain drafts, original request IDs and UNKNOWN protections |
| Pending requests | CodexRequestCard.tsx, ClaudeDecisionCards.tsx | Actual question/options/descriptions, secret/free-text/multiple answers and exact revision; native explicit permission decisions; no automatic answer |
| To-do | todoCards.ts | Same OWNER/ANSWER/SEND/FAILED derivation, exact question/child/Bridge routes, next-step text, exact failure dismissal and count |
| Management | ManagementZones.tsx, managementPresentation.ts | Region tabs, original manager/members with avatars/state, relation map using original constellation positions, existing CAS configuration/actions and patrol entry |
| Settings | SettingsIndex.tsx, NativeWorkbench.tsx | Overview, usage, connections, devices, notifications/history, workspace and maintenance groups; existing native forms/actions remain reachable |
| Quotas | CodexQuota.tsx | Actual remaining percentage or actual token units, period/reset, native meter and explicit refresh; cached low-frequency reads, no fabricated zero-percent readings for local estimates |
| Boards/Bridge | Existing published-board and role-bridge APIs | Keep original published HTML/review controls in native navigation; original reviewed bindings/handoffs/lifecycle remain intact |
| Local presentation preferences | avatarPool.ts, seenResults.ts | Read only selected preferences from this installation's old WebKit origin; retain native updates and origin scope. Never access Safari/provider stores |

## Evidence

- Original owner iPhone screenshots establish the rejected 0.2.0 failures.
- Ego Lite renders the actual incumbent PWA components with isolated synthetic
  data, including a 440 CSS-pixel frame. This is PWA baseline evidence, not a UIKit
  screenshot. A fixture failing to render a surface is not a production diagnosis.
- Data regressions compare native projections with the same PWA row/to-do rules;
  independent fixtures check ordering, older folding, AGY prompt truth, model
  effort, exact receipts, questions, rich tables and image/code distinction.
- Windows arm64 compilation, package/code-page checks and language/protocol
  checks remain separate from physical rendering and human interaction.
- No tests send messages to real conversations; no Host update/restart is needed.

## Open physical checks

Install with the original Apple ID over the existing app; do not uninstall.
Compare each screen with the current PWA using the same server. Verify restored
avatars, list search/filter/grouping, keyboard/draft behavior, image/table/file
links and back navigation, child opening, management and settings. Test light/dark
mode and larger text. Real requests may be handled only when actually intended
by the owner; synthetic tests do not belong in production chats.

This document records implemented coverage, not full parity or user acceptance.
Some platform operations use native sheets/navigation instead of literal web
modals. The next physical observation decides whether that preserves the task.

Knowledge receipt: Level 1, experimental PRINCIPLE-JUDGMENT-005 constrained the
change to approved attributes and uses. No Candidate: this is an application of
that existing principle; project-specific acceptance belongs here.

## Subsequent owner feedback / unclosed status

The owner reports remaining layout/corner differences, redundant interaction
locations and a repeatable Settings-navigation crash. The UI restoration is NOT
complete. A deterministic crash path exists when an absent meter is NSNull but
the cell calls floatValue. 0.2.2 replaces unchecked JSON scalar reads with typed,
finite projections; an unknown meter is hidden. The production scalar C header
is executable-tested on Windows. That does not establish UIKit visual or
interaction acceptance. Further section/corner/control reorganization is kept as
unaccepted WIP outside the hotfix, until actual native inspection is possible.
