[CmdletBinding()]
param(
 [Parameter(Mandatory)][string]$ConfigurationFile,
 [Parameter(Mandatory)][string]$ExpectedVersion,
 [string]$Control='D:/apps/AI Work Router/app-control/control.ps1',
 [switch]$Apply
)
$ErrorActionPreference='Stop'
function Read-Cli([string]$Command,[hashtable]$Arguments=@{}) {
 # control.ps1 writes UTF-8. A Git Bash parent can leave Console.OutputEncoding
 # at CP936; PowerShell's native pipeline then corrupts JSON escapes after CJK.
 # Capture an explicit UTF-8 pipe, independent of the invoking shell/code page.
 $start=[Diagnostics.ProcessStartInfo]::new()
 $start.FileName=Join-Path $PSHOME 'pwsh.exe'
 $start.UseShellExecute=$false;$start.CreateNoWindow=$true
 $start.RedirectStandardOutput=$true;$start.RedirectStandardError=$true
 $start.StandardOutputEncoding=[Text.UTF8Encoding]::new($false,$true)
 $start.StandardErrorEncoding=[Text.UTF8Encoding]::new($false,$true)
 foreach($arg in @('-NoProfile','-NonInteractive','-OutputFormat','Text','-File',$Control,'-Command',$Command)){$start.ArgumentList.Add($arg)}
 foreach($key in $Arguments.Keys){$start.ArgumentList.Add('-'+$key);$start.ArgumentList.Add([string]$Arguments[$key])}
 $child=[Diagnostics.Process]::new();$child.StartInfo=$start
 try {
  if(!$child.Start()){throw "CHAIN_PATROL_CLI_START_FAILED: $Command"}
  $stdoutTask=$child.StandardOutput.ReadToEndAsync();$stderrTask=$child.StandardError.ReadToEndAsync()
  if(!$child.WaitForExit(30000)){throw "CHAIN_PATROL_CLI_UNCONFIRMED_NO_RESEND: $Command"}
  $raw=$stdoutTask.GetAwaiter().GetResult();$stderr=$stderrTask.GetAwaiter().GetResult()
  if($child.ExitCode -ne 0){
   $code='';try{$failure=Microsoft.PowerShell.Utility\ConvertFrom-Json -InputObject $raw -AsHashtable;$code=[string]$failure.errorCode}catch{}
   # Only the structured error identifier belongs in the console. Retain full
   # original streams privately; never echo arbitrary provider text or secrets.
   if($code -notmatch '^[A-Z][A-Z0-9_]{1,127}$'){$code='UNCLASSIFIED_READ_OR_WRITE_FAILURE'}
   $diagnostics=Join-Path (Split-Path -Parent ([IO.Path]::GetFullPath($ConfigurationFile))) ('cli-read-failure-'+[guid]::NewGuid())
   $null=New-Item -ItemType Directory -Path $diagnostics
   [IO.File]::WriteAllText((Join-Path $diagnostics 'stdout.txt'),$raw,[Text.UTF8Encoding]::new($false))
   [IO.File]::WriteAllText((Join-Path $diagnostics 'stderr.txt'),$stderr,[Text.UTF8Encoding]::new($false))
   $exception=[InvalidOperationException]::new("CHAIN_PATROL_CLI_FAILED: $Command; errorCode=$code; exitCode=$($child.ExitCode); original output: $diagnostics; NO_RESEND")
   $exception.Data['CliResponse']=$failure;$exception.Data['CliErrorCode']=$code;$exception.Data['Diagnostics']=$diagnostics
   throw $exception
  }
  try {$result=Microsoft.PowerShell.Utility\ConvertFrom-Json -InputObject $raw -AsHashtable}
  catch {
   $diagnostics=Join-Path (Split-Path -Parent ([IO.Path]::GetFullPath($ConfigurationFile))) ('cli-read-failure-'+[guid]::NewGuid())
   $null=New-Item -ItemType Directory -Path $diagnostics
   [IO.File]::WriteAllText((Join-Path $diagnostics 'stdout.txt'),$raw,[Text.UTF8Encoding]::new($false))
   [IO.File]::WriteAllText((Join-Path $diagnostics 'stderr.txt'),$stderr,[Text.UTF8Encoding]::new($false))
   throw "CHAIN_PATROL_CLI_JSON_INVALID: $Command; original output: $diagnostics"
  }
 } finally {$child.Dispose()}
 if($result.errorCode -or $result.state -eq 'UNCONFIRMED'){throw "CHAIN_PATROL_READ_OR_WRITE_UNCONFIRMED: $Command; errorCode=$($result.errorCode); NO_RESEND"}
 return $result
}
function Json($Value){ConvertTo-Json -InputObject $Value -Depth 32 -Compress}
function Equal-Json($A,$B){
 if($null -eq $A -or $null -eq $B){return $null -eq $A -and $null -eq $B}
 if($A -is [System.Collections.IDictionary] -and $B -is [System.Collections.IDictionary]){
  if($A.Count -ne $B.Count){return $false};foreach($key in $A.Keys){if(!$B.Contains($key) -or !(Equal-Json $A[$key] $B[$key])){return $false}};return $true
 }
 if($A -is [array] -and $B -is [array]){if($A.Count -ne $B.Count){return $false};for($i=0;$i -lt $A.Count;$i++){if(!(Equal-Json $A[$i] $B[$i])){return $false}};return $true}
 return $A -ceq $B
}
$requested=Get-Content -LiteralPath $ConfigurationFile -Raw -Encoding utf8|ConvertFrom-Json -AsHashtable
foreach($key in @('rootThreadId','escalationThreadId','chainRoot','zoneIds')){if(!$requested[$key]){throw "CHAIN_PATROL_CONFIG_REQUIRED: $key"}}
if($requested.escalationThreadId -notmatch '^claude_code:[0-9a-f-]{36}$'){throw 'CHAIN_PATROL_ESCALATION_REQUIRES_CLAUDE_MANAGER'}
$interval=if($requested.ContainsKey('intervalMinutes')){[int]$requested.intervalMinutes}else{30}
if($interval -lt 30 -or $interval -gt 60){throw 'CHAIN_PATROL_INTERVAL_30_TO_60_REQUIRED'}
if(![IO.Path]::IsPathFullyQualified($requested.chainRoot) -or !(Test-Path -LiteralPath (Join-Path $requested.chainRoot 'chain.mjs') -PathType Leaf)){throw 'CHAIN_PATROL_CHAIN_ROOT_INVALID'}
$hostState=Read-Cli 'Status'
$identity=@{ExpectedInstance=$hostState.instanceId}
$patrol=Read-Cli 'PatrolStatus' $identity
$monitor=Read-Cli 'ProductionMonitorStatus' $identity
$zones=Read-Cli 'ListManagementZones' $identity
$selected=@($requested.zoneIds|Select-Object -Unique)
$primary=@($zones.zones|Where-Object {$_.managerId -ceq $requested.rootThreadId -and $_.id -in $selected})
if($primary.Count -ne 1){throw 'CHAIN_PATROL_ROOT_NOT_SELECTED_MANAGER'}
foreach($id in $selected){
 $zone=@($zones.zones|Where-Object {$_.id -ceq $id})
 if($zone.Count -ne 1 -or $zone[0].manager.provider -notin @('CODEX','ANTIGRAVITY')){throw 'CHAIN_PATROL_ZONE_OR_MANAGER_CHANGED'}
}
if(!@($zones.zones|Where-Object {$_.managerId -ceq $requested.escalationThreadId}).Count){throw 'CHAIN_PATROL_ESCALATION_NOT_APPOINTED'}
if(!$monitor.config.launcher){throw 'CHAIN_PATROL_EXISTING_PRODUCTION_CONFIG_REQUIRED'}
$monitorConfig=($monitor.config|ConvertTo-Json -Depth 32)|ConvertFrom-Json -AsHashtable
$monitorConfig.rootThreadId=$requested.rootThreadId
$monitorConfig.escalationThreadId=$requested.escalationThreadId
$monitorConfig.chainRoot=$requested.chainRoot
# Preserve the owner's production monitor switch, member scope, launcher and ports.
$patrolConfig=@{rootThreadId=$requested.rootThreadId;rootZoneId=$primary[0].id;zoneIds=$selected;chainRoot=$requested.chainRoot;intervalMinutes=$interval;quietMinutes=10;blockedAlertMinutes=30}
if(!$Apply){
 @{state='PREVIEW_ONLY';hostVersion=$hostState.appVersion;expectedVersion=$ExpectedVersion;patrol=@{enabled=$true;config=$patrolConfig};productionMonitor=$monitorConfig;changesApplied=$false;legacyUnknownReceipts='PRESERVED_NO_REPLAY';claudeEscalation='STATUS_ONLY'}|ConvertTo-Json -Depth 16
 exit 0
}
if($hostState.appVersion -cne $ExpectedVersion){throw 'CHAIN_PATROL_INSTALL_EXPECTED_VERSION_FIRST'}
$journalDirectory=Join-Path (Split-Path -Parent ([IO.Path]::GetFullPath($ConfigurationFile))) "configure-$ExpectedVersion"
$null=New-Item -ItemType Directory -Path $journalDirectory -Force
$journalFile=Join-Path $journalDirectory 'intent.json'
if(Test-Path -LiteralPath $journalFile){
 $intent=Get-Content -LiteralPath $journalFile -Raw|ConvertFrom-Json -AsHashtable
 if(!(Equal-Json $intent.patrol.config $patrolConfig) -or !(Equal-Json $intent.monitor.config $monitorConfig)){throw 'CHAIN_PATROL_SAVED_INTENT_DIFFERS_RECONCILE_FIRST'}
}else{
 $intent=@{monitor=@{requestId=[guid]::NewGuid().ToString();expectedRevision=$monitor.revision;config=$monitorConfig;attempted=$false};patrol=@{requestId=[guid]::NewGuid().ToString();revision=$patrol.revision;enabled=$true;config=$patrolConfig;attempted=$false}}
 Json $intent|Set-Content -LiteralPath $journalFile -Encoding utf8NoBOM
}
foreach($step in @('monitor','patrol')){
 $saved=$intent[$step]
 $current=Read-Cli $(if($step -eq 'monitor'){'ProductionMonitorStatus'}else{'PatrolStatus'}) $identity
 if((Equal-Json $current.config $saved.config) -and ($step -eq 'monitor' -or $current.enabled -eq $true)){continue}
 if($saved.attempted){throw "CHAIN_PATROL_PREVIOUS_WRITE_UNCONFIRMED_NO_RESEND: $step ($($saved.requestId))"}
 # No write has been attempted: use the revision just read, including a patrol
 # tick between the two independent owner actions. Never refresh an uncertain write.
 $revision=$current.revision
 if($step -eq 'monitor'){
  $freshConfig=($current.config|ConvertTo-Json -Depth 32)|ConvertFrom-Json -AsHashtable
  $freshConfig.rootThreadId=$requested.rootThreadId;$freshConfig.escalationThreadId=$requested.escalationThreadId;$freshConfig.chainRoot=$requested.chainRoot
  if(!(Equal-Json $freshConfig $saved.config)){throw 'CHAIN_PATROL_MONITOR_CONFIG_CHANGED_REVIEW_INTENT'}
  $saved.expectedRevision=$revision
 }else{$saved.revision=$revision}
 $saved.attempted=$true;Json $intent|Set-Content -LiteralPath $journalFile -Encoding utf8NoBOM
 $payload=if($step -eq 'monitor'){@{expectedRevision=$revision;config=$saved.config}}else{@{requestId=$saved.requestId;revision=$revision;enabled=$true;config=$saved.config}}
 $command=if($step -eq 'monitor'){'ProductionMonitorConfigure'}else{'PatrolConfigure'}
 try{$null=Read-Cli $command (@{ExpectedInstance=$hostState.instanceId;RequestId=$saved.requestId;ChangeJson=(Json $payload)})}
 catch{
  $saved.lastFailure=@{at=[DateTimeOffset]::UtcNow.ToString('o');errorCode=$_.Exception.Data['CliErrorCode'];response=$_.Exception.Data['CliResponse'];diagnostics=$_.Exception.Data['Diagnostics'];automaticRetry=$false}
  Json $intent|Set-Content -LiteralPath $journalFile -Encoding utf8NoBOM
  throw
 }
 $after=Read-Cli $(if($step -eq 'monitor'){'ProductionMonitorStatus'}else{'PatrolStatus'}) $identity
 if(!(Equal-Json $after.config $saved.config) -or ($step -eq 'patrol' -and !$after.enabled)){throw "CHAIN_PATROL_CONFIG_READBACK_UNCONFIRMED_NO_RESEND: $step"}
}
@{state='CONFIGURED';version=$ExpectedVersion;intentFile=$journalFile;patrol=(Read-Cli 'PatrolStatus' $identity);productionMonitorConfig=(Read-Cli 'ProductionMonitorStatus' $identity).config}|ConvertTo-Json -Depth 32
