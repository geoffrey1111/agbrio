#Requires -Version 7.2
[CmdletBinding()]
param(
 [Parameter(Mandatory)][string]$Installer,
 [Parameter(Mandatory)][ValidatePattern('^[a-fA-F0-9]{64}$')][string]$InstallerSha256,
 [Parameter(Mandatory)][string]$Version,
 [Parameter(Mandatory)][ValidatePattern('^[a-fA-F0-9]{64}$')][string]$NativeSha256,
 [string]$Executable=(Join-Path $PSScriptRoot '../ai-work-router.exe'),
 [string]$ConversationCheckpoint='',
 [string]$ControlScript='',
 [ValidateRange(0,86400)][int]$WaitForIdleSeconds=0,
 [switch]$LegacyIdleWindowConfirmed,
 [switch]$Force=$true,
 [string]$StorageRoot='',
 [string]$StorageLayoutScript=(Join-Path $PSScriptRoot 'storage-layout.ps1'),
 [switch]$ValidateOnly
)
$ErrorActionPreference='Stop'
function Assert-Hash([string]$Path,[string]$Expected){
 if((Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash -ine $Expected){throw "Checksum mismatch: $Path"}
}
function Read-Control([string]$Operation,[string]$Expected='',[string]$Change=''){
 $global:LASTEXITCODE=0
 $controlArguments=@{Command=$Operation;Executable=$exe;ExpectedInstance=$Expected};if($Change){$controlArguments.ChangeJson=$Change}
 $lines=& $control @controlArguments
 if($LASTEXITCODE -ne 0){throw "Agbrio CLI failed: $Operation. $lines"}
 $value=($lines -join "`n")|ConvertFrom-Json
 if($value.errorCode){throw [string]$value.errorCode}
 return $value
}
function Wait-UpdatedHost {
 param([string]$TargetVersion,[string]$TargetExecutable,[int]$TimeoutSeconds=180,
  [scriptblock]$ReadStatus={Read-Control 'Status'},
  [scriptblock]$VerifyProcess={param($processId,$image) $p=Get-CimInstance Win32_Process -Filter ("ProcessId="+[int]$processId);$p -and $p.ExecutablePath -ieq $image},
  [int]$PollMilliseconds=500)
 $deadline=[datetime]::UtcNow.AddSeconds($TimeoutSeconds)
 $progress=[Diagnostics.Stopwatch]::StartNew()
 do{
  $observed=$null
  try{$observed=& $ReadStatus}catch{}
  if($observed -and $observed.state -eq 'RUNNING'){
   if($observed.appVersion -cne $TargetVersion){throw 'APP_CONTROL_RUNNING_VERSION_MISMATCH'}
   if(!(& $VerifyProcess $observed.pid $TargetExecutable)){throw 'APP_CONTROL_EXECUTABLE_MISMATCH'}
   $global:LASTEXITCODE=0
   return $observed
  }
  if($progress.ElapsedMilliseconds -ge 5000){Write-Host 'Installation verified. Waiting for Host readiness; no second launch or task replay.';$progress.Restart()}
  if($PollMilliseconds -gt 0){Start-Sleep -Milliseconds $PollMilliseconds}
 }while([datetime]::UtcNow -lt $deadline)
 throw 'INSTALLED_HOST_READINESS_UNCONFIRMED: installation bytes verified; inspect Status before any further action; do not reinstall or replay tasks'
}
function Start-UpdatedHost {
 param([string]$TargetVersion,[string]$TargetExecutable)
 try{$null=Read-Control 'Start'}catch{
  if($_.Exception.Message -notmatch 'APP_CONTROL_START_UNCONFIRMED|APP_CONTROL_RESPONSE_UNCONFIRMED|timed out|超时'){throw}
  Write-Warning 'Installed version verified; initial startup acknowledgement timed out. Continuing read-only readiness checks.'
 }
 Wait-UpdatedHost -TargetVersion $TargetVersion -TargetExecutable $TargetExecutable
}
function Read-ActiveForUpdate {
 param([scriptblock]$Observe={Read-Control 'WatchStatus'},[ValidateRange(1,3)][int]$Attempts=3,[int]$PollMilliseconds=200)
 # Bounded observation retries only; never idle admission, a ledger or task replay.
 try{
  for($attempt=1;$attempt -le $Attempts;$attempt++){
   try{$observed=& $Observe;return @{runningObservationAvailable=$true;runningConversations=@($observed.runningConversations);runningObservationAt=$observed.checkedAt}}
   catch{$message=$_.Exception.Message;$global:LASTEXITCODE=0;if($message -notmatch 'WATCH_STATUS_BUSY_RETRY_READ' -or $attempt -eq $Attempts){return @{runningObservationAvailable=$false;runningConversations=$null;runningObservationError=$message}};if($PollMilliseconds -gt 0){Start-Sleep -Milliseconds $PollMilliseconds}}
  }
 }finally{$global:LASTEXITCODE=0}
}

function Read-CapturedTurnOutcomes {
 param([object[]]$PreviousTurns,[scriptblock]$Compare={param($previous)
  $change=@{previousTurns=@($previous|ForEach-Object {@{threadId=$_.threadId;turnId=$_.turnId}})}|ConvertTo-Json -Depth 5 -Compress
  Read-Control 'ReadTurnOutcomes' '' $change
 })
 try{
  if(!$PreviousTurns.Count){return @{interruptionObservationAvailable=$true;interruptedConversations=@();turnOutcomes=@()}}
  $value=& $Compare $PreviousTurns
  if($null -eq $value.turnOutcomes -or $value.turnOutcomes.Count -ne $PreviousTurns.Count){throw 'TURN_OUTCOMES_INCOMPLETE'}
  return @{interruptionObservationAvailable=$true;interruptedConversations=@($value.interruptedConversations);turnOutcomes=@($value.turnOutcomes)}
 }catch{return @{interruptionObservationAvailable=$false;interruptedConversations=$null;interruptionObservationError=$_.Exception.Message}}
 finally{$global:LASTEXITCODE=0}
}

function Stop-UpdateHost($Owner){
 try{$stopped=Read-Control 'Stop' $Owner.instanceId;if($stopped.state -ne 'STOPPED'){throw 'APP_CONTROL_SHUTDOWN_UNCONFIRMED'}}catch{
  if(!$Force -or $_.Exception.Message -notmatch 'APP_CONTROL_BUSY_TURNS|APP_CONTROL_UPDATE_WRITER_BUSY|APP_CONTROL_UPDATE_STATE_UNCONFIRMED'){throw}
  # Explicit owner Force: close this installed Host only, never a process tree.
  $process=Get-CimInstance Win32_Process -Filter ('ProcessId='+[int]$Owner.pid)
  if(!$process){return}
  if($process.ExecutablePath -ine $exe){throw 'APP_CONTROL_EXECUTABLE_MISMATCH'}
  [Diagnostics.Process]::GetProcessById([int]$Owner.pid).Kill()
 }
}
$package=(Resolve-Path -LiteralPath $Installer).Path
$exe=(Resolve-Path -LiteralPath $Executable).Path
$installRoot=Split-Path -Parent $exe
$control=if($ControlScript){(Resolve-Path -LiteralPath $ControlScript).Path}else{Join-Path $installRoot 'app-control/control.ps1'}
Assert-Hash $package $InstallerSha256
$installed=[semver](Get-Item -LiteralPath $exe).VersionInfo.ProductVersion
if($installed -gt [semver]$Version){throw 'A newer version is installed; no downgrade'}
if(!$StorageRoot){$sid=[Security.Principal.WindowsIdentity]::GetCurrent().User.Value;$StorageRoot="D:/apps/AgbrioData/$sid"}
if([IO.DriveInfo]::new([IO.Path]::GetPathRoot($StorageRoot)).AvailableFreeSpace -lt 3GB){throw 'D drive below 3GB; installer cannot proceed'}
if($ValidateOnly){[pscustomobject]@{state='VALIDATED_ONLY';installedVersion="$installed";targetVersion=$Version;direct=$true;backups=$false;idleCheckSkipped=$true;stopped=$false;installed=$false}|ConvertTo-Json;return}
New-Item -ItemType Directory -Path (Join-Path $StorageRoot 'updates') -Force|Out-Null
$lock=[IO.File]::Open((Join-Path $StorageRoot 'updates/local-update.lock'),[IO.FileMode]::OpenOrCreate,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None)
try{
 if($installed -eq [semver]$Version){Assert-Hash $exe $NativeSha256;Wait-UpdatedHost -TargetVersion $Version -TargetExecutable $exe|ConvertTo-Json;return}
 Write-Host "Direct update: Agbrio $installed -> $Version"
 $running=@(Get-CimInstance Win32_Process -Filter "Name='ai-work-router.exe'"|Where-Object {$_.ExecutablePath -ieq $exe})
 $before=@{runningObservationAvailable=$true;runningConversations=@()}
 if($running.Count){$owner=Read-Control 'Status';if($owner.appVersion -cne "$installed"){throw 'Installed/running version differs'};$before=Read-ActiveForUpdate;Stop-UpdateHost $owner}
 $until=[datetime]::UtcNow.AddSeconds(30)
 while(@(Get-CimInstance Win32_Process -Filter "Name='ai-work-router.exe'"|Where-Object {$_.ExecutablePath -ieq $exe}).Count){if([datetime]::UtcNow -ge $until){throw 'Installed Host still running'};Start-Sleep -Milliseconds 250}
 $priorTemp=$env:TEMP;$priorTmp=$env:TMP;$scratch=Join-Path $StorageRoot 'temp';New-Item -ItemType Directory -Path $scratch -Force|Out-Null
 try{$env:TEMP=$scratch;$env:TMP=$scratch;$setup=Start-Process -FilePath $package -ArgumentList "/S /UPDATE /D=$installRoot" -WindowStyle Hidden -Wait -PassThru}finally{$env:TEMP=$priorTemp;$env:TMP=$priorTmp}
 if($setup.ExitCode -ne 0){throw "Installer exit $($setup.ExitCode)"}
 Assert-Hash $exe $NativeSha256
 if((Get-Item -LiteralPath $exe).VersionInfo.ProductVersion -cne $Version){throw 'Installed version differs'}
 $ready=Start-UpdatedHost -TargetVersion $Version -TargetExecutable $exe
 $result=@{state='INSTALLED_AND_RUNNING';version=$ready.appVersion;pid=$ready.pid;backups=$false;automaticTaskReplay=$false;continuation='Captured interrupted turns only; re-read before manual MCP SEND with fresh generation/expectedTurnId. No automatic continuation.'}
 $previous=@($before.runningConversations)
 if($before.runningObservationAvailable){$result+=Read-CapturedTurnOutcomes -PreviousTurns $previous}
 else{$result.interruptionObservationAvailable=$false;$result.interruptedConversations=$null;$result.interruptionObservationError='BEFORE_ACTIVE_SET_UNAVAILABLE'}
 $result|ConvertTo-Json -Depth 6
 $global:LASTEXITCODE=0
}finally{$lock.Dispose()}
