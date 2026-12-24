#Requires -Version 7.2
$ErrorActionPreference='Stop'
$source=Join-Path $PSScriptRoot '../tools/agbrio-control/update-local.ps1'
$tokens=$null;$errors=$null;$tree=[Management.Automation.Language.Parser]::ParseFile((Resolve-Path $source),[ref]$tokens,[ref]$errors)
if($errors.Count){throw 'Updater parse failed'}
foreach($name in 'Read-UpdateReadiness','Wait-UpdateIdle','Assert-UpdateIdleWindow'){
 $fn=$tree.Find({param($n)$n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq $name},$true);Invoke-Expression $fn.Extent.Text
}
$script:mode='busy';$script:reads=0;$script:writes=0
$owner=[pscustomobject]@{instanceId='exact-instance';appVersion='fixture'}
function Read-Control([string]$Operation,[string]$Expected){
 if($Operation -eq 'Stop'){$script:writes++;throw 'Test forbids real stop'}
 if($Operation -eq 'Status'){if($script:mode -eq 'changed'){return @{instanceId='other';appVersion='fixture'}};return $owner}
 if($Operation -eq 'UpdateReadiness'){
  if($script:mode -like 'legacy*'){throw 'Starling CLI failed: APP_CONTROL_COMMAND_UNSUPPORTED'}
  $script:reads++;$ready=($script:mode -eq 'wait' -and $script:reads -gt 1)
  return @{ready=$ready;guardMode='NATIVE_ATOMIC_SHUTDOWN';blockers=@(@{threadId='exact-thread';turnId='active-turn'})}
 }
 if($Operation -eq 'ListManagementZones'){
  return @{candidates=@(@{threadId='exact-thread';watchEnabled=$true;provider='CODEX';available=$true;checkedAt=if($script:mode -eq 'legacy-stale'){1}else{[DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()};state=if($script:mode -eq 'legacy-busy'){'RUNNING'}else{'RESULT_READY'}});zones=@()}
 }
 throw "Unexpected operation $Operation"
}
function Must-Fail([scriptblock]$Action,[string]$Pattern){$failed=$false;try{& $Action}catch{if($_.Exception.Message -notmatch $Pattern){throw};$failed=$true};if(!$failed){throw "Expected $Pattern"}}
Must-Fail {Wait-UpdateIdle $owner -TimeoutSeconds 0 -PollMilliseconds 0} 'APP_CONTROL_BUSY_TURNS'
$script:mode='wait';$script:reads=0;$ready=Wait-UpdateIdle $owner -TimeoutSeconds 5 -PollMilliseconds 0
if(!$ready.ready -or $script:reads -ne 2 -or !$ready.observedAt){throw 'Wait did not retain current idle observation'}
Assert-UpdateIdleWindow $ready $false
$script:mode='changed';Must-Fail {Wait-UpdateIdle $owner -TimeoutSeconds 0 -PollMilliseconds 0} 'APP_CONTROL_INSTANCE_CHANGED'
foreach($mode in 'legacy-busy','legacy-stale'){$script:mode=$mode;if((Read-UpdateReadiness $owner).ready){throw 'Legacy active/stale state accepted'}}
$script:mode='legacy-idle';$legacy=Read-UpdateReadiness $owner
if(!$legacy.ready -or $legacy.guardMode -ne 'LEGACY_CACHED_REQUIRES_OWNER_IDLE_WINDOW'){throw 'Legacy proof overstated'}
Must-Fail {Assert-UpdateIdleWindow $legacy $false} 'LEGACY_IDLE_WINDOW_CONFIRMATION_REQUIRED'
Assert-UpdateIdleWindow $legacy $true
if($script:writes -ne 0){throw 'Readiness test wrote to a Host'}
'BUSY_WAIT_INSTANCE_CHANGED_LEGACY_STALE_AND_EXPLICIT_IDLE_WINDOW_PASS writes=0'
