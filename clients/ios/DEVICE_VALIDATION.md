## Latest device checkpoint 2026-12-04

The owner made the unlocked/trusted phone available. Readback confirmed native
0.2.18 / 21, then AltStore cover-install confirmed 0.2.19 / 22. UIKit compiler
output is not visual acceptance. 0.2.20 / 23 was subsequently cover-installed;
0.2.21 / 24 and final 0.2.22 / 25 were subsequently cover-installed and read back.
The 63 affected native/PWA regressions passed; compilation/package integrity
passed. Installation and final screenshots are recorded below when observed.

Observed 0.2.19: the board's original header and three tabs are visible below
the native navigation bar; UI-resource and motion tabs opened. Back to directory
and re-entry retained motion selection. No approval, refresh/retry-save button or
business message was used. Native to-do rows were observed as distinct source,
body/context/next-step and actions; a follow-up layout correction follows the
PWA's outlined card, three-line preview and action beside the body.
0.2.20 also exposed a failed cold-start read incorrectly presented as no tasks.
0.2.21 distinguishes incomplete/error/confirmed-empty states and retains the
badge on incomplete/error reads, without changing the polling frequency.
Its developer `todo` launch fixture reuses AGTodoCell with static long text and
local-only button actions; it never loads an account or sends server commands.
On 0.2.22 the actual UIKit cell was observed with a long title, three-line body,
retained context/next step, two adjacent actions and a one-action second card.
The final button hugging fix prevents the single action from stretching across
the card and unnecessarily squeezing its text. This is controlled static data,
not a claim that a live failed send/permission/dismissal was resolved.
The fixture button opened its local-only alert on the phone. Normal launch then
restored the real app. Overview showed native 0.2.22, running desktop rc.205 and
actual connection/watch readings without quota duplicates. Usage separately
showed Codex/Claude windows and unavailable AGY. Back from both pages worked.
The exact maintenance conversation was filtered/opened read-only: its navigation
bar had no duplicate options button; the composer retained its options control.

Evidence retained outside Git in the device tool root: `todo-0222-fixture.png`,
`todo-0222-local-action.png`, `overview-0222-first.png`, `usage-0222-first.png`,
`own-chat-options-0222.png` and the 0.2.19 board tab/return frames. The static
fixture is not live provider acceptance. No business message, dismissal, approval,
notification setting, email or remote cache cleanup was submitted.

Cleanup: 30 exact disposable artifact targets (168,573,542 logical bytes) moved
to the designated D `_trash/20261204/01a22f5c/ios-parity-0222` quarantine; a
same-volume move frees zero bytes. Retained 0.2.22 deliverables, 0.2.18 recovery,
current rc.207 signed package/preflight, source and selected evidence. Temporary
Ego space closed, its localhost preference restored off and its Vite server
stopped. Only the separate probe's three files were moved from installed dist;
the production PWA service worker and installed Host were untouched.

Earlier 0.2.14 reproduced a Back-transition NSRangeException. Outgoing grouped
and flat table data now release together after disappearance. 0.2.15 and 0.2.17
Back checks passed. Inline short form typing/Done without Save was checked;
reopening retained the original server value. Reused accessory switches were
cleared, and 0.2.17 ordinary link rows no longer carried a ghost switch.
0.2.16 flat notification controls were observed without toggling or test email.

Board directory is still refused by installed desktop rc.205. Signed rc.207's
registry fix remains uninstalled. All mutation flows, interrupted-network history,
larger text and full visual parity are not accepted. See PUSH_VALIDATION.md for
the separately bounded notification trials. No device control remains running
between the one-shot CLI commands.

### Historical preparation notes (superseded by the checkpoint above)

Prepared build 0.2.14 / 17 had not been installed or visually checked at that time.
It includes the 0.2.13 changes below plus serialized latest/older history reads,
revision acceptance only after a successful history page and visible history
read errors. Late read completions do not schedule more work after leaving the
page/backgrounding. Phone/network failure and rapid-pagination checks remain open.
The native navigation intent now survives a presented confirmation instead of
being silently discarded. OS-level link dispatch/anchoring remains unverified.
The latest owner brief accepts native + full PWA coexistence, superseding the
single-app-only request. Resume the isolated handoff trial when phone use is
available; APNs is outside scope. Probe worker unit checks cover rejected native
URLs and exact PWA fallback, not actual iOS notification delivery.

