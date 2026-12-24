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
 [string]$ExportScript=(Join-Path $PSScriptRoot 'export-running-conversations.ps1'),
 [string]$ActiveReader=(Join-Path $PSScriptRoot 'read-update-active.mjs'),
 [string]$NodeExecutable='',
 [string]$StorageLayoutScript=(Join-Path $PSScriptRoot 'storage-layout.ps1'),
 [switch]$ConnectClaudePlugin,
 [switch]$BackupDatabase,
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
 if($LASTEXITCODE -ne 0){throw "Starling CLI failed: $Operation. $lines"}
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
function Invoke-UpdatedClaudeConnection {
 param($Ready,[switch]$Enabled,[scriptblock]$Connect={
   param($instance,$id)
   $lines=& $control -Command ConnectClaudePlugin -Executable $exe -ExpectedInstance $instance -RequestId $id 2>&1
   if($LASTEXITCODE -ne 0){throw 'CLAUDE_CONNECTION_UNCONFIRMED'}
   ($lines -join "`n")|ConvertFrom-Json
 })
 if(!$Enabled){return @{state='NOT_REQUESTED'}}
 $id=[guid]::NewGuid()
 try{
  if($Ready.state -cne 'RUNNING' -or !$Ready.instanceId){throw 'Missing Host identity'}
  Write-Host "Connecting Claude plugin once. Request ID $id"
  $reply=& $Connect $Ready.instanceId $id
  if($reply.phase -cnotin 'CONNECTED','WAITING_SESSION' -or $reply.authorization -cnotin 'PRESERVED','RENEWED','ISSUED'){throw 'Unexpected response'}
  return @{state=$reply.phase;requestId=$id.ToString();authorization=$reply.authorization;expiresAt=[long]$reply.policy.latestExpiresAt;autoRenew=[bool]$reply.policy.autoRenew;reloadExistingSessions=($reply.phase -eq 'WAITING_SESSION')}
 }catch{
  # Host readiness is already verified. Do not repeat a configuration write,
  # include provider output, or downgrade a completed installation to failure.
  Write-Warning 'Claude connection unconfirmed. Check Diagnostics and this request ID. Do not repeat the update.'
  return @{state='UNCONFIRMED';requestId=$id.ToString();automaticWriteRetry=$false}
 }finally{$global:LASTEXITCODE=0}
}
function Export-UpdateActive {
 param([scriptblock]$Export={
  if(!$ExportScript){throw 'RUNNING_EXPORT_HELPER_UNAVAILABLE'}
  $lines=& $ExportScript -Executable $exe -StorageRoot $StorageRoot -Reader $ActiveReader -NodeExecutable $NodeExecutable
  ($lines -join "`n")|ConvertFrom-Json
 })
 try{
  $value=& $Export
  if(!$value.exportSucceeded){throw [string]$value.exportError}
  Write-Host ('Running conversations exported: '+$value.exportPath)
  foreach($row in $value.runningConversations){Write-Host ($row.provider+' '+$row.threadId+' turnId='+$row.turnId)}
  return @{runningConversationsExport=$value.exportPath;exportedRunningConversations=@($value.runningConversations);captureUnconfirmedCount=$value.captureUnconfirmedCount}
 }catch{Write-Warning ('Running conversations export unavailable; continuing installation. '+$_.Exception.Message);return @{runningConversationsExport=$null;exportedRunningConversations=@();runningExportError=$_.Exception.Message}}
 finally{$global:LASTEXITCODE=0}
}

