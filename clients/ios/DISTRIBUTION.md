# iOS distribution and update scope

Authority: latest owner brief in PRODUCT.md. P0 native reliability, fidelity and
PWA notification handoff precede distribution implementation. This note is a
bounded compatibility assessment, not a published source or approved release.

## Current engineering facts

- clients/ios/build.py builds/verifies arm64 iPhoneOS IPA locally on Windows from
  the existing owner compiler/SDK. Its build receipt records version/build, byte
  size, SHA-256, minimum OS and native source identities. Code-page integrity is
  not an Apple provisioning signature. Users must sign with their own tools.
- The exact preview bundle identifier is stable; AltStore adds the signing-team
  suffix on this phone. Do not hardcode this owner's signed suffix into routes,
  source JSON or authentication. Preserve configuration and local data by cover
  installation with the same Apple ID/tool; never tell users to uninstall first.
- Existing .github/workflows/windows-alpha.yml and released-installer.yml build
  and validate Windows artifacts. There is no iOS source/release job today.
  Reuse repository Releases later, not the Windows installer pipeline's version
  assumptions. Do not assume hosted Windows runners own our local SDK/compiler.

## P1 delivery shape and required checks

After P0 stability: publish exact verified IPA plus checksum and changelog in a
GitHub Release, then update the stable Source JSON only after download/readback.
Keep development previews away from the stable source; use a staging source for
installation/update tests. Do not expose every internal build publicly.

Use the current Classic schema, not PAL/notarized marketplace metadata:
apps[].bundleIdentifier and versions[] with version, buildVersion, date,
localizedDescription, downloadURL, size and minOSVersion. Ensure version/build
match the IPA and newest supported entry is first. Include appPermissions with
the IPA's exact entitlements/privacy usage strings; Classic checks them against
the downloaded package and rejects mismatches. Do not invent a checksum key
and claim the clients enforce it; retain SHA-256 in release/build artifacts and
check the exact client schema before adding a supported integrity field.

SideStore documents compatibility with AltStore Sources. That does not prove
this IPA installs, updates or renews there. Existing AltStore cover updates on
the owner's phone are the working self-use baseline. Remote AltServer and
SideStore remain candidates, not selected replacements for that baseline.

Before selecting/recommending a wider distribution tool, physically test first
installation, independent Apple IDs, free-signing expiry/recovery, cover updates,
retained pairing/drafts/receipts, PWA subscription independence, re-signing and
deep links, supported backend versions and failed-install recovery. Check the
then-current free signing lifetime/app limits, remote service dependencies and
SideStore VPN compatibility with Shadowrocket. Do not change the owner's VPN,
account, signing configuration or install a replacement tool for this assessment.
Never promise fully silent updates or guaranteed background signature renewal.

P2: optional version/changelog/update hints only if needed. Agbrio never signs or
installs its own IPA; no parallel updater or dedicated download server.

## Official references checked 2026-12-04

- https://faq.altstore.io/developers/make-a-source
- https://faq.altstore.io/developers/updating-apps
- https://sidestore.io/
- https://docs.sidestore.io/docs/advanced/app-sources

Knowledge receipt: Level 0 for executing the explicit phased owner decision;
tool selection is deferred. No Candidate: these are project-specific scope and
release gates, not a new validated cross-project method.