Previous prepared build 0.2.13 / 16 has not been installed or visually checked.
The owner has reserved the phone; do not use it until made available. This build
adds inline short/secret/integer form editing, integer validation, category header
wrapping at larger text sizes, actual nested Overview readings and visible-page
refresh guards. Windows compilation/package checks and the 23 affected regressions
are separate from the pending keyboard/scroll/Back/large-text physical checks.

The last phone cover update was 0.2.12 / 15. Its real Foundation route-validation
fixture passed ten parser/rejection cases, but did not prove iOS URL dispatch,
authenticated message anchoring or notification delivery. The PWA probe observed
existing notification permission = granted; no synthetic notification was issued.
The owner temporarily rejected retaining a PWA; the later coexistence brief above
supersedes that direction. APNs is no longer a dependency for this stage.

Phone build 0.2.11 / 14 was physically inspected for category entry, flat
Overview/Usage, chat/history, management, pending-task listing and the configured
HTTPS board. A developer-only static launch fixture reuses the actual document
reader: Markdown/table/code rendering, nested document and Native Back were
observed; spacing and duplicate actions were corrected and rechecked. Real file
authorization and all mutation flows are not signed off by this fixture. The
Settings navigation authority is the latest owner correction in PRODUCT.md.
Package: build-0211/Agbrio-iPhone-0.2.11-preview.ipa, SHA-256
965f91a1a9c4b6112772871b9a08deaa2043283195d14533ac55c6f891c857bc.

# Physical-device development loop

Owner brief, 2026-12-04: establish real UIKit observation and interaction on the
owner's USB iPhone, before continuing broad interface restoration. Preserve the
incumbent PWA's content, layout hierarchy and interactions. A build, CLI help or
PWA capture is not native visual acceptance.

## Physical results, 2026-12-04

The owner connected/unlocked/trusted the USB iPhone. Readback confirmed iPhone17,2,
iOS 27.2.1 / 24B156, Developer Mode enabled, portrait 1320 × 2868 pixels / 3×.
The initial zero-device result below is historical, resolved by the connection.

Verified on that phone:

- USB discovery, exact signed Agbrio bundle discovery (AltStore adds its signing
  suffix; do not use the unmodified build identifier to launch).
- On-demand CoreDevice tunnel and first DDI auto-mount; no privileged resident
  tunnel, Mac or paid developer membership. The DDI/cache remains a development
  dependency; no replace/unmount/reboot operation was performed.
- Real UIKit screenshots; portrait normalized Indigo HID tap, swipe and long
  press. Universal HID ASCII typing worked in the search field; the existing
  Chinese keyboard required committing its candidate before search matched.
- Exact Agbrio process termination checked by process disappearance, followed
  by launch. No other app was terminated.
- Three free-Apple-ID signing/cover-install cycles through the existing phone
  AltStore 2.3.3 + computer AltServer, without extracting signing credentials or
  requesting manual installation. Readback: 0.2.3/6 → 0.2.4/7 → 0.2.5/8.
- Existing pairing/session remained usable after updates. We staged each IPA in
  Agbrio's own `/Documents/`, opened AltStore → My Apps → + → On My iPhone →
  Agbrio preview, and selected the exact new file. No PikPak data was changed.
- Agbrio-only live syslog and the exact newly reproduced Agbrio crash report.
  Live logging was stopped. No crash erase/flush, full-device log or backup pull.
- Actual correction loop: capture 0.2.1's square avatars and Settings crash;
  build/sign/install 0.2.3, observe rounded avatars and working Settings/quota;
  observe the 1970 quota date and search losing focus; correct seconds handling
  and preserve the table header; deploy 0.2.4, observe correct year and working
  keyboard/search across refresh. 0.2.5 then added the owner's grouped Settings.

0.2.5 Settings was inspected collapsed, with Usage expanded, and after the quick
guide switched to Connections (closing Usage). All seven existing categories and
their original action closures remain. This is specific physical evidence,
not full PWA/native parity, every settings mutation or owner aesthetic acceptance.

