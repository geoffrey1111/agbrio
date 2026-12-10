#Requires -Version 7.2
$ErrorActionPreference='Stop'
$tree=[Management.Automation.Language.Parser]::ParseFile((Join-Path $PSScriptRoot '../tools/agbrio-control/update-local.ps1'),[ref]$null,[ref]$null)
$fn=$tree.Find({param($n)$n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Stop-UpdateHost'},$true)
. ([scriptblock]::Create($fn.Extent.Text))
$Force=$true;$exe=(Get-Command pwsh).Source
function Read-Control([string]$Operation,[string]$Expected){if($script:mode -eq 'unknown'){throw 'APP_CONTROL_SHUTDOWN_UNCONFIRMED'};throw 'APP_CONTROL_BUSY_TURNS'}
$script:mode='unknown';$blocked=$false;try{Stop-UpdateHost @{instanceId='fixture';pid=$PID}}catch{$blocked=$_.Exception.Message -eq 'APP_CONTROL_SHUTDOWN_UNCONFIRMED'}
if(!$blocked){throw 'Uncertain shutdown was retried'}
$script:mode='busy';$child=Start-Process -FilePath $exe -ArgumentList '-NoProfile -NonInteractive -Command "Start-Sleep -Seconds 20"' -WindowStyle Hidden -PassThru
Stop-UpdateHost @{instanceId='fixture';pid=$child.Id}
if(!$child.WaitForExit(5000)){throw 'Exact disposable Host was not closed'}
'EXPLICIT_FORCE_CLOSES_EXACT_OWNED_PROCESS_NO_UNKNOWN_RETRY_PASS'
