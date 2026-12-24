# Current owner decision (2026-12-05, supersedes historical idle/backup rules below)

The maintained updater is now a direct manual installer: no idle wait, backup,
task checkpoint, rollback or automatic task resume. Explicit Force may close
only the verified installed Host PID when the old busy guard refuses. Keep the
signed package/native hashes, exact installed image/version, exclusive updater
lock and one Start plus read-only readiness reconciliation. See
[Continue and queue](CONTINUE_AND_QUEUE.md). Previous sections document history,
not additional installation gates for the owner's current direct update.

# Windows local package and updater contract

This is the Starling-specific source of truth for preparing and handing the owner
a local update. Read it before every package, wrapper change, or update diagnosis.
Public release/push remains separately authorized. An agent hosted by Starling must
not stop/restart its own Host; use the independent owner-run pinned wrapper.

## Build and prove before handing over a command

1. Read AGENTS.md and live Git/runtime state. Preserve parallel WIP and native
   identities, OAuth, queue and UNKNOWN fences. Do not send business test prompts.
2. Check D/E space before expensive work; below 3 GB stop. Keep task temporary
   files, build cache, application data and update backups on D; native provider
   authentication homes are not globally redirected.
   The signed builder sets `bundle.useLocalToolsDir=true` so WiX/NSIS tools use
   the selected Cargo target's `.tauri` directory. Do not repair shared tool
   caches or change global LOCALAPPDATA to prepare this package.
3. Build the matching version-stamped frontend snapshot and complete native
   package with scripts/build-signed-update.ps1 and protected signing material.
   Pass the Desktop Code engine executable via `-ClaudeEngine` or
   `AGBRIO_CLAUDE_ENGINE`. The build runs `scripts/test-claude-plugin.ps1`
   before signing. Check the extracted plugin with the same script using
   `-Engine` and `-PluginDirectory`, and compare the module and engine hashes
   with `claude-plugin-validation.json`. Node fixtures alone miss SDK load errors.
   Never print signing secrets, overwrite an existing release directory or publish.
4. Verify the exact installer signature and a tampered negative; extract NSIS
   native bytes and compare with the build, allowing only the documented bundle
   marker. Pin the extracted native hash, not an assumed build hash.
5. Generate the wrapper and helpers from maintained tools/agbrio-control sources,
   never from memory or hand-copied old fragments. Pin installer/helper/layout/native
   SHA256 and version. Parse all scripts, run affected regressions and the entire
   wrapper -ValidateOnly. Record required/available bytes and stopped=false.
6. Preserve one final command, the current signed package, recovery backup and
   verification evidence. Earlier build/test success is not installation acceptance.

## Optional Claude reconnection

