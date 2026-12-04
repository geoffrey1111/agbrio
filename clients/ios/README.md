# Agbrio iPhone installation preview

This is a local Windows-built UIKit/WKWebView container for the **complete
existing PWA interface**, not a native rewrite or an accepted performance fix.
It does not upload source or require Apple credentials during compilation.

## Build on the owner's existing Windows toolchain

The NX2Apple Windows port demonstrated this path: LLVM clang + ld64.lld compile
Objective-C for iPhoneOS using an already installed SDK. This app does not copy
or execute the game's build scripts or include game data. It reuses the existing
compiler and SDK read-only; no downloads, global environment edits or Host
changes are made.

```powershell
python clients/ios/build.py --output D:/desktop/临时处理/Agbrio_iPhone试包_1204/build-005
python clients/ios/build.py --verify D:/desktop/临时处理/Agbrio_iPhone试包_1204/build-005/Agbrio-iPhone-0.1.1-preview.ipa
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
3. Complete the existing phone-pairing flow with a fresh code from Agbrio. The
   app uses its own persistent WebKit data store; it does not import Safari's
   cookies or another device's credentials.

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

## Known scope gaps — not full parity acceptance

WKWebView does not reproduce Safari-installed PWA Web Push/service-worker
semantics. Native APNs is **not implemented**, so retain the installed PWA for
notifications. No always-on background execution is claimed. External HTTPS
links open outside the container; authentication flows relying on cross-domain
browser cookies require device testing. The page is hosted, so this is not a
fully offline bundled client. Every existing PWA function is retained as the
scope target, but installation, each flow and responsiveness remain unverified
until tested on the phone.

The native layer never injects credentials, expands Host permissions, alters
TLS checks, retries a mutation, submits tasks on foreground, or clears UNKNOWN.
