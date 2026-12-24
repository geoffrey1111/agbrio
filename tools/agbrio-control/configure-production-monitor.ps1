#Requires -Version 7.2
[CmdletBinding()]
param([Parameter(Mandatory)][string]$ConfigFile,
 [Parameter(Mandatory)][string]$ExpectedConfigSha256,
 [Parameter(Mandatory)][string]$ExpectedVersion,
 [Parameter(Mandatory)][string]$ReceiptFile,
 [string]$Executable='D:/apps/AI Work Router/ai-work-router.exe',
 [switch]$ValidateOnly)
$ErrorActionPreference='Stop'
if((Get-FileHash -LiteralPath $ConfigFile).Hash -ine $ExpectedConfigSha256){throw 'Pinned production configuration changed'}
$configuration=Get-Content -LiteralPath $ConfigFile -Raw -Encoding utf8 | ConvertFrom-Json
$control=Join-Path (Split-Path -Parent $Executable) 'app-control/control.ps1'
function Invoke-Owner([string]$Operation,[hashtable]$Parameters=@{}){
 $lines=& pwsh -NoProfile -File $control -Command $Operation -Executable $Executable @Parameters
 if($LASTEXITCODE -ne 0){throw "Owner CLI $Operation was not confirmed; inspect the original receipt, do not repeat a write"}
 ($lines -join "`n") | ConvertFrom-Json
}
function Read-Members {
 $snapshot=Invoke-Owner 'ListManagementZones'
 foreach($target in @($configuration.monitor.rootThreadId,$configuration.monitor.escalationThreadId)){
  if(!@($snapshot.zones | Where-Object managerId -eq $target).Count){throw "Configured manager is no longer appointed: $target"}
 }
 foreach($thread in $configuration.monitor.members){
  $found=@($snapshot.zones | ForEach-Object {$_.members} | Where-Object threadId -eq $thread)
  if($found.Count -ne 1 -or !$found[0].conversation.watchEnabled){throw "Member unavailable/paused: $thread"}
 }
 $snapshot
}
$hostStatus=Invoke-Owner 'Status'
$snapshot=Read-Members
function Config-Identity($Value) { @($Value.enabled,$Value.rootThreadId,$Value.escalationThreadId,($Value.members -join '|'),$Value.launcher,$Value.chainRoot,$Value.boardPort,$Value.chainPort,$Value.membersFile) | ConvertTo-Json -Compress }
foreach($thread in $configuration.reviewMembers){if($thread -notin $configuration.monitor.members){throw 'Review opt-in must be in the configured member roster'}}
if($ValidateOnly){[pscustomobject]@{state='CONFIGURATION_PREFLIGHT_ONLY';installedVersion=$hostStatus.appVersion;targetVersion=$ExpectedVersion;reviewMembers=$configuration.reviewMembers;writes=0}|ConvertTo-Json -Depth 5;return}
if($hostStatus.appVersion -cne $ExpectedVersion){throw 'Install/read back the pinned version before configuring it'}
if(Test-Path -LiteralPath $ReceiptFile){
 $prior=Get-Content -LiteralPath $ReceiptFile -Raw | ConvertFrom-Json
 if($prior.configHash -ine $ExpectedConfigSha256){throw 'Preserve original configuration receipt'}
 $state=Invoke-Owner 'ProductionMonitorStatus'
 $verified=(Config-Identity $state.config) -ceq (Config-Identity $configuration.monitor)
 foreach($thread in $configuration.reviewMembers){$m=@($snapshot.zones|ForEach-Object {$_.members}|Where-Object threadId -eq $thread)[0];$verified=$verified -and $m.autoContinue -and $m.autoContinueReview}
 if(!$verified){throw 'Earlier configuration is incomplete/unconfirmed; read the original receipt. No automatic retry.'}
 [pscustomobject]@{state='VERIFIED_EXISTING_CONFIGURATION';writes=0}|ConvertTo-Json;return
}
$journal=[ordered]@{version=$ExpectedVersion;configHash=$ExpectedConfigSha256;state='APPLYING';attempts=@()}
function Save-Receipt { [IO.File]::WriteAllText([IO.Path]::GetFullPath($ReceiptFile),($journal|ConvertTo-Json -Depth 20),[Text.UTF8Encoding]::new($false)) }
[IO.Directory]::CreateDirectory((Split-Path -Parent ([IO.Path]::GetFullPath($ReceiptFile))))|Out-Null
Save-Receipt
$state=Invoke-Owner 'ProductionMonitorStatus'
$request=[guid]::NewGuid().ToString()
$change=@{expectedRevision=$state.revision;config=$configuration.monitor}|ConvertTo-Json -Depth 12 -Compress
$journal.attempts+=@{requestId=$request;operation='ProductionMonitorConfigure';input=$change};Save-Receipt
$null=Invoke-Owner 'ProductionMonitorConfigure' @{ChangeJson=$change;RequestId=$request;ExpectedInstance=$hostStatus.instanceId}
foreach($thread in $configuration.reviewMembers){
 $snapshot=Read-Members
 $zone=@($snapshot.zones|Where-Object {@($_.members|Where-Object threadId -eq $thread).Count -eq 1})[0]
 $member=@($zone.members|Where-Object threadId -eq $thread)[0]
 if($member.autoContinue -and $member.autoContinueReview){continue}
 $request=[guid]::NewGuid().ToString()
 $parameters=@{ZoneId=$zone.id;ExpectedRevision=$zone.revision;MemberThreadId=$thread;ExpectedGeneration=$member.generation;AutoContinue='ON';AutoContinueReview='ON';RequestId=$request;ExpectedInstance=$hostStatus.instanceId}
 $journal.attempts+=@{requestId=$request;operation='SetMemberNotifications';input=$parameters};Save-Receipt
 $null=Invoke-Owner 'SetMemberNotifications' $parameters
}
$snapshot=Read-Members
foreach($thread in $configuration.reviewMembers){$member=@($snapshot.zones|ForEach-Object {$_.members}|Where-Object threadId -eq $thread)[0];if(!$member.autoContinue -or !$member.autoContinueReview){throw 'Policy changed during configuration; preserve the journal, no automatic retry'}}
$journal.readback=Invoke-Owner 'ProductionMonitorStatus'
if((Config-Identity $journal.readback.config) -cne (Config-Identity $configuration.monitor)){throw 'Monitor configuration readback changed; preserve the original journal'}
$journal.state='APPLIED';Save-Receipt
[pscustomobject]@{state='APPLIED';version=$ExpectedVersion;reviewMembers=$configuration.reviewMembers;receipt=$ReceiptFile}|ConvertTo-Json -Depth 5
