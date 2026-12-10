# Native iOS retired — 2026-12-04

Owner decision: cancel the complete native iOS effort, remove all related
packages/versions and return to the existing full PWA. This supersedes the
UIKit, native + PWA handoff and future IPA distribution briefs.

- Retire `clients/ios` and its dedicated integration tests/device tools.
- Remove the optional native-app notification setting, scheme relay and worker
  routing. Restore the PWA files to their pre-handoff versions without reverting
  unrelated work. The restored Service Worker hash matches installed rc.205.
- Preserve PWA login, Web Push subscriptions, ordinary notification navigation,
  agent interactions and desktop board-registry fixes. No Host restart is needed
  to keep using the currently installed PWA.
- Quarantine all active local iPhone packages, native device tooling and the
  uninstalled rc.207 native-handoff candidate under the owner's exact-Move policy.
  Do not offer the cancelled update wrapper or old IPA again. Historical Git
  commits are retained; no repository history is rewritten.
- GitHub release metadata was checked: no `.ipa` assets were published.
- At retirement the previous iPhone was not connected over USB. Its installed
  `Agbrio 预览` app could not be removed or its PWA visually verified in this
  session. The owner can delete that native app and continue using the existing
  Safari-installed PWA. Do not remove the PWA or recreate its push subscription.

Local quarantine: `D:/desktop/临时处理/_trash/20261204/01a22f5c/ios-native-cancelled`.
Same-volume moves do not free disk space; the owner empties `_trash`.

Completion checks: TypeScript and production PWA build passed; 46 PWA/workbench
regressions passed. Built JavaScript has no native scheme/relay/settings references.
40 dedicated source/test files and 8 artifact roots/files were quarantined,
including 10 remaining active IPA copies (556,269,918 logical bytes in total).
Earlier retired versions were already under `_trash`. Shared signing material,
other apps' SDKs/AltStore and the running Host were preserved. Mobile uninstall
and current phone visual confirmation remain owner steps while the device is offline.

Knowledge receipt: Level 0, explicit project cancellation with clear scope;
no Candidate because this changes Agbrio's product scope, not a cross-project rule.
