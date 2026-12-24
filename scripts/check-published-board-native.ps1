[CmdletBinding()]
param()
$ErrorActionPreference='Stop'
$repo=(Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$evidence=Join-Path $repo 'runtime/published-board-native'
New-Item -ItemType Directory -Path $evidence -Force | Out-Null
$buildLog=Join-Path $evidence 'build.jsonl'
Push-Location $repo
try {
 & cargo test --manifest-path src-tauri/Cargo.toml --lib --features native-board-acceptance --no-run --message-format=json 1> $buildLog
 if($LASTEXITCODE -ne 0){throw 'NATIVE_PRESENTATION_TEST_BUILD_FAILED'}
 $artifacts=@(Get-Content -LiteralPath $buildLog | ForEach-Object {try {$_ | ConvertFrom-Json} catch {}} | Where-Object {$_.reason -eq 'compiler-artifact' -and $_.target.name -eq 'ai_work_router_lib' -and $_.profile.test -and $_.executable})
 if($artifacts.Count -ne 1){throw 'NATIVE_PRESENTATION_TEST_IDENTITY_UNCONFIRMED'}
 $binary=[IO.Path]::GetFullPath([string]$artifacts[0].executable)
 if([IO.Path]::GetFileName($binary) -notmatch '^ai_work_router_lib-[a-f0-9]+\.exe$'){throw 'NATIVE_PRESENTATION_TEST_IDENTITY_UNCONFIRMED'}
 & (Join-Path $PSScriptRoot 'invoke-native-lib-test.ps1') -Binary $binary -EvidenceDirectory $evidence -TestArguments @('published_boards::native_acceptance::native_published_frame_reads_presentation_but_cannot_reach_parent_or_ipc','--ignored','--exact','--nocapture')
 Copy-Item -LiteralPath (Join-Path $evidence 'test.log') -Destination (Join-Path $evidence 'proof.log')
 if($LASTEXITCODE -ne 0 -or !(Select-String -LiteralPath (Join-Path $evidence 'proof.log') -Pattern 'NATIVE_PUBLISHED_BOARD_PASS' -Quiet)){throw 'NATIVE_PRESENTATION_GATE_FAILED'}
} finally {Pop-Location}
