Latest Settings navigation follows the owner correction in [PRODUCT.md](PRODUCT.md).
Physical rendering evidence and limits are in [DEVICE_VALIDATION.md](DEVICE_VALIDATION.md).

# Incumbent PWA fidelity in UIKit (owner correction, 2026-12-04)

Superseded 0.2.5 experiment: the owner explicitly requests grouped, collapsible Settings
and quick navigation. Preserve its existing seven categories and all action
closures, but show a compact native category title/summary first, one expanded
group at a time. A horizontal quick guide expands and reveals the selected group.
Do not expose every option as a single long flat list. This does not change other
screens' fidelity authority. 0.2.5 has real phone collapsed/expanded/quick-link
captures outside Git; DEVICE_VALIDATION.md records the evidence boundary.

The incumbent PWA is the visual/content/interaction authority. Version 0.2.0's
settings-style conversation rows and reorganized information were rejected.
UIKit supplies the controls; it does not authorize a new information architecture.

Conversations retain their original DiceBear avatars/provider marks, title,
relative message time, two-line plain preview, execution state and model/effort.
Execution-first groups, neutral unread-result dots, child trees and the older
conversation fold follow the same presentation functions as the PWA. The mobile
header keeps management, always-visible search and filters in that order, sized
by Auto Layout after the real width is available. Use a compact system navigation
bar here to avoid the excessive empty space observed on the owner's device.

Chat retains right-aligned owner prompts, readable assistant content, native text
selection, inline local-file links, native scrollable tables and lazy thumbnails.
Use the existing message identity and media scope. The composer keeps text above
attachment/permission/follow-up/options/send controls, above the keyboard.
Settings retain the incumbent groups and visible quota information. Management
retains region selection, manager/member state and an optional native relation map.
All charts and tables remain navigation/read surfaces; they grant no command power.

Only rendered data differences trigger list relayout. Observation timestamps and
callback identities do not. Cache parsed blocks/attributed text and downsample
visible images; bound requests, decoded image memory and unsuccessful read cooldowns.
No source, login or business payload goes to a rendering/build service.

PWA browser screenshots are baseline evidence only. Real UIKit observation is
now available through the USB path in DEVICE_VALIDATION.md. Limited phone checks
do not establish full physical-device performance or interface acceptance.
The remaining material describes historical implementation and container details.

# iPhone client extension

Version 0.2.0 uses UIKit navigation bars and one system tab bar for Conversations,
Boards, Inbox and Settings. Tables, search, segmented filters, switches, native
forms, text editing/selection, file/photo pickers and Quick Look are system
controls. Conversation titles and content are never translated or synthesized.
The chat uses a compact native title and an input accessory above the keyboard;
the system owns tab bar/home-indicator spacing once. Dynamic Type and system
light/dark colors apply, with Agbrio's warm orange accent.

No browser refresh/back/settings bar surrounds app-owned pages. Published HTML
documents remain opaque sandboxed content with native navigation. Only exact
manifest asset reads and the existing bounded legacy board-review protocol cross
the document boundary. Native chat APIs are never exposed to document JavaScript.

Only the visible native page reads on a timer; timers stop when it disappears
or the app backgrounds. Requests coalesce, native response caching is bounded,
and board images transfer at most three at a time. Drafts and original uncertain
request IDs survive; foreground/relaunch does not create a new send. Switching
servers invalidates old controllers and cannot move drafts or writes to the new
server. Pairing and session reuse remain local to this app installation.

The following paragraphs describe the earlier 0.1.1 container baseline.

Inherit Agbrio's warm orange accent and existing mobile interface. The container
uses Dynamic Type, SF Symbols and system light/dark appearance. Version 0.1.1
removes the duplicate native browser navigation bar. The web view fills the
window, and the existing PWA owns its CSS safe areas exactly once. Existing PWA
contents and interactions are not redesigned for this installation preview.

The initial connection screen has one HTTPS server field and one primary action.
Reload and connection settings are Home Screen quick actions (long-press the
app icon); existing web navigation and the native back gesture remain. Settings
disclose the preview's push limitation and provide Safari access without transferring credentials.
Network errors keep the existing page and offer an explicit read-only reload;
foreground return signals the existing read observers instead of reloading or
replaying writes. Downloads require the owner's explicit link interaction and
end in the standard share sheet.

Windows compilation and package inspection do not provide a rendered iPhone
visual acceptance. Safe area, keyboard, file selection, download sharing and
foreground recovery must be checked on the physical phone.