Short video/recording, landscape touch, Unicode HID input, and behavior after
signing expiry or renewed Apple login are NOT verified. Upstream documents video
support, but do not label it passed. No continuous viewer was needed this round.
Desktop Computer Use's native pipe was unavailable; phone HID/file picker
provided the working signing path. First-time account/security prompts, if any,
remain owner actions. Never blindly retry an uncertain install.

## Retained local evidence

`D:/desktop/临时处理/Agbrio_iOS真机验证_1204/` retains the isolated venv, developer
image/cache/state, final package, crash evidence and a small before/after set.
Screenshots, app metadata, identifiers and pairing records stay out of Git and
external services. Incidental Home Screen pictures were moved out of validation
materials to the owner's exact-path trash; no unrelated app was opened.

The initial 0.2.5 package was `build-025-r2/Agbrio-iPhone-0.2.5-preview.ipa`,
SHA-256 `169be8b02c0e4900c029e1993433cbcdcf89d829bd5d4e4cfbb2feefe2ea4aec`.
The ad-hoc build is re-signed on-device by AltStore; do not claim its original IPA
hash is the hash of the re-signed installed executable.

## Historical initial host probe

- Windows Python 3.12.13; isolated pymobiledevice3 11.69.1 installed and executed.
- USB enumeration (`usbmux list --usb`) returned zero devices. Windows PnP also
  showed no iPhone during the probe. Actual phone model/OS remain unverified;
  the owner reports iOS 27.2.1.
- No real screenshot, touch, installation, launch, crash retrieval or UI
  modification/deployment loop has passed yet. The dependency is connecting,
  unlocking and trusting the physical phone; do not infer tool incompatibility.
- Existing 0.2.2 IPA has no embedded provisioning profile. Its ad-hoc integrity
  signature does not establish installability. Free Apple ID re-signing through
  the existing AltStore/AltServer must be validated separately. Do not extract
  account passwords, certificates, tokens or private signing stores.

Prototype tooling and local-only receipts are outside the repository at
`D:/desktop/临时处理/Agbrio_iOS真机验证_1204/`:

- `venv/`, `requirements.lock`: isolated pinned dependencies.
- `pmd-local.py`: version-checked upstream CLI entry point, process-local D-drive
  state/temp redirection. No global home/profile changes or resident service.
- `host-probe.json`: measured enumeration result and explicit unverified stages.
- `upstream-skill/`: upstream operator guidance, not a newly installed global skill.

The empty-device probe took 0.874 seconds, sampled peak summed process-tree RSS
71.78 MiB and CPU 0.594 seconds (50 ms sampling). Shared pages can be counted more
than once. These are discovery-only measurements, not mirroring/touch benchmarks.

## Daily verification order

1. Enumerate the USB device. If several are present, select the owner's exact
   identifier privately and pin every subsequent command to it. Keep IDs and
   pairing records out of Git and reports.
2. Read only required device version, Developer Mode, DDI status and the exact
   Agbrio application's installation metadata. Do not dump unrelated app lists.
   Use existing developer services first. Any required system trust/security
   confirmation remains a real owner action; never erase/unpair/reboot the phone
   or replace an existing developer image to resolve an assumed prerequisite.
3. Launch only the verified Agbrio bundle, initially without killing the existing
   instance. Capture and view its real screen. Do not capture unrelated surfaces;
   incidental private information stays outside Git/external services.
4. Check display size and orientation before touch. Upstream universal HID uses
   coordinates 0..65535 in native panel orientation, not screenshot pixels.
   Verify one reversible navigation tap, screenshot, swipe, screenshot. Stop
   immediately if another app, a lock screen or unrelated system prompt appears.
5. Test installation only after validating an owner-provisioned replacement and
   the retained app identity/data. Reuse AltStore/AltServer without uninstalling
   the working app or revoking profiles. Installation and free re-signing are
   separate gates; record any unavoidable security/account prompt.
6. Make one bounded actual Agbrio UI correction from observed evidence, build to
   a new D output directory, re-sign/update, relaunch, inspect and interact again.
   Record before/after screenshots and outcomes. No production test sends,
   approvals, task replay or UNKNOWN recovery to exercise UI.

Prefer a static screenshot per check. Start loopback-only, audio/clipboard-off
mirroring only for a specific dynamic check; stop it and all owned helper
processes afterwards. Never change accessibility, device-wide display settings,
or clipboard contents as an incidental viewer feature. No camera/microphone use,
cloud Mac, VM, paid signing service or extra MCP server is required by this plan.

