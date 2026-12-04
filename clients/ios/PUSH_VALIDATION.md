# Free native iPhone client + existing PWA push — owner brief

## Actual narrow device results, 2026-12-04

On iOS 27.2.1, the existing Home Screen PWA permission was granted. No permission
or subscription was changed. The three-file isolated probe used local synthetic
notifications only, not a real remote push or a production task message.

- Ordinary manual link: warm native 0.2.17 opened the exact maintenance chat.
  A cold start exposed a pending-route read recovery gap; after cover-update,
  0.2.18 / 21 cold launch opened that same exact chat. Exact message anchoring
  remains unverified.
- Direct notificationclick to a custom scheme: the worker recorded
  `openWindow null-unknown` at 12:39:43 UTC and the observed destination was the
  PWA, not the native app. This route did not work in this trial. The owner
  assisted discovery by scrolling to the folded synthetic notification; the
  agent checked its own notification crop and clicked it.
- Same-origin relay notification: the observed result was the correct native
  maintenance chat without another tap, on 0.2.18 / 21. This is a warm-native,
  background-PWA, unlocked trial only. It does not prove lock-screen arrival,
  remote push, exact message focus, a fully cold PWA, absent native app, expired
  signing or update-surviving notification navigation.

The formal default-off PWA preference, validated HTTPS relay and service-worker
cache are included in the locally signed rc.207 desktop candidate. Its 39 PWA
regressions and TypeScript/build checks passed; it is not installed. Actual root
PWA settings and event-sequence routing await that separate deployment. Ordinary
PWA behavior and Bridge notification routing remain unchanged. UI preservation
fixes retain priority over further notification experiments.

## Current decision 2026-12-04: coexistence accepted, verification resumed

The latest owner distribution/product brief accepts native + complete PWA on the
phone. Restore the P0 relay experiment, after remaining native UI work, as actual
work to execute. Native mode must be opt-in; ordinary PWA behavior is unchanged.
Retain lock-screen notifications, PWA details, exact-message navigation where
proven and PWA fallback for absent/expired native apps. No APNs/paid account work.
Do not remove either app, rebuild subscriptions, or publish a public release as
part of this experiment. Device operation waits for current owner availability.
The earlier single-app decision below is historical and superseded.

## Superseded owner clarification: one installed native app

The owner intends to remove the installed PWA after migration, not keep a second
notification-only web app. The earlier PWA relay experiment does not satisfy
this final requirement. Do not present a hidden/unused Home Screen PWA as a
single native app, or WKWebView as inheriting its Web Push subscription.
WebKit documents iOS Web Push for installed Home Screen web apps; Declarative
Web Push does not remove that installation requirement. Native background
polling is not a guaranteed substitute for remote notification delivery.
Keep UIKit restoration moving independently. Further relay verification is
deferred because it requires a product compromise the owner has rejected.
No PWA removal, subscription revocation or paid enrollment is authorized here.
The isolated probe has observed existing PWA permission = granted, but has NOT
passed native URL launch, notification click, lock-screen or remote-push tests.

Sources checked: https://webkit.org/blog/13878/web-push-for-web-apps-on-ios-and-ipados/
and https://webkit.org/blog/16535/meet-declarative-web-push/ .

Status: actual implementation and physical verification requested after UIKit
restoration; not a save-only task. Current UI remains unaccepted. Do not change
the formal notification system before the minimum real-device verification.

## Goal and constraints

- No Apple Developer Program purchase, Bark, third-party push service or APNs
  re-signing service. Native app handles daily business interaction.
- Reuse existing PWA Web Push for lock-screen notification and message details.
  On notification click, navigate to the exact native conversation/message where
  feasible. Preserve normal PWA use if native is absent or unusable.
- Prefer current architecture. No resident service, heavy dependency or whole
  notification-system rewrite.
- Deep links navigate only, after existing authentication/permission checks.
  They may not send commands, answer questions or approve requests.

## Ordered minimal verification

1. Inspect current Web Push, Service Worker notificationclick and iOS routes.
2. Register a native URL scheme, e.g. agbrio://sessions/{sessionId}/messages/{messageId}.
3. Test notificationclick -> clients.openWindow -> native app on the real phone.
4. If it fails, test a tiny same-origin relay, separately automatic redirect and
   owner-tapped navigation. Keep the exact PWA destination available as fallback.
5. Assess Declarative Web Push compatibility, reliability and actual benefit;
   migration is optional.
6. Preserve the no-native and invalid-signature PWA path.

## Real-device acceptance matrix

Record lock state; native cold/background/foreground; PWA cold/background;
exact message focus; behavior after native update; native absent; signature
expired/invalid; authentication required and safe PWA fallback. Record OS,
signing/build identity and exact observations. Theoretical API support, browser
emulation, compilation and isolated fixtures do not pass this matrix.

## Owner references (not yet researched in this phase)

- https://developer.apple.com/documentation/xcode/defining-a-custom-url-scheme-for-your-app
- https://webkit.org/blog/13878/
- https://webkit.org/blog/16535/meet-declarative-web-push/
- https://bugs.webkit.org/show_bug.cgi?id=268797
- https://developer.mozilla.org/en-US/docs/Web/API/Clients/openWindow

## Step 1 performed (2026-12-04)

- Owner reports iOS 27.2.1 and existing PWA working normally; this is not a pass
  for each lock/cold/background matrix scenario.
- Inspected public/service-worker.js, src/mobile/push.ts, watchNotificationRoute.ts,
  bridgeNotificationRoute.ts, native scene handling and the Host static server.
- Existing production notification clicks permit only same-origin /mobile and
  /mobile/notifications. A custom scheme would currently fall back to /mobile.
- Current native bundle has no URL-scheme registration/cold or warm URL handler.
- Host uses its existing static ServeDir; no new resident service is required for
  a tiny same-origin probe. No production worker, subscription, signing setup or
  installed Host file has been modified during this inspection.
- The next minimal trial should isolate direct SW openWindow, automatic relay
  and user-tapped relay, keeping the PWA route. Test notifications must be marked
  synthetic; local-notification click testing does not prove remote push arrival.

WebKit's Declarative Web Push article describes declarative display/navigation
and a fallback when optional worker code fails; it does not establish native
scheme launching on this phone. Bug 268797 remains a reported notificationclick
issue, not a confirmed cause on the owner's device. No formal migration chosen.
Native URL registration and the physical trial remain to be executed after the
UI development/verification problem is resolved. No theoretical PASS recorded.