From rc.257, an owner can add `-ConnectClaudePlugin` to the generated command.
After a new installation and verified Host readiness, the pinned CLI invokes the
same desktop action once with the new instance ID. The updater prints its request
ID and reports `claudePlugin` separately. UNCONFIRMED requires reconciliation
without repeating the update. ValidateOnly and verified-existing paths perform
no connection action. This option does not enable recurring renewal.
See [owner CLI](../tools/agbrio-control/README.md#claude-plugin-connection-on-windows)
for existing session reload and the opt-in switch. Run
`scripts/test-update-claude.ps1` alongside the other updater fixtures.

## Runtime state machine

Preflight -> list/wait for idle turns -> exact-instance atomic idle stop -> D backup -> stopped-Host data preparation ->
install -> verify installed hash/version -> INSTALLED_AWAITING_READINESS -> one
Start request -> read-only Status reconciliation -> INSTALLED_AND_RUNNING.

- Capacity, leftovers and lock conflicts must fail BEFORE asking Host to stop.
- Busy-turn and native-decision guards must also veto before stop. Use the pinned
  candidate owner CLI, store pre/post task snapshots, and require the explicit
  idle-window confirmation for legacy Hosts lacking the atomic guard. Never
  force or silently retry a refused stop. See UPGRADE_INTERRUPTION.md.
- Copy and hash verification require visible stage/count progress. Recheck Host
  during verification and before any filesystem switch; retain cancelled copies
  through exact Move to the owner's trash, never overwrite an unreviewed target.
- Start is a write. An unconfirmed acknowledgement must NEVER cause a second
  launch, reinstall, automatic rollback, task continuation or message replay.
- After one Start, reconcile only Status for up to 180 seconds. Confirm RUNNING,
  target appVersion and that the reported PID is the exact installed image.
- If readiness is still unavailable, retain installation-verified.json and report
  INSTALLED_HOST_READINESS_UNCONFIRMED. Say that installation bytes were verified
  and startup remains unconfirmed; do not label this an installation failure.
- A later read-only check may record VERIFIED_AFTER_START_UNCONFIRMED with its own
  observedAt. Never backdate readiness or claim original task continuation.
- Wrong version, wrong process or wrong hash is not success. Do not weaken these
  checks to silence errors, increase privileges, force-kill providers or retry writes.

## Required regressions and receipts

Run scripts/test-update-readiness.ps1 for delayed pipe readiness, exactly one
Start, wrong-version rejection, wrong-image rejection and honest timeout reporting.
Run scripts/test-storage-layout.ps1 when migration/layout changes. Keep protocol
and signature gates appropriate to the changed component; never run paid inference
or unrelated business tests merely to validate packaging.

At handoff distinguish source, signed package, installed bytes, running readiness
and actual user UI acceptance. Current backups belong under the D storage root's
updates/backups, not the legacy C profile. Cleanup is exact Move-only; preserve
recovery, evidence, genuine dependencies and others' WIP.

## Incident 2026-12-02 rc196

The owner wrapper reported APP_CONTROL_START_UNCONFIRMED. Installed native SHA256
matched rc196, and a later exact CLI Status confirmed rc196 RUNNING. The original
CLI readiness window was 30 seconds and the updater immediately treated its
nonzero Start result as a failed update. This proves a readiness/receipt handling
gap; the specific reason startup exceeded that window was not established.
The updater now reconciles read-only after uncertain Start and journals the
installed phase separately. No second launch or reinstall was used to diagnose it.

Generate every future owner wrapper with:

    pwsh tools/agbrio-control/new-local-update.ps1 -Version <pinned-version> -ReleaseDirectory <verified-release> -VerificationFile <verification.json> -DeliveryDirectory <D-delivery-folder>

The generator verifies the recorded installer/native hashes, requires signature
and native-byte proof flags, copies maintained helpers, pins their fresh hashes,
and parses the generated wrapper. Then run that wrapper with -ValidateOnly.
The generator is not the signature verifier and does not install or start Host.

## AGY independent broker handoff

For the owner-selected AGY OAuth proxy, build its locked standalone crate first
and pass its exact executable through -AgyMcpProxyExecutable together with the
frontend snapshot. The signed NSIS must contain that resource. Extract it and
compare SHA256 as well as the main native proof; a build-directory hash alone is
not bundled-resource evidence. Run proxy regressions, unauthorized real pipe/
stdio smoke, and repeat Prepare on the already-protected directory. Preparation
must write only the current-user DACL, never require audit-policy privilege.

Generate the consent-first combined command with
tools/agy-mcp-proxy/New-ProxyHandoff.ps1, using verification evidence including
proxyBundleProofPassed/proxySha256. Run its complete -ValidateOnly, which must
not start OAuth, switch native configuration or stop Host. Actual owner execution
performs consent plus read-only MCP discovery, rechecks update preflight, activates
the pinned bridge and invokes the independent updater. Installation/readiness and
proxy authorization/discovery remain distinct. OAuth/tool uncertainties are never
replayed. The real AGY model consumer still needs post-consent acceptance.

## Build-cache retirement (owner correction 2026-12-05)

After this round's affected tests, signature/tamper check, actual packaged-native
proof and pinned installer preflight pass, retire disposable Cargo targets in the
same round, before reporting the handoff. A retained installer does not depend
on its compiler target. Keep current/pending signed installers, exact native
proofs, wrappers, small test evidence, source and live recovery backups outside
the target. Preserve frontend snapshots still referenced by retained build
metadata; do not treat an entire Cargo target as necessary reproduction evidence.

Resolve the exact target and designated `_trash` paths. Recheck Cargo/rustc/NSIS
and processes referencing that target, including executable and command-line
paths; if in use, defer only that exact target without stopping any process.
Check links and preserve others' live dependencies. Exact-move the confirmed
disposable target to the designated same-drive `_trash`; never move it to E.
Report logical bytes moved separately from observed D free-space change. The
manager handles permanent trash disposal. Future builds recreate the target;
do not preserve a multigigabyte cache merely to avoid the next clean compile.

## Autonomous update requested 2026-12-03

An explicit owner request may select an autonomous update. The agent still must
not shut down Host from its own process tree. `start-independent-job.ps1` verifies
exact script/argument hashes and launches through the current user's desktop
Explorer, hidden, with a durable bootstrap receipt. First run the same job in
ValidateOnly: it must confirm package budget and the existing delegated proxy
scope/review mode, with no stop or messages. An actual job has a distinct receipt
and must never be launched twice after uncertainty.

`update-and-report.ps1` rechecks candidate live identities immediately before
stop, invokes the pinned ordinary updater once, reads Host/MCP readiness, and
compares exact originals afterward. Only independently confirmed same-turn
INTERRUPTED originals may receive one reviewed literal continue; stopped watches,
changed generation/turn, UNKNOWN, pending questions/permissions and paused/limited/
blocked goals stay untouched. Current native running or visible idle/result states
are not labelled business success. A caller-provided actual completion report is
queued once to the exact authorized manager, with original action/hash and native
row readback. It is not a live test message or proof of delivery at QUEUED.

Profile backups must never recursively follow nested Windows compatibility
junctions. Enumerate each ordinary directory without -Recurse, copy actual files,
and retain relative link paths/targets in the backup manifest. Do not elevate or
ignore unreadable ordinary files to bypass a backup failure. Verify copy lengths
and critical database/executable hashes. The capacity preflight uses the same
no-follow traversal. Run scripts/test-update-backup.ps1 before repinning helpers;
its fixtures prove that internal and external links retain metadata without
traversal, while ordinary database bytes remain identical. A failed backup before
installation retains its original attempt and is not an uncertain Start retry;
prove the old installed bytes/running version before preparing a separate attempt.
