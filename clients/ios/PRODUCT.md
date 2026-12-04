## Current correction: preserve the actual phone interaction (2026-12-04)

The owner rejected 0.2.18 / 21 as a finished PWA-to-UIKit conversion. A current
installed version is not a UI acceptance result. Reconcile the original phone
page's information, controls, hierarchy, layout and interaction rather than
inventing generic table rows or adding duplicate entry points.

The current cover-installed build is 0.2.22 / 25. Overview owns runtime/connection readings;
Usage alone owns provider windows and their reads. Chat options have one entry
beside the composer, not a second navigation-bar button opening the same sheet.
To-do cards retain separate source/avatar/time, body, upstream context, next step
and inline actions using UIKit. Their body preview follows the PWA's three-line
presentation; the original conversation remains the complete-content destination.
Incomplete or failed directory reads must not claim that there are no pending
tasks or clear the badge. Keep the existing read frequency and retry fences.

The existing HTML review board remains its original document, not a replacement
UIKit UI. Its embedded document must respect native navigation safe areas and
retain selected tabs/scroll on a return visit. Physical 0.2.19 checking exposed
the original clipped tab bar; UI-resource and motion tabs and motion-page return
were then observed. Directory failure on installed desktop rc.205 is a separate
backend issue; rc.207 is prepared with the existing registry fix, not installed.
All original board import/approval/permission flows and full owner visual
acceptance remain open. Do not mark the entire conversion complete.

Knowledge receipt: Level 2, PRINCIPLE-JUDGMENT-005 (experimental), used only to
keep a control conversion separate from adoption of a changed layout. Capture:
no new Candidate; this feedback refines this project's existing preservation rule.

## Current owner decision: native + complete PWA, P0 first (2026-12-04)

Latest Settings clarification: all original phone PWA information and controls
must remain. Grouping and fewer taps do not authorize omission. Related readings
and controls belong on the category page; minimize child pages. SETTINGS_PARITY.md
tracks the actual mobile baseline separately from desktop-only authorities.

The native iOS app is the daily interaction client; the complete PWA remains a
supported cross-platform client. The owner now accepts both installed on iPhone.
For native users only, an optional PWA notification handoff mode may navigate to
the exact native conversation/message after physical verification, retaining PWA
message details and fallback. Ordinary PWA users keep the existing behavior.
No paid Apple Developer Program, App Store work, third-party signing, Bark or
native APNs service in this stage. This supersedes the preceding one-app-only
decision and its rejected PWA-relay constraint.

P0: stable native UI/interaction, message loading/sync/performance, existing PWA
Web Push and experimentally verified notification navigation. P1 starts only
after this is stable: evaluate GitHub Releases plus a compatible AltStore Classic /
SideStore Source for user-side signing, cover installs and updates. Keep public
stable and development previews separate. P2 update hints are optional; signing
and installation stay with the sideloading tool. No duplicate updater or download
service, UDID collection, residency service or commercial infrastructure.
Public publication still needs its own explicit release authorization.
See DISTRIBUTION.md for the source/release inspection and compatibility gates.

Current prepared work 0.2.14 (not installed): latest/older history requests are
serialized; failed history pages retain the previous revision so ordinary reads
can retry. History errors remain visible and late responses do not schedule
additional reads after leaving/backgrounding. The 0.2.13 short form fields use inline native input,
integer fields validate before saving, settings entry heights follow wrapped
Dynamic Type, and Overview displays actual nested Host/connection/watch readings.
Visible-page refresh is guarded against duplicate resume and hidden navigation
pages. No new phone use or cover update until the owner makes the phone available.
APNs is out of current scope. The latest decision above supersedes the earlier
single-installed-app constraint. Phone availability remains required for device use.

Current owner correction after 0.2.5: the category index replaces quick navigation.
Do not retain the quick-guide strip or accordion. One category tap opens its
page; related settings/readings are laid out there with minimal further nesting.
Overview contains server/app/runtime/usage readings directly. Usage contains all
provider windows directly. Notification opens the existing notification controls
directly. Further edits preserve all original actions and guarded confirmations.
0.2.11 is installed on the physical phone. Category entry, flat Overview/Usage,
normal chat/history, management, pending-task listing and the configured HTTPS
board were inspected. A developer-only static launch fixture reuses the actual
document reader to verify Markdown/table/code rendering and nested-document Back.
Paragraph spacing and duplicate read-only document actions were corrected and
rechecked. This is not a full permission/mutation-flow or owner aesthetic sign-off.
This correction supersedes the earlier accordion/quick-guide directions below.

# Agbrio for iPhone — local installation preview

## Earlier 0.2.5 device verification and Settings experiment (2026-12-04)

