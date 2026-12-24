param([string]$FixtureDirectory='D:/desktop/临时处理/t-agbrio-patrol-chain_01a26e79')
$ErrorActionPreference='Stop'
$dir=Join-Path $FixtureDirectory ('encoding-'+[guid]::NewGuid())
$null=New-Item -ItemType Directory -Path $dir
$Control=Join-Path $dir 'control.ps1';$ConfigurationFile=Join-Path $dir 'config.json'
@'
param($Command)
$OutputEncoding=[Text.UTF8Encoding]::new($false);[Console]::OutputEncoding=$OutputEncoding
if($Command -eq 'Malformed'){[Console]::Error.WriteLine('original stderr');[Console]::Write('{"alerts":[{"line":"invalid"n"value"}]}');exit 0}
if($Command -eq 'Rejected'){'{"errorCode":"PRODUCTION_MONITOR_CONFIG_INVALID","state":"NOT_SENT"}';exit 1}
@{alerts=@(@{line="主攻节点到点，须核对 `"n`" 与中文`n第二行；字面反斜线 \n"})}|ConvertTo-Json -Depth 5 -Compress
'@|Set-Content -LiteralPath $Control -Encoding utf8NoBOM
$source=(Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../tools/agbrio-control/configure-chain-patrol.ps1')).Path
$driver=Join-Path $dir 'driver.ps1'
@'
param($Source,$Control,$ConfigurationFile)
$ErrorActionPreference='Stop'
$tree=[Management.Automation.Language.Parser]::ParseFile($Source,[ref]$null,[ref]$null)
$fn=$tree.Find({param($n)$n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Read-Cli'},$true)
. ([scriptblock]::Create($fn.Extent.Text))
$prior=[Console]::OutputEncoding
try{
 [Console]::OutputEncoding=[Text.Encoding]::GetEncoding(936)
 $read=Read-Cli 'PatrolStatus'
 $expected="主攻节点到点，须核对 `"n`" 与中文`n第二行；字面反斜线 \n"
 if($read.alerts[0].line -cne $expected){throw 'UTF-8 JSON text/escapes corrupted by CP936'}
 if([Console]::OutputEncoding.CodePage -ne 936){throw 'Helper changed the caller console encoding'}
 $caught=$false
 try{$null=Read-Cli 'Malformed'}catch{$caught=$_.Exception.Message.StartsWith('CHAIN_PATROL_CLI_JSON_INVALID: Malformed')}
 if(!$caught){throw 'Malformed JSON silently accepted'}
 $caught=$false
 try{$null=Read-Cli 'Rejected'}catch{$caught=$_.Exception.Message.Contains('PRODUCTION_MONITOR_CONFIG_INVALID')}
 if(!$caught){throw 'Native config rejection code was swallowed'}
 $evidence=@(Get-ChildItem -LiteralPath (Split-Path -Parent $ConfigurationFile) -Directory -Filter 'cli-read-failure-*')
 if($evidence.Count -lt 1 -or !(Test-Path -LiteralPath (Join-Path $evidence[-1].FullName 'stdout.txt'))){throw 'Original failed output not retained'}
 'UTF8_CP936_JSON_QUOTES_NEWLINES_AND_STRICT_FAILURE_PASS'
}finally{[Console]::OutputEncoding=$prior}
'@|Set-Content -LiteralPath $driver -Encoding utf8NoBOM
& pwsh -NoProfile -File $driver -Source $source -Control $Control -ConfigurationFile $ConfigurationFile
if($LASTEXITCODE -ne 0){throw 'Native PowerShell encoding regression failed'}
$gitRoot=Split-Path -Parent (Split-Path -Parent (Get-Command git.exe).Source)
$bash=Join-Path $gitRoot 'bin/bash.exe'
$command='pwsh -NoProfile -File "{0}" -Source "{1}" -Control "{2}" -ConfigurationFile "{3}"' -f $driver.Replace('\','/'),$source.Replace('\','/'),$Control.Replace('\','/'),$ConfigurationFile.Replace('\','/')
& $bash -lc $command
if($LASTEXITCODE -ne 0){throw 'Git Bash encoding regression failed'}
'GIT_BASH_AND_NATIVE_POWERSHELL_READONLY_ENCODING_PASS'
