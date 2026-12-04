# iPhone client extension

Inherit Agbrio's warm orange accent and existing mobile interface. The container
uses standard UIKit navigation bars, Dynamic Type, SF Symbols and system light/
dark appearance. Native controls stay outside the web app's safe area. Existing
PWA contents and interactions are not redesigned for this installation preview.

The initial connection screen has one HTTPS server field and one primary action.
The native bar exposes Back, Reload and Settings. Settings disclose the preview's
push limitation and provide Safari access without transferring credentials.
Network errors keep the existing page and offer an explicit read-only reload;
foreground return signals the existing read observers instead of reloading or
replaying writes. Downloads require the owner's explicit link interaction and
end in the standard share sheet.

Windows compilation and package inspection do not provide a rendered iPhone
visual acceptance. Safe area, keyboard, file selection, download sharing and
foreground recovery must be checked on the physical phone.