The Windows/USB pymobiledevice3 loop now has physical evidence on iOS 27.2.1:
native screenshots, touch, typing, exact app lifecycle, crash/log reads, and three
AltStore free-signing cover updates, ending at 0.2.5 / 8. See DEVICE_VALIDATION.md.
Historical statements below about unavailable native observation are superseded
by this specific tested path, not by a claim of a Windows iOS simulator.

The owner subsequently requested a more organized Settings page: related options
collapse together and quick navigation remains available. 0.2.5 implements the
existing seven groups with summaries, one expanded category at a time and native
quick links. Keep every existing setting/action reachable. This is the approved
Settings-specific refinement; preserve the incumbent PWA elsewhere. Physical
checks support the specific interactions recorded, not whole-app parity or
user aesthetic acceptance. Complete remaining UI restoration before the queued
free-PWA-push experiment; that experiment is work to execute, not merely a note.

This client extends Agbrio; the existing PWA and Host remain the product authority.
The owner requested an installable iPhone app retaining **all existing PWA
functions**, not a reduced conversation-only replacement (2026-12-04).

Owner correction 2026-12-04 after trying 0.2.0: replacing widgets with UIKit
is not authorization to redesign the app. Preserve the incumbent PWA's content,
information hierarchy, avatars, status semantics, grouping, page structure and
interactions as closely as native controls permit. The owner rejected 0.2.0 for
missing information, different layouts and interaction defects. Compilation and
unit tests did not establish parity or acceptance.

Version 0.2.1 restores that baseline using shared presentation rules and native
conversation/message/table/image views. Its physical-device comparison remains
open; never describe the owner-rejected 0.2.0 as an accepted native baseline.
See PWA_FIDELITY.md for the per-surface mapping and explicit evidence limits.
The free native + PWA push brief is queued in PUSH_VALIDATION.md. It must not
interrupt the current restoration, and no push/deep-link claim is accepted
without the owner's minimum physical-device test.

Current development: version 0.2.0 replaces the app-owned shell and screens with
UIKit, using existing authenticated mobile endpoints. The owner authorized this
full interface migration after installing the container. The native build has
not yet been physically accepted. The owner uses a free Apple ID for AltStore;
this preview does not implement APNs or fixed-frequency background polling.
Historical container details below document the installed baseline, not the
current native entry point. Implementation/validation coverage is recorded in
NATIVE_COVERAGE.md.

The first installation preview loads the existing complete `/mobile` interface in
a persistent WKWebView, with native navigation, HTTPS server selection, document
download/sharing and foreground recovery. It is a container, not a rewritten
native conversation UI. Loading the page does not prove pairing, message delivery,
performance improvement, background execution or notification acceptance.

The same phone-pairing flow, host/origin authentication, exact conversation IDs,
review and UNKNOWN non-replay protections apply. No embedded account credential,
automatic task submission, TLS exception or privileged bridge is introduced.

Web Push/service-worker behavior inside WKWebView is not equivalent to installed
Safari PWA behavior. Native push is not implemented in this preview; retain the
installed PWA for notifications. Full feature parity is the target, not a claim
that every feature has already passed physical-device acceptance.

The first build uses the owner's already installed LLVM/iOS SDK on Windows.
Its ad-hoc package must be re-signed by AltStore or an equivalent owner tool.
No repository, credential or source is uploaded to a build service.

The owner confirmed version 0.1.0 installed, opened, connected and displayed the
conversation list, and reported it substantially smoother than the PWA. This is
limited physical-device evidence, not acceptance of every feature. The owner
also identified the duplicate browser-style navigation and bottom white band.
Version 0.1.1 removed the duplicate browser-style toolbar, as confirmed by the
owner's physical-device screenshot. Bottom whitespace is still visible. The owner
deferred further container spacing changes until the UIKit screen migration;
that migration must lay out the native tab bar and safe area together.

An all-native app is feasible with this toolchain using UIKit/Objective-C. It
would replace Agbrio-owned screens while reusing the existing authenticated Host
APIs and business/receipt rules. Arbitrary owner-published HTML boards and web
documents remain web content; their surrounding navigation can be native. This
is a separate frontend migration, not a completed capability of the container.

## Runtime inspection correction (owner, 2026-12-04)

The owner asks whether the developer can see and operate the UIKit implementation
while developing, not whether the owner can supply a phone for basic QA. Current
Windows tooling compiles UIKit but has no runnable iOS simulator/native preview.
Code knowledge, compilation and PWA browser captures are not that capability.
Do not claim the full UI restored or shift ordinary developer QA to the owner.
Further structural layout WIP is retained separately; 0.2.2 is a crash-only patch.
Broad interface work requires a real native render/interaction verification path.