# Optional: the owner chose updates without a backup, so this runs only with -BackupDatabase.
# The Host is already stopped, so a plain copy is consistent. One copy is kept per target version.
function Backup-StoppedDatabase([string]$Root,[string]$Target){
 $source=Join-Path $Root 'AIWorkRouter/data/router.db'
 if(Test-Path -LiteralPath ($source+'-journal')){throw 'DATABASE_BACKUP_UNFINISHED_WRITE'}
 $folder=Join-Path $Root 'updates/database-backups';New-Item -ItemType Directory -Path $folder -Force|Out-Null
 $copy=Join-Path $folder ("before-$Target.db");$size=(Get-Item -LiteralPath $source).Length
 if([IO.DriveInfo]::new([IO.Path]::GetPathRoot($folder)).AvailableFreeSpace -lt ($size+3GB)){throw 'DATABASE_BACKUP_NO_SPACE'}
 Copy-Item -LiteralPath $source -Destination $copy -Force
 if((Get-FileHash -LiteralPath $copy).Hash -cne (Get-FileHash -LiteralPath $source).Hash){throw 'DATABASE_BACKUP_MISMATCH'}
 $copy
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
if(!$NodeExecutable){$NodeExecutable=Join-Path $installRoot 'browser-executor-node.exe'}
$control=if($ControlScript){(Resolve-Path -LiteralPath $ControlScript).Path}else{Join-Path $installRoot 'app-control/control.ps1'}
Assert-Hash $package $InstallerSha256
$installed=[semver](Get-Item -LiteralPath $exe).VersionInfo.ProductVersion
if($installed -gt [semver]$Version){throw 'A newer version is installed; no downgrade'}
if(!$StorageRoot){$sid=[Security.Principal.WindowsIdentity]::GetCurrent().User.Value;$StorageRoot="D:/apps/AgbrioData/$sid"}
if([IO.DriveInfo]::new([IO.Path]::GetPathRoot($StorageRoot)).AvailableFreeSpace -lt 3GB){throw 'D drive below 3GB; installer cannot proceed'}
if($ValidateOnly){[pscustomobject]@{state='VALIDATED_ONLY';connectClaudePluginAfterInstall=[bool]$ConnectClaudePlugin;installedVersion="$installed";targetVersion=$Version;direct=$true;backups=[bool]$BackupDatabase;idleCheckSkipped=$true;stopped=$false;installed=$false}|ConvertTo-Json;return}
New-Item -ItemType Directory -Path (Join-Path $StorageRoot 'updates') -Force|Out-Null
$lock=[IO.File]::Open((Join-Path $StorageRoot 'updates/local-update.lock'),[IO.FileMode]::OpenOrCreate,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None)
try{
 if($installed -eq [semver]$Version){Assert-Hash $exe $NativeSha256;Wait-UpdatedHost -TargetVersion $Version -TargetExecutable $exe|ConvertTo-Json;return}
 Write-Host "Direct update: Starling $installed -> $Version"
 $running=@(Get-CimInstance Win32_Process -Filter "Name='ai-work-router.exe'"|Where-Object {$_.ExecutablePath -ieq $exe})
 $before=Export-UpdateActive
 if($running.Count){
  try{
   $owner=Read-Control 'Status'
   if($owner.appVersion -cne "$installed"){throw 'Installed/running version differs'}
   Stop-UpdateHost $owner
  }catch{
   if(!$Force -or $_.Exception.Message -notmatch 'APP_CONTROL_UNREACHABLE|APP_CONTROL_BUSY_NOT_SENT|APP_CONTROL_RESPONSE_UNCONFIRMED'){throw}
   # Explicit owner Force when the old Host control pipe is unresponsive: close only the exact installed Host image.
   foreach($proc in $running){
    if($proc.ExecutablePath -ieq $exe){
     try{[Diagnostics.Process]::GetProcessById([int]$proc.ProcessId).Kill()}catch{}
    }
   }
  }
 }
 $until=[datetime]::UtcNow.AddSeconds(30)
 while(@(Get-CimInstance Win32_Process -Filter "Name='ai-work-router.exe'"|Where-Object {$_.ExecutablePath -ieq $exe}).Count){if([datetime]::UtcNow -ge $until){throw 'Installed Host still running'};Start-Sleep -Milliseconds 250}
 $databaseBackup=$null
 if($BackupDatabase){try{$databaseBackup=Backup-StoppedDatabase $StorageRoot $Version}catch{
  # Nothing is installed yet: bring the current version back before reporting.
  $reason=$_;try{$null=Start-UpdatedHost -TargetVersion "$installed" -TargetExecutable $exe}catch{};throw $reason}}
 $priorTemp=$env:TEMP;$priorTmp=$env:TMP;$scratch=Join-Path $StorageRoot 'temp';New-Item -ItemType Directory -Path $scratch -Force|Out-Null
 try{$env:TEMP=$scratch;$env:TMP=$scratch;$setup=Start-Process -FilePath $package -ArgumentList "/S /UPDATE /D=$installRoot" -WindowStyle Hidden -Wait -PassThru}finally{$env:TEMP=$priorTemp;$env:TMP=$priorTmp}
 if($setup.ExitCode -ne 0){throw "Installer exit $($setup.ExitCode)"}
 Assert-Hash $exe $NativeSha256
 if((Get-Item -LiteralPath $exe).VersionInfo.ProductVersion -cne $Version){throw 'Installed version differs'}
 $ready=Start-UpdatedHost -TargetVersion $Version -TargetExecutable $exe
 $restartUnlocked=$null
 try{
  $installedControl=Join-Path $installRoot 'app-control/control.ps1'
  if(Test-Path -LiteralPath $installedControl){
   $unlockLines=& $installedControl -Command AcknowledgeRestartUnknowns -Executable $exe 2>&1
   if($LASTEXITCODE -eq 0){$restartUnlocked=($unlockLines -join "`n")|ConvertFrom-Json}
  }
 }catch{}finally{$global:LASTEXITCODE=0}
 $result=@{state='INSTALLED_AND_RUNNING';version=$ready.appVersion;pid=$ready.pid;backups=[bool]$databaseBackup;databaseBackup=$databaseBackup;automaticTaskReplay=$false;restartUnknownsUnlocked=$restartUnlocked;nextAction='HOST_RESTART_ACK_UNKNOWN receipts were unlocked without resending; management compares the exported IDs and continues interrupted work manually.'}
 $result.claudePlugin=Invoke-UpdatedClaudeConnection -Ready $ready -Enabled:$ConnectClaudePlugin
 $result+=$before
 $result|ConvertTo-Json -Depth 6
 $global:LASTEXITCODE=0
}finally{$lock.Dispose()}
