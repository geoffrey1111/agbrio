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
