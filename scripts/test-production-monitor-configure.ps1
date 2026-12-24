#Requires -Version 7.2
param([Parameter(Mandatory)][string]$Directory)
$ErrorActionPreference='Stop'
$directoryPath=[IO.Path]::GetFullPath($Directory)
if(!$directoryPath.StartsWith('D:\desktop\临时处理\链路存活提醒_01a22f5c\',[StringComparison]::OrdinalIgnoreCase) -or (Test-Path -LiteralPath $directoryPath)){throw 'Use a new isolated run directory'}
New-Item -ItemType Directory -Path "$directoryPath/app-control" | Out-Null
$ids=1..5|ForEach-Object {'10000000-0000-4000-8000-{0:d12}' -f $_}
$members=@($ids[3],$ids[4]) | ForEach-Object {@{threadId=$_;generation=1;autoContinue=$false;autoContinueReview=$false;conversation=@{watchEnabled=$true}}}
$state=@{revision=0;config=$null;writes=@();zones=@(@{id='fixture-zone';revision=1;managerId=$ids[0];members=$members},@{id='fixture-manager';revision=1;managerId="claude_code:$($ids[1])";members=@()})}
$state|ConvertTo-Json -Depth 15|Set-Content -LiteralPath "$directoryPath/state.json" -Encoding utf8
$config=@{monitor=[ordered]@{enabled=$true;rootThreadId=$ids[0];escalationThreadId="claude_code:$($ids[1])";members=@($ids[3],$ids[4]);launcher="$directoryPath/启动看板.ps1";chainRoot=$directoryPath;boardPort=10001;chainPort=10002;membersFile=$null};reviewMembers=@($ids[3],$ids[4])}
$config|ConvertTo-Json -Depth 15|Set-Content -LiteralPath "$directoryPath/config.json" -Encoding utf8
$fake=@'
param($Command,$Executable,$ChangeJson,$RequestId,$ZoneId,[long]$ExpectedRevision,$MemberThreadId,[long]$ExpectedGeneration,$AutoContinue,$AutoContinueReview,$ExpectedInstance)
$ErrorActionPreference='Stop'
$path=Join-Path (Split-Path $PSScriptRoot) 'state.json'
$s=Get-Content $path -Raw|ConvertFrom-Json
switch($Command){
 'Status' {@{appVersion='0.1.35-rc.209';instanceId='fixture-host';state='RUNNING'}|ConvertTo-Json;return}
 'ListManagementZones' {@{zones=$s.zones}|ConvertTo-Json -Depth 15;return}
 'ProductionMonitorStatus' {@{revision=$s.revision;config=$s.config;events=@()}|ConvertTo-Json -Depth 15;return}
 'ProductionMonitorConfigure' {
  if($ExpectedInstance -ne 'fixture-host'){throw 'instance changed'}
  $change=$ChangeJson|ConvertFrom-Json
  if($change.expectedRevision -ne $s.revision){throw 'CAS mismatch'}
  # Reorder properties like the real serde_json object; reconciliation is semantic.
  $ordered=[ordered]@{};foreach($property in ($change.config.PSObject.Properties|Sort-Object Name)){$ordered[$property.Name]=$property.Value}
  $s.config=[pscustomobject]$ordered;$s.revision++
 }
 'SetMemberNotifications' {
  if($ExpectedInstance -ne 'fixture-host'){throw 'instance changed'}
  $zone=@($s.zones|Where-Object id -eq $ZoneId)[0]
  if($zone.revision -ne $ExpectedRevision){throw 'CAS mismatch'}
  $member=@($zone.members|Where-Object threadId -eq $MemberThreadId)[0]
  if($member.generation -ne $ExpectedGeneration){throw 'generation changed'}
  $member.autoContinue=($AutoContinue -eq 'ON');$member.autoContinueReview=($AutoContinueReview -eq 'ON');$zone.revision++
 }
 default {throw "Unexpected operation: $Command"}
}
$s.writes+=@{requestId=$RequestId;operation=$Command}
$s|ConvertTo-Json -Depth 15|Set-Content -LiteralPath $path -Encoding utf8
@{state='APPLIED'}|ConvertTo-Json
'@
[IO.File]::WriteAllText("$directoryPath/app-control/control.ps1",$fake,[Text.UTF8Encoding]::new($false))
$helper=Join-Path $PSScriptRoot '../tools/agbrio-control/configure-production-monitor.ps1'
$parameters=@{ConfigFile="$directoryPath/config.json";ExpectedConfigSha256=(Get-FileHash "$directoryPath/config.json").Hash;ExpectedVersion='0.1.35-rc.209';ReceiptFile="$directoryPath/receipt.json";Executable="$directoryPath/fake.exe"}
& pwsh -NoProfile -File $helper @parameters -ValidateOnly *> "$directoryPath/validate.log"
if($LASTEXITCODE -ne 0){throw 'Isolated preflight failed'}
if(@((Get-Content "$directoryPath/state.json" -Raw|ConvertFrom-Json).writes).Count -ne 0){throw 'Preflight wrote state'}
& pwsh -NoProfile -File $helper @parameters *> "$directoryPath/apply.log"
if($LASTEXITCODE -ne 0){Get-Content "$directoryPath/apply.log";throw 'Isolated apply failed'}
& pwsh -NoProfile -File $helper @parameters *> "$directoryPath/reconcile.log"
if($LASTEXITCODE -ne 0){Get-Content "$directoryPath/reconcile.log";throw 'Semantic reconciliation failed'}
$s=Get-Content "$directoryPath/state.json" -Raw|ConvertFrom-Json
if(@($s.writes).Count -ne 3){throw 'Expected one config and two exact member CAS writes'}
$s.zones[0].members[0].autoContinueReview=$false
$s|ConvertTo-Json -Depth 15|Set-Content -LiteralPath "$directoryPath/state.json" -Encoding utf8
& pwsh -NoProfile -File $helper @parameters *> "$directoryPath/changed.log"
if($LASTEXITCODE -eq 0){throw 'Changed policy incorrectly confirmed'}
if(@((Get-Content "$directoryPath/state.json" -Raw|ConvertFrom-Json).writes).Count -ne 3){throw 'Unconfirmed configuration was replayed'}
[pscustomobject]@{passed=$true;checks=@('preflight zero writes','fresh CAS per member','two review opt-ins only','reordered JSON reconciles read-only','changed prior state never automatically replayed')}|ConvertTo-Json
