#Requires -Version 7.2
$ErrorActionPreference='Stop'
$tree=[Management.Automation.Language.Parser]::ParseFile((Join-Path $PSScriptRoot '../tools/agbrio-control/update-local.ps1'),[ref]$null,[ref]$null)
$fn=$tree.Find({param($n)$n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Export-UpdateActive'},$true)
. ([scriptblock]::Create($fn.Extent.Text))
$script:calls=0
$r=Export-UpdateActive -Export {$script:calls++;@{exportSucceeded=$true;exportPath='D:/isolated/active.json';runningConversations=@(@{provider='CODEX';threadId='exact';turnId='native'},@{provider='ANTIGRAVITY';threadId='antigravity:exact';turnId='managed:acp-agent:exact'});captureUnconfirmedCount=0}}
if($script:calls -ne 1 -or $r.exportedRunningConversations.Count -ne 2 -or !$r.runningConversationsExport){throw 'Export must be once, both providers, and preserve file path'}
$r=Export-UpdateActive -Export {$script:calls++;$global:LASTEXITCODE=1;@{exportSucceeded=$false;exportError='fixture read failure'}}
if($script:calls -ne 2 -or !$r.runningExportError -or $LASTEXITCODE -ne 0){throw 'Export failure became retry or process failure'}
if($tree.Extent.Text -match "Read-Control 'WatchStatus'|Read-CapturedTurnOutcomes|ReadTurnOutcomes|WATCH_STATUS_BUSY_RETRY_READ"){throw 'Old session lock or automatic post-update comparison returned'}
# Execute the actual pre-Stop code with only external effects stubbed.
$source=$tree.Extent.Text;$a=$source.IndexOf(' $before=Export-UpdateActive');$b=$source.IndexOf(' $until=', $a);$code=$source.Substring($a,$b-$a)
$running=@('fixture');$installed='0.1.35-rc.231';$script:sequence=@()
function Read-Control{param($op)if($op -ne 'Status'){throw 'Unexpected pre-export operation'};@{appVersion='0.1.35-rc.231';instanceId='fixture'}}
function Export-UpdateActive{$script:sequence+='export';@{runningExportError='fixture failure';runningConversations=@()}}
function Stop-UpdateHost{param($owner)$script:sequence+='stop'}
. ([scriptblock]::Create($code))
if(($script:sequence -join ',') -ne 'export,stop'){throw 'Export failure blocked Stop or ran afterward'}
'EXPORT_ONCE_BOTH_PROVIDERS_FAILURE_NONBLOCKING_NO_POST_COMPARE_PASS'
