Current cover-installed build: **0.2.22 / 25**. The owner rejected full UI parity on 0.2.18;
see PRODUCT.md and DEVICE_VALIDATION.md for the exact corrections, installed
readbacks and remaining gaps. Current desktop rc.207 is signed/prechecked locally
only; it has not replaced running rc.205. No public release was performed.

Historical preparation note: 0.2.14 / 17 was not installed. It also fixes overlapping history reads
and retaining an unaccepted revision after failed history fetches.
Inline form editing and Overview/refresh
refinements have compile/regression checks; real phone inspection waits for the
owner to free the device. Latest decision: native + complete PWA coexist;
notification handoff is opt-in and awaits physical verification. APNs is out
of scope. See PRODUCT.md for the phased distribution/update direction.

Physically inspected UI build: 0.2.11 / 14. Settings categories open
flat pages; see [PRODUCT.md](PRODUCT.md) and [DEVICE_VALIDATION.md](DEVICE_VALIDATION.md).

Historical phone build: **0.2.5 / 8**, cover-installed and checked on the owner's
iOS 27.2.1 phone using the Windows/USB development loop. Settings now retains its
seven categories as collapsible native groups, one open at a time, with a quick
navigation strip and summaries. This organization is an explicit subsequent
owner request; it does not authorize reorganizing other screens.

Real-device checks also verified the Settings crash correction, rounded list
avatars, retained pairing, search keyboard/focus across refresh, and quota dates.
The full interface parity and free PWA push checks remain open. See
[DEVICE_VALIDATION.md](DEVICE_VALIDATION.md) for the reusable CLI, exact evidence
limits, signing dependency and measured cost. No desktop Host update was needed.

Owner rejected the 0.2.0 layout and information loss. The 0.2.1 restoration
follows [PWA_FIDELITY.md](PWA_FIDELITY.md), preserving the incumbent PWA's
structure, content and interactions with UIKit controls. Free PWA push/deep-link
verification is queued separately in [PUSH_VALIDATION.md](PUSH_VALIDATION.md).
Physical acceptance remains open.

Real-device development capability and its current measured blockers are tracked
in [DEVICE_VALIDATION.md](DEVICE_VALIDATION.md). Use that path before claiming
UIKit visual or interaction verification.

# Agbrio iPhone UIKit preview

Version 0.2.1 starts a native `UITabBarController` and UIKit navigation stacks.
The app-owned conversation directory, chat/composer, native text/file readers,
creation, management, patrol, quota, pairing, notification/MCP settings and Bridge
forms no longer mount `/mobile` as their presentation. See
[NATIVE_COVERAGE.md](NATIVE_COVERAGE.md) for the implementation and validation map.
Published HTML boards and browser authorization remain web documents within
native navigation. This is a locally compiled preview awaiting physical-device
acceptance, not a claim that every existing PWA flow has passed on iPhone.

Versions 0.1.0–0.1.1 were local Windows-built WKWebView containers for the
existing PWA. Version 0.2.0 replaces that app shell with native UIKit screens.
It does not upload source or require Apple credentials during compilation.

## Build on the owner's existing Windows toolchain

The NX2Apple Windows port demonstrated this path: LLVM clang + ld64.lld compile
Objective-C for iPhoneOS using an already installed SDK. This app does not copy
or execute the game's build scripts or include game data. It reuses the existing
compiler and SDK read-only; no downloads, global environment edits or Host
changes are made.

```powershell
python clients/ios/build.py --output D:/desktop/临时处理/Agbrio_UIKit全界面_1204/rebuild-001
python clients/ios/build.py --verify D:/desktop/临时处理/Agbrio_UIKit全界面_1204/rebuild-001/Agbrio-iPhone-0.2.1-preview.ipa
```

Optional `--clang` and `--sdk` select exact existing toolchain paths. The output
must be a new directory off C. Source, compiler identity, package hash, iPhoneOS
platform/minimum version, executable bits and runtime dependencies are verified
in `build-receipt.json`. The IPA's linker ad-hoc signature does **not** make it
installable without the owner's device provisioning/re-signing step.

## Install and pair

1. Import the IPA into AltStore (or the owner's equivalent sideloader) and let it
   re-sign/install using the owner's own signing setup. Do not share credentials.
2. Open **Agbrio预览**, keep `https://router.geoffreygroup.cc` (or the exact HTTPS
   address shown by the owner's Agbrio), and select Connect.
3. Version 0.2.0 reuses only this installation's own WebKit cookies that already
   match the selected server, through ordinary native cookie storage. It does not
   read Safari or provider credentials. If pairing is required, use Settings →
   Connection and Pairing with a fresh code from the computer. Browser-only
   authorization, when required by the HTTPS site, returns to that native form.

The Host still needs to remain online. Minimum iOS/iPadOS version: 17.0.
Retain the existing PWA until physical-device acceptance is complete.

Version 0.1.1 removes the duplicate native browser bar and lays the web view out
to the full window so the existing CSS reserves the safe areas once. Long-press
the app's Home Screen icon for Connection Settings or explicit Reload. Install
over the previous preview with the same signing account; keep the same bundle ID
and existing data rather than uninstalling the working version first.

## What to check on the physical phone

- Install/launch, pairing and retained login after a normal app relaunch.
- Existing conversations, management areas, task/patrol/settings pages and
  approvals render through the same existing interface.
- Keyboard, scrolling, native Back, attachment selection, preview and explicit
  downloads/share sheet behave correctly.
- Background/foreground and network recovery do not replay a message; check
  original receipts if a real owner-authorized send is interrupted.
- Compare message appearance/loading against the PWA on the same connection.
  Reusing WKWebView cannot establish that the shared polling/network bottleneck
  is fixed.

No production chat receives an automated test message. No paid inference is
required to compile or inspect the package.

The native list uses the existing tested `chatTimeline.ts` pure data reducers,
bundled locally for system JavaScriptCore. This is not a web UI: no DOM, network,
credentials or native task objects are exported to that context. It preserves
canonical turn/item identity, revisions and page merging instead of guessing
chronology from timestamps. Long messages show a bounded list excerpt and open
their complete original text in the native reader.

## Known scope gaps — not full parity acceptance

Native APNs is **not implemented** in this free-Apple-ID preview, so retain the
installed PWA for notifications. No always-on background execution is claimed.
Native visible-page reads stop when hidden/backgrounded and resume in foreground;
iOS does not promise a fixed background refresh frequency. External HTTPS
links open outside the app; authentication flows relying on cross-domain browser
cookies require device testing. Native screens are bundled, while live data and
board content still require the computer/network. Every existing PWA function remains the scope target, but
installation, each flow and responsiveness remain unverified
until tested on the phone.

The native layer never injects credentials, expands Host permissions, alters
TLS checks, retries a mutation, submits tasks on foreground, or clears UNKNOWN.
