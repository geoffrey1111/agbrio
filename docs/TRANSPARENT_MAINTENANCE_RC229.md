# Transparent maintenance launch (rc.229)

Defender classified one temporary inline PowerShell recovery command as
Trojan:Win32/ClickFix.OF!MTB, resource kind CmdLine, action succeeded. The exact
classifier trigger is unconfirmed. Do not rerun/encode/rename that command,
restore its detection, disable protection or add exclusions.

Routine recovery already uses native service APIs. The optional first-time
administrator setup now uses native Windows UAC and a verified bundled -File
script. The first-run storage initializer also uses its verified bundled -File
script. Neither path uses an encoded command or execution-policy override.
Normal script policy can reject execution; that remains a failure, never bypassed.
No new daemon, poller or background elevation is added. Existing recovery gates,
cooldown, privacy, OAuth and original delivery protections remain.

The setup resource is checked before elevation. Paths with spaces/apostrophes and
Unicode remain literal arguments. The storage helper remains off-system-drive;
its actual first-run path is exercised only in an isolated D-drive fixture.

The earlier rc.228 package and direct wrapper passed targeted Defender scans.
This does not clear the prior command-line detection or guarantee future behavior
will never be detected. rc.229 gets fresh package/byte/signature checks and a
separate targeted scan. No real privileged setup is run merely as a test.

The approved native cloudflared rotating log directory is configured for the
next service start; its rollback remains in runtime/postinstall-rc228. No healthy
restart was made to enable logs. The bridge was later confirmed healthy through
its real remote MCP endpoint, without rerunning the blocked command.

Includes the post-install and false-ready fixes described in POSTINSTALL_RC227.md
and TUNNEL_FALSE_READY_RC228.md. Manager installs using the unchanged direct
Force/no-backup/no-idle-gate flow; no task replay.

Knowledge receipt: Level 1 METHOD-VALIDATION-001; distinguish static file scans,
blocked command behavior and actual endpoint recovery. Project-specific rules,
no cross-project capture.

Validation: two setup path/resource-pin tests passed; 26 existing focused queue,
watch, local-control and tunnel checks passed. One actual isolated D-drive storage
bootstrap test exercised the new plain-file launch twice successfully, preserving
provider-home variables. No real administrator setup or service restart was run
as a test. Native COM initialization is balanced on the setup worker thread, as
recommended by ShellExecuteExW documentation. CLI contract/UTF-8 and one-read
post-install tests also passed.
