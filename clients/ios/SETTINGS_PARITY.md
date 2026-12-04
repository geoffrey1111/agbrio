# Settings preservation ledger

Owner clarification: reducing navigation never authorizes deleting information
or controls. The current native category index replaces the flat page's jump
navigation. One category tap opens its page; related status/settings stay flat,
with separate editing/confirmation only where the existing operation needs it.

The actual phone baseline is UnifiedMobileWorkbenchHost.tsx + NativeWorkbench.tsx,
not every desktop-only panel passed by UnifiedWorkbenchHost.tsx. Preserve the
phone's authority: native iOS must not acquire desktop-only AGY permission,
Pi administrator preparation or runtime-protection controls by this UI work.

| Existing phone surface | Native mapping / control |
| --- | --- |
| Overview and quota | Overview contains connection/app/Host readings; Usage contains all three providers and every actual window/reset. Do not duplicate quotas or fetch them on unrelated settings pages; unknown stays unknown |
| AI assistants | Original MCP URL/copy, grant creation/revocation, original scope and expiry, retained conversations/receipts |
| Claude background reception | Existing explicit edit/save, current enabled status and original recovery attempts; opening is not delivery |
| Devices | Original native pairing/session, explicit current-device logout, complete PWA retained for Web Push |
| Browser/Windows/email channels | Direct native switches using existing CHANNEL command; actual Windows readiness shown separately |
| Notification types | Three switches flat in Notifications using existing NOTIFICATION_TYPES; not another picker page |
| Gmail | Account/recipient/secret-presence, separate explicit credential editor, test-email and forget-secret confirmations; no QA emails or secret retrieval |
| Notification details | Existing notification log plus original channel/status/sequence/attempts/error information; channel acceptance is not owner receipt |
| Assistant notification guidance | Explanation and exact notification-page/API copy controls restored; no credentials copied |
| Patrol | Existing owner scope/receiver/CAS controls and reported state; no real scope changes during UI QA |
| Board management | Dedicated native management page with original open/disconnect confirmation; legacy board remains. Source changes/import remain desktop-only |
| Recycle | Existing Bridge restore route and confirmation; original native conversation retained |
| Cache | Original remote status, eligible/protected bytes/counts and retained host policy cleanup; device image/API presentation-cache clear is separate |
| General | Native language, system appearance, exact native version; avatar attribution/contact restored. Native sideload updates are P1, PWA updater remains in PWA |

## Actual checks and remaining boundaries

- 0.2.18 / 21 was confirmed as the installed build when the owner reported
  duplicate Overview/Usage and duplicate chat option entries. These were real
  source differences, not an outdated installation explanation. 0.2.19 / 22
  cover-install was verified; 0.2.21 / 24 further aligns the to-do card layout
  and separates unread/failed task lists from a confirmed empty list.
  Record its actual installation and visible checks in DEVICE_VALIDATION.md.

- 0.2.14 / 17 on iOS 27.2.1: flat Overview observed, then Back reproduced
  NSRangeException in AGList/AGSettings cell lookup during navigation transition.
  This was not the older NSNull meter exception. No whole-app crash closure was
  supported by compilation or the earlier isolated meter fix.
- 0.2.15 / 18: teardown moved after disappearance, grouped/flat row models release
  together. Overview Back and connection form Back twice were physically checked.
  Inline text focus/keyboard/typing/Done checked without saving any server setting.
- 0.2.16 / 19: flat notification switches/status/account/secret-presence observed;
  none toggled. Ghost switch on an ordinary reused link row was diagnosed from
  an actual 0.2.15 frame and corrected in the shared cell configuration.
- 0.2.17 / 20: package prepared for final checking. Published board listing is
  still limited by installed rc.205's registry-path failure; the independently
  committed backend fix is not installed. Do not claim board cancellation passed
  or restart/update the Host to conceal this limitation.

Network-failure history recovery, larger-text layout, all mutation/permission
flows and owner visual acceptance are not signed off by the narrow checks above.
Notification navigation retains its separate PUSH_VALIDATION.md physical matrix.

Knowledge receipt: Level 0 for explicit local UI preservation work; no Candidate,
because this ledger records project-specific coverage and evidence boundaries.
