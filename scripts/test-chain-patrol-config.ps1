param([string]$FixtureDirectory='D:/desktop/临时处理/t-agbrio-patrol-chain_01a26e79')
$ErrorActionPreference='Stop'
$helper=Join-Path $PSScriptRoot '../tools/agbrio-control/configure-chain-patrol.ps1'
function Assert($Condition,[string]$Message){if(!$Condition){throw $Message}}
foreach($mode in @('normal','revision-tick','lost-after-apply','lost-before-apply','rejected')){
 $dir=Join-Path $FixtureDirectory ('configure-'+[guid]::NewGuid())
 $null=New-Item -ItemType Directory -Path $dir
 ''|Set-Content -LiteralPath (Join-Path $dir 'chain.mjs')
 $pm='antigravity:00000000-0000-4000-8000-000000000011';$gm='claude_code:00000000-0000-4000-8000-000000000012';$zone='00000000-0000-4000-8000-000000000013'
 @{rootThreadId=$pm;escalationThreadId=$gm;chainRoot=$dir;zoneIds=@($zone);intervalMinutes=30}|ConvertTo-Json|Set-Content -LiteralPath (Join-Path $dir 'config.json')
 @{mode=$mode;writes=0;monitor=@{revision=7;config=@{enabled=$false;rootThreadId=$pm;escalationThreadId='old';launcher='D:/fixture/启动看板.ps1';chainRoot=$dir;members=@();zoneIds=$null;boardPort=1;chainPort=2;membersFile=$null}};patrol=@{revision=8;enabled=$false;config=$null}}|ConvertTo-Json -Depth 12|Set-Content -LiteralPath (Join-Path $dir 'state.json')
 @'
param($Command,$ExpectedInstance,$RequestId,$ChangeJson)
$OutputEncoding=[Text.UTF8Encoding]::new($false);[Console]::OutputEncoding=$OutputEncoding
$f=Join-Path $PSScriptRoot 'state.json';$s=Get-Content -LiteralPath $f -Raw|ConvertFrom-Json -AsHashtable
$pm='antigravity:00000000-0000-4000-8000-000000000011';$gm='claude_code:00000000-0000-4000-8000-000000000012'
switch($Command){
 'Status' {@{appVersion='fixture-266';instanceId='instance'}|ConvertTo-Json;exit 0}
 'ListManagementZones' {@{zones=@(@{id='00000000-0000-4000-8000-000000000013';managerId=$pm;manager=@{provider='ANTIGRAVITY'}},@{id='root';managerId=$gm;manager=@{provider='CLAUDE_CODE'}})}|ConvertTo-Json -Depth 8;exit 0}
 'PatrolStatus' {$s.patrol|ConvertTo-Json -Depth 16;exit 0}
 'ProductionMonitorStatus' {$s.monitor|ConvertTo-Json -Depth 16;exit 0}
}
$s.writes++;$change=$ChangeJson|ConvertFrom-Json -AsHashtable
if($s.mode -eq 'rejected'){
 $s|ConvertTo-Json -Depth 20|Set-Content -LiteralPath $f
 '{"errorCode":"PRODUCTION_MONITOR_CONFIG_INVALID","state":"NOT_SENT"}';exit 1
}
if($s.mode -ne 'lost-before-apply'){
 if($Command -eq 'PatrolConfigure'){$s.patrol=@{revision=$s.patrol.revision+1;enabled=$change.enabled;config=$change.config}}
 elseif($Command -eq 'ProductionMonitorConfigure'){$s.monitor=@{revision=$s.monitor.revision+1;config=$change.config}}
 else{throw 'unexpected command'}
}
if($s.mode -eq 'revision-tick' -and $Command -eq 'ProductionMonitorConfigure'){$s.patrol.revision++}
$lost=$s.mode -notin @('normal','revision-tick');if($s.mode -eq 'lost-after-apply'){$s.mode='normal'}
$s|ConvertTo-Json -Depth 20|Set-Content -LiteralPath $f
if($lost){'{"state":"UNCONFIRMED"}';exit 1}
if($Command -eq 'PatrolConfigure'){$s.patrol|ConvertTo-Json -Depth 16}else{$s.monitor|ConvertTo-Json -Depth 16}
exit 0
'@|Set-Content -LiteralPath (Join-Path $dir 'control.ps1') -Encoding utf8NoBOM
 $args=@('-NoProfile','-File',$helper,'-ConfigurationFile',(Join-Path $dir 'config.json'),'-ExpectedVersion','fixture-266','-Control',(Join-Path $dir 'control.ps1'))
 $null=& pwsh @args
 Assert ($LASTEXITCODE -eq 0) 'Preview failed'
 $state=Get-Content -LiteralPath (Join-Path $dir 'state.json') -Raw|ConvertFrom-Json
 Assert ($state.writes -eq 0) 'Preview wrote production configuration'
 $null=& pwsh @args -Apply 2>&1
 if($mode -in @('normal','revision-tick')){Assert ($LASTEXITCODE -eq 0) 'Apply failed'}else{Assert ($LASTEXITCODE -ne 0) 'Lost response was hidden'}
 $null=& pwsh @args -Apply 2>&1
 $state=Get-Content -LiteralPath (Join-Path $dir 'state.json') -Raw|ConvertFrom-Json
 if($mode -in @('lost-before-apply','rejected')){
  Assert ($LASTEXITCODE -ne 0 -and $state.writes -eq 1) 'Unconfirmed write was retried'
  if($mode -eq 'rejected'){
   $journal=Get-Content -LiteralPath (Join-Path $dir 'configure-fixture-266/intent.json') -Raw|ConvertFrom-Json
   Assert ($journal.monitor.lastFailure.response.errorCode -eq 'PRODUCTION_MONITOR_CONFIG_INVALID') 'Original refusal was not saved'
   Assert (!$journal.patrol.attempted) 'Patrol ran after monitor rejection'
  }
 }else{
  Assert ($LASTEXITCODE -eq 0 -and $state.writes -eq 2) 'Write replay or readback failure'
  Assert (!$state.monitor.config.enabled -and $state.patrol.enabled) 'Owner monitor switch changed'
  Assert ($state.patrol.config.chainRoot -eq $dir) 'Chain root not preserved'
 }
 Write-Output "PASS configure $mode (preview read-only; owner switch and uncertain writes preserved)"
}