The thin maintained CLI entry is [tools/device_cli.py](tools/device_cli.py), with
[pinned dependencies](tools/requirements-device.lock). The original task-local
shim is superseded by this entry. No new MCP server or UIKit simulation is used.
Record actual capabilities, errors, elapsed time, resources, signing dependency
and remaining owner-only confirmations. UI restoration is followed by the
separate physical PWA push/deep-link work in [PUSH_VALIDATION.md](PUSH_VALIDATION.md).

## Upstream references checked

- [Screen mirroring and control](https://doronz88.github.io/pymobiledevice3/latest/guides/screen-mirroring/)
- [Agent operator skill](https://github.com/doronz88/pymobiledevice3/blob/a49b9e77707b5f47083b14c5f50c2b55b16b8240/.codex/skills/pymobiledevice3-device-operator/SKILL.md)

Upstream documents iOS 27+ display/control and Windows support. Those claims
determine what to try; they are not a physical acceptance receipt for this phone.

## Reuse the CLI

Run from the repository with the retained isolated interpreter:

```powershell
$toolRoot = 'D:/desktop/临时处理/Agbrio_iOS真机验证_1204'
$devicePython = Join-Path $toolRoot 'venv/Scripts/python.exe'
$entry = 'clients/ios/tools/device_cli.py'
& $devicePython $entry --tool-root $toolRoot usbmux list --usb
# Privately set PYMOBILEDEVICE3_UDID to the selected returned USB identifier.
& $devicePython $entry --tool-root $toolRoot amfi developer-mode-status
& $devicePython $entry --tool-root $toolRoot mounter list
# If needed and owner-authorized: mounter auto-mount (never --replace by default).
& $devicePython $entry --tool-root $toolRoot developer core-device get-display-info
# Privately discover/verify Agbrio's signed identifier as $agbrioBundle.
& $devicePython $entry --tool-root $toolRoot developer core-device launch-application $agbrioBundle --no-kill-existing
& $devicePython $entry --tool-root $toolRoot developer core-device screen-capture screenshot (Join-Path $toolRoot 'check.png')
```

After viewing the current Agbrio screenshot, `developer core-device hid tap X Y`
and `hid drag X1 Y1 X2 Y2 --duration 0.4` use **0..1** coordinates in native
orientation. `hid tap X Y --hold 0.8` is long press. `universal-hid-service tap`
uses **0..65535**, a different contract; do not mix them. The latter and ASCII
`type` briefly open a media authentication session and close it on exit. Prefer
Indigo tap/swipe (no media stream). Never persist a viewer/clipboard sync or drive
another app after an unexpected navigation/crash. The CLI is not a scope sandbox.

For a fresh tool root, put uv cache and TEMP/TMP on D, create a Python 3.12 venv,
then `uv pip sync --python <venv-python> clients/ios/tools/requirements-device.lock`.
No global package install or user/provider home redirection. The runner's narrow
process-local cache-root compatibility seam is pinned to 11.69.1; recheck it on
upstream upgrades. USB listing output can contain private identifiers: filter it
before reporting and never commit it. Avoid parsing arbitrary full app metadata
from the pretty CLI: one existing system copyright string produced invalid JSON
escapes. Capture/filter the needed signed ID, then query that exact app only.

## Cost and lifecycle measurements

- Initial compile/package: about 5 seconds on this installed Windows SDK/compiler.
- First DDI acquisition/personalization/mount: about 30 seconds in this run;
  later commands reused it. Availability/network can change this.
- Signing and installed-version confirmation: roughly 40–50 seconds per update,
  including observation/readback waits; no paid service or manual phone step.
- Measured one-shot HID collapse: 3.070 s wall, 2.312 CPU s; screenshot: 3.105 s
  wall, 2.125 CPU s. Both sampled peak summed process-tree RSS about 122.6 MiB.
  These are host CLI/launcher measurements, not phone CPU or app memory; shared
  pages may be counted twice. A 50 ms sampler was used; see local metrics receipt.
- No persistent video/tunnel/log process is needed for static development.
  End any owned stream, release the phone and retain only necessary local proof.
