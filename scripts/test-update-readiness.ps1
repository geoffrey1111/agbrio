#Requires -Version 7.2
$ErrorActionPreference='Stop'
$path=Join-Path $PSScriptRoot '../tools/agbrio-control/update-local.ps1'
$tokens=$null;$errors=$null
$tree=[Management.Automation.Language.Parser]::ParseFile((Resolve-Path $path),[ref]$tokens,[ref]$errors)
if($errors.Count){throw 'Updater parse failed'}
foreach($name in @('Wait-UpdatedHost','Start-UpdatedHost')){
 $fn=$tree.Find({param($n)$n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq $name},$true)
 Invoke-Expression $fn.Extent.Text
}
$script:starts=0;$script:reads=0
function Read-Control([string]$Operation){
 if($Operation -eq 'Start'){$script:starts++;throw 'APP_CONTROL_START_UNCONFIRMED'}
 $script:reads++
 if($script:reads -lt 3){throw 'pipe not ready'}
 [pscustomobject]@{state='RUNNING';appVersion='fixture';pid=$PID}
}
$actual=Start-UpdatedHost 'fixture' (Get-Process -Id $PID).Path
if($actual.appVersion -ne 'fixture' -or $script:starts -ne 1 -or $script:reads -ne 3){throw 'Uncertain launch was retried or delayed readiness was lost'}
$failed=$false
try{Wait-UpdatedHost 'expected' 'unused' -TimeoutSeconds 0 -ReadStatus {[pscustomobject]@{state='RUNNING';appVersion='wrong'}} -PollMilliseconds 0}catch{if($_.Exception.Message -ne 'APP_CONTROL_RUNNING_VERSION_MISMATCH'){throw};$failed=$true}
if(!$failed){throw 'Wrong version accepted'}
$failed=$false
try{Wait-UpdatedHost 'fixture' 'unused' -TimeoutSeconds 0 -ReadStatus {[pscustomobject]@{state='RUNNING';appVersion='fixture';pid=1}} -VerifyProcess {$false} -PollMilliseconds 0}catch{if($_.Exception.Message -ne 'APP_CONTROL_EXECUTABLE_MISMATCH'){throw};$failed=$true}
if(!$failed){throw 'Wrong process accepted'}
$failed=$false
try{Wait-UpdatedHost 'fixture' 'unused' -TimeoutSeconds 0 -ReadStatus {throw 'not ready'} -PollMilliseconds 0}catch{if($_.Exception.Message -notlike 'INSTALLED_HOST_READINESS_UNCONFIRMED*'){throw};$failed=$true}
if(!$failed -or $script:starts -ne 1){throw 'Timeout misclassified or second launch attempted'}
'READINESS_DELAY_SINGLE_START_VERSION_PROCESS_AND_TIMEOUT_PASS'
