# Free native iPhone client + existing PWA push — owner brief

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
