#Requires -Version 7.2
param([Parameter(Mandatory)][string]$FixtureDirectory,[string]$NodeExecutable='D:/apps/AI Work Router/browser-executor-node.exe')
$ErrorActionPreference='Stop'
$source=Join-Path $PSScriptRoot '../tools/agbrio-control/export-running-conversations.ps1'
$reader=Join-Path $PSScriptRoot '../tools/agbrio-control/read-update-active.mjs'
$storage=Join-Path $FixtureDirectory 'storage';New-Item -ItemType Directory -Path (Join-Path $storage 'AIWorkRouter/data') -Force|Out-Null
Copy-Item -LiteralPath (Join-Path $FixtureDirectory 'router.db') -Destination (Join-Path $storage 'AIWorkRouter/data/router.db')
$prior=$env:CODEX_HOME
try{
 $env:CODEX_HOME=Join-Path $FixtureDirectory 'home';$output=Join-Path $FixtureDirectory 'export.json'
 $global:LASTEXITCODE=0;$lines=& $source -StorageRoot $storage -Reader $reader -NodeExecutable $NodeExecutable -OutputFile $output
 $value=($lines -join "`n")|ConvertFrom-Json
 if(!$value.exportSucceeded -or $value.runningConversations.Count -ne 9 -or $LASTEXITCODE -ne 0){throw 'Actual standalone export failed'}
 $bytes=[IO.File]::ReadAllBytes($output);$saved=([Text.UTF8Encoding]::new($false,$true).GetString($bytes))|ConvertFrom-Json
 if($bytes[0] -eq 239 -or $saved.conversations.Count -ne 9 -or @($saved.conversations|Where-Object {$_.provider -eq 'ANTIGRAVITY'}).Count -ne 2){throw 'UTF-8 file lost provider IDs'}
 if(@($saved.conversations|Where-Object {$_.provider -eq 'ANTIGRAVITY' -and $_.label -eq 'AGY 中文测试'}).Count -ne 2){throw 'Chinese label encoding changed'}
 $before=(Get-FileHash -LiteralPath $output).Hash
 $lines=& $source -StorageRoot $storage -Reader $reader -NodeExecutable $NodeExecutable -OutputFile $output
 $failed=($lines -join "`n")|ConvertFrom-Json
 if($failed.exportSucceeded -or $LASTEXITCODE -ne 0 -or (Get-FileHash -LiteralPath $output).Hash -cne $before){throw 'Write failure became process failure or overwrote an existing export'}
 $lines=& $source -StorageRoot $storage -Reader (Join-Path $FixtureDirectory 'missing-reader.mjs') -NodeExecutable $NodeExecutable -OutputFile (Join-Path $FixtureDirectory 'never-created.json')
 $failed=($lines -join "`n")|ConvertFrom-Json
 if($failed.exportSucceeded -or $LASTEXITCODE -ne 0 -or (Test-Path -LiteralPath (Join-Path $FixtureDirectory 'never-created.json'))){throw 'Read failure became process failure or saved misleading export'}
 'STANDALONE_EXPORT_BOTH_PROVIDERS_UTF8_READ_WRITE_FAILURE_NONBLOCKING_PASS'
}finally{$env:CODEX_HOME=$prior}
