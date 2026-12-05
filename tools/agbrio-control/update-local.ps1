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
 [string]$StorageRoot='',
 [string]$StorageLayoutScript=(Join-Path $PSScriptRoot 'storage-layout.ps1'),
 [switch]$ValidateOnly
)
$ErrorActionPreference='Stop'
function Assert-Hash([string]$Path,[string]$Expected){
 if((Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash -ine $Expected){throw "Checksum mismatch: $Path"}
}
function Read-Control([string]$Operation,[string]$Expected=''){
 $global:LASTEXITCODE=0
 $lines=& $control -Command $Operation -Executable $exe -ExpectedInstance $Expected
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
function Get-AgbrioBackupPlan([string]$Source){
 $root=[IO.Path]::GetFullPath($Source).TrimEnd([IO.Path]::DirectorySeparatorChar)
 $pending=[Collections.Generic.Stack[string]]::new();$pending.Push($root)
 $files=[Collections.Generic.List[object]]::new();$directories=[Collections.Generic.List[string]]::new();$links=[Collections.Generic.List[object]]::new();[long]$bytes=0
 while($pending.Count){
  $directory=$pending.Pop()
  foreach($item in Get-ChildItem -LiteralPath $directory -Force -ErrorAction Stop){
   $relative=[IO.Path]::GetRelativePath($root,$item.FullName)
   if($relative -eq '..' -or $relative.StartsWith('..'+[IO.Path]::DirectorySeparatorChar)){throw 'Backup entry escaped its source'}
   if($item.Attributes -band [IO.FileAttributes]::ReparsePoint){$links.Add(@{path=$relative;linkType=$item.LinkType;target=@($item.Target);attributes=[string]$item.Attributes});continue}
   if($item.PSIsContainer){$directories.Add($relative);$pending.Push($item.FullName)}
   else{$files.Add(@{path=$relative;length=[long]$item.Length});$bytes+=$item.Length}
  }
 }
 return @{root=$root;files=$files.ToArray();directories=$directories.ToArray();links=$links.ToArray();bytes=$bytes}
}
function Copy-AgbrioBackupTree([string]$Source,[string]$Destination,[string]$Manifest){
 $plan=Get-AgbrioBackupPlan $Source
 $target=[IO.Path]::GetFullPath($Destination)
 if($target.StartsWith($plan.root+[IO.Path]::DirectorySeparatorChar,[StringComparison]::OrdinalIgnoreCase) -or (Test-Path -LiteralPath $target)){throw 'Backup destination must be fresh and outside its source'}
 New-Item -ItemType Directory -Path $target|Out-Null
 foreach($relative in $plan.directories){New-Item -ItemType Directory -Path (Join-Path $target $relative) -Force|Out-Null}
 $count=0;$progress=[Diagnostics.Stopwatch]::StartNew()
 foreach($entry in $plan.files){
  $original=Join-Path $plan.root $entry.path;$copy=Join-Path $target $entry.path
  if((Get-Item -LiteralPath $original -Force).Attributes -band [IO.FileAttributes]::ReparsePoint){throw 'Backup source changed into a link'}
  Copy-Item -LiteralPath $original -Destination $copy -ErrorAction Stop
  if((Get-Item -LiteralPath $copy -Force).Length -ne $entry.length){throw 'Backup copy length differs'}
  if($entry.path -in 'router.db','ai-work-router.exe'){
   if((Get-FileHash -LiteralPath $original).Hash -cne (Get-FileHash -LiteralPath $copy).Hash){throw 'Critical backup bytes differ'}
  }
  $count++
  if($progress.ElapsedMilliseconds -gt 3000){Write-Host "Backup COPYING: $count/$($plan.files.Count) files; linked aliases are recorded without traversal.";$progress.Restart()}
 }
 @{source=$plan.root;destination=$target;filesCopied=$count;bytesCopied=$plan.bytes;links=$plan.links;linkPolicy='RECORD_ONLY_NEVER_FOLLOW';criticalFilesHashVerified=$true}|ConvertTo-Json -Depth 8|Set-Content -LiteralPath $Manifest -Encoding utf8
 Write-Host "Backup VERIFIED: $count files, $($plan.links.Count) link records; no linked payload was traversed."
}
function Matching-Processes{
 @(Get-CimInstance Win32_Process -Filter "Name='ai-work-router.exe'" | Where-Object {$_.ExecutablePath -ieq $exe})
}
function Assert-ConversationCheckpoint($Owner){
 $checkpoint=Get-Content -LiteralPath $ConversationCheckpoint -Raw|ConvertFrom-Json
 $age=[DateTime]::UtcNow-([DateTime]$checkpoint.observedAt).ToUniversalTime()
 if($checkpoint.schemaVersion -ne 1 -or $checkpoint.instanceId -cne $Owner.instanceId -or $checkpoint.version -cne $Owner.appVersion -or !$checkpoint.observedAt -or $age -gt [TimeSpan]::FromMinutes(5) -or $age -lt [TimeSpan]::FromSeconds(-30) -or !$checkpoint.PSObject.Properties['conversations']){throw 'Update conversation checkpoint is stale, invalid or belongs to another Host; no shutdown requested'}
}
function Read-UpdateReadiness($Owner){
 try{return Read-Control 'UpdateReadiness' $Owner.instanceId}catch{
  if($_.Exception.Message -notmatch 'APP_CONTROL_COMMAND_UNSUPPORTED'){throw}
 }
 # First transition from an older Host: cached rows can veto a stop, but cannot
 # provide the new atomic guard. Require the owner's explicit idle window.
 $zones=Read-Control 'ListManagementZones' $Owner.instanceId
 $rows=@(@($zones.candidates)+@($zones.zones|ForEach-Object {$_.members}|ForEach-Object {$_.conversation}))
 $rows=@($rows|Where-Object {$_.threadId -and $_.watchEnabled -and $_.provider -ne 'CLAUDE_CODE'}|Sort-Object threadId -Unique)
 $now=[DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
 $busy=@($rows|Where-Object {!$_.available -or $now-[long]$_.checkedAt -gt 120000 -or $_.state -notin @('IDLE','RESULT_READY','INTERRUPTED','FAILED') }|ForEach-Object {@{threadId=$_.threadId;turnId=$null;reason='LEGACY_WATCH_NOT_PROVEN_IDLE';state=$_.state}})
 @{ready=($rows.Count -gt 0 -and $busy.Count -eq 0);blockers=$busy;conversations=$rows;guardMode='LEGACY_CACHED_REQUIRES_OWNER_IDLE_WINDOW';providerPolling=$false}
}
function Wait-UpdateIdle($Owner,[int]$TimeoutSeconds=0,[int]$PollMilliseconds=5000){
 $deadline=[DateTime]::UtcNow.AddSeconds($TimeoutSeconds)
 do{
  $fresh=Read-Control 'Status' $Owner.instanceId
  if($fresh.instanceId -cne $Owner.instanceId -or $fresh.appVersion -cne $Owner.appVersion){throw 'APP_CONTROL_INSTANCE_CHANGED'}
  try{$ready=Read-UpdateReadiness $Owner}catch{
   if($_.Exception.Message -notmatch 'APP_CONTROL_UPDATE_WRITER_BUSY'){throw}
   $ready=@{ready=$false;blockers=@(@{reason='UPDATE_WRITER_BUSY'})}
  }
  if($ready.ready){$snapshot=[pscustomobject]$ready;$snapshot|Add-Member -NotePropertyName observedAt -NotePropertyValue ([DateTime]::UtcNow.ToString('o')) -Force;return $snapshot}
  Write-Host ('Update waiting for idle; no shutdown requested. '+($ready.blockers|ConvertTo-Json -Depth 5 -Compress))
  if([DateTime]::UtcNow -ge $deadline){throw 'APP_CONTROL_BUSY_TURNS: no shutdown requested; use an idle window or WaitForIdleSeconds'}
  if($PollMilliseconds -gt 0){Start-Sleep -Milliseconds $PollMilliseconds}
 }while($true)
}
function Assert-UpdateIdleWindow($Idle,[bool]$LegacyConfirmed){
 if(!$Idle.ready){throw 'APP_CONTROL_BUSY_TURNS: no shutdown requested'}
 if($Idle.guardMode -ne 'NATIVE_ATOMIC_SHUTDOWN' -and !$LegacyConfirmed){throw 'LEGACY_IDLE_WINDOW_CONFIRMATION_REQUIRED: older Host lacks atomic shutdown guard; no shutdown requested'}
}
$package=(Resolve-Path -LiteralPath $Installer).Path
$exe=(Resolve-Path -LiteralPath $Executable).Path
$installRoot=Split-Path $exe -Parent
$control=if($ControlScript){(Resolve-Path -LiteralPath $ControlScript).Path}else{Join-Path $installRoot 'app-control/control.ps1'}
if([IO.Path]::GetFileName($exe) -ine 'ai-work-router.exe' -or !(Test-Path -LiteralPath $control -PathType Leaf)){throw 'Existing Agbrio installation and CLI required'}
foreach($path in @($package,$exe,$installRoot,$control)){
 if((Get-Item -LiteralPath $path).Attributes -band [IO.FileAttributes]::ReparsePoint){throw "Unexpected linked path: $path"}
}
$desired=[semver]$Version
$installed=[semver](Get-Item -LiteralPath $exe).VersionInfo.ProductVersion
if($installed -gt $desired){throw 'A newer Agbrio is installed; refusing downgrade'}
if($package.StartsWith($installRoot+[IO.Path]::DirectorySeparatorChar,[StringComparison]::OrdinalIgnoreCase)){throw 'Keep the update package outside the installation directory'}
Assert-Hash $package $InstallerSha256
# All capacity and migration checks run before asking the live Host to exit.
if(!(Test-Path -LiteralPath $StorageLayoutScript -PathType Leaf)){throw 'Storage layout helper missing; no shutdown requested'}
$legacyLock=Join-Path $env:LOCALAPPDATA 'AIWorkRouter/updates/local-update.lock'
if(Test-Path -LiteralPath $legacyLock){
 try{$legacyProbe=[IO.File]::Open($legacyLock,[IO.FileMode]::Open,[IO.FileAccess]::Read,[IO.FileShare]::None);$legacyProbe.Dispose()}
 catch{throw 'Another legacy updater or backup relocation is active. No shutdown requested.'}
}
$storagePlan=(& $StorageLayoutScript -StorageRoot $StorageRoot -ValidateOnly | Out-String | ConvertFrom-Json)
$StorageRoot=[string]$storagePlan.root
foreach($pair in @(@('AIWorkRouter','AIWorkRouter'),@('com.geoffrey.aiworkrouter','WebView'),@('com.geoffrey.agbrio.demo','legacy-demo'))){
 $original=Join-Path $env:LOCALAPPDATA $pair[0];$destination=Join-Path $StorageRoot $pair[1]
 if((Test-Path -LiteralPath $original) -and !((Get-Item -LiteralPath $original -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) -and (Test-Path -LiteralPath $destination)){throw "Previous incomplete migration destination needs review BEFORE shutdown: $destination"}
}

$profile=Join-Path $env:LOCALAPPDATA 'AIWorkRouter/data'
$installationBytes=[long](Get-AgbrioBackupPlan $installRoot).bytes
$profileBytes=if(Test-Path -LiteralPath $profile){[long](Get-AgbrioBackupPlan $profile).bytes}else{0}
$requiredBytes=$installationBytes*2+$profileBytes+$storagePlan.migrationRequiredBytes+(Get-Item -LiteralPath $package).Length*3
$availableBytes=[IO.DriveInfo]::new([IO.Path]::GetPathRoot($StorageRoot)).AvailableFreeSpace
if($availableBytes -lt $requiredBytes){throw "Insufficient non-system-drive space: need $requiredBytes bytes, available $availableBytes. No shutdown requested."}
if([IO.DriveInfo]::new([IO.Path]::GetPathRoot($env:SystemRoot)).AvailableFreeSpace -lt 512MB){throw 'Windows system drive has less than 512 MiB free; no shutdown requested'}
if($ValidateOnly){$owner=Read-Control 'Status';if($ConversationCheckpoint){Assert-ConversationCheckpoint $owner};$readiness=Read-UpdateReadiness $owner;[pscustomobject]@{state='VALIDATED_ONLY';installedVersion="$installed";targetVersion=$Version;installer=$package;storageRoot=$StorageRoot;backupRoot=(Join-Path $StorageRoot 'updates/backups');requiredBytes=$requiredBytes;availableBytes=$availableBytes;updateReadiness=$readiness;stopped=$false;installed=$false}|ConvertTo-Json -Depth 8;return}

& $StorageLayoutScript -StorageRoot $StorageRoot -InitializeRootOnly
$updateRoot=Join-Path $StorageRoot 'updates'
New-Item -ItemType Directory -Path $updateRoot -Force | Out-Null
# An exclusive local file lock prevents two copies from stopping/installing together.
$lock=[IO.File]::Open((Join-Path $updateRoot 'local-update.lock'),[IO.FileMode]::OpenOrCreate,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None)
$backup=$null
$installationVerified=$false
try{
 if($installed -eq $desired){
  Assert-Hash $exe $NativeSha256
  $installationVerified=$true
  $running=Start-UpdatedHost -TargetVersion $Version -TargetExecutable $exe
  if($running.appVersion -cne $Version){throw 'Running Host version differs'}
  Write-Host "Agbrio $Version is already installed and running."
  return
 }
 try{[Diagnostics.Process]::GetCurrentProcess().PriorityClass='BelowNormal'}catch{Write-Warning 'Could not lower updater priority'}
 Write-Host "Updating Agbrio $installed -> $Version. Please keep this window open."
 if((Matching-Processes).Count){
  $old=Read-Control 'Status'
  if($old.appVersion -cne "$installed"){throw 'Installed/running version differs; no shutdown requested'}
  if($ConversationCheckpoint){
   Assert-ConversationCheckpoint $old
  }
  $idle=Wait-UpdateIdle $old -TimeoutSeconds $WaitForIdleSeconds
  Assert-UpdateIdleWindow $idle ([bool]$LegacyIdleWindowConfirmed)
  $stopped=Read-Control 'Stop' $old.instanceId
  if($stopped.state -ne 'STOPPED'){throw 'Old Host exit is unconfirmed'}
 }
 $deadline=[DateTime]::UtcNow.AddSeconds(30)
 while((Matching-Processes).Count){
  if([DateTime]::UtcNow -ge $deadline){throw 'An Agbrio process still holds the installation. No force kill or installation attempted.'}
  Start-Sleep -Milliseconds 250
 }
 $backup=Join-Path $updateRoot ('backups/'+$installed+'-'+[DateTime]::UtcNow.ToString('yyyyMMdd-HHmmss')+'-'+[guid]::NewGuid().ToString('N'))
 New-Item -ItemType Directory -Path $backup | Out-Null
 if($idle){@{observedAt=$idle.observedAt;oldInstance=$old.instanceId;readiness=$idle;legacyIdleWindowConfirmed=[bool]$LegacyIdleWindowConfirmed}|ConvertTo-Json -Depth 10|Set-Content -LiteralPath (Join-Path $backup 'idle-before-shutdown.json') -Encoding utf8}
 if($ConversationCheckpoint){Copy-Item -LiteralPath $ConversationCheckpoint -Destination (Join-Path $backup 'conversations-before.json')}
 Write-Host "Backing up installation and profile to $backup"
 Copy-AgbrioBackupTree $installRoot (Join-Path $backup 'installation') (Join-Path $backup 'installation-backup-manifest.json')
 if(Test-Path -LiteralPath $profile){Copy-AgbrioBackupTree $profile (Join-Path $backup 'data') (Join-Path $backup 'data-backup-manifest.json')}
 if((Matching-Processes).Count){throw 'Agbrio restarted during backup; installation cancelled'}
 $webviewDeadline=[datetime]::UtcNow.AddSeconds(30)
 $legacyWebview=Join-Path $env:LOCALAPPDATA 'com.geoffrey.aiworkrouter'
 while(@(Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" | Where-Object {$_.CommandLine -and $_.CommandLine.Contains($legacyWebview,[StringComparison]::OrdinalIgnoreCase)}).Count){
  if([datetime]::UtcNow -ge $webviewDeadline){throw 'Agbrio WebView still running; no migration or installation attempted'}
  Start-Sleep -Milliseconds 250
 }
 & $StorageLayoutScript -StorageRoot $StorageRoot -Executable $exe -Migrate -ProgressFile (Join-Path $backup 'migration-progress.json') | Tee-Object -FilePath (Join-Path $backup 'storage-migration.txt')
 if((Matching-Processes).Count){throw 'Agbrio restarted during migration; installation cancelled'}
 Assert-Hash $package $InstallerSha256
 # NSIS /D must be last and unquoted: all remaining characters are the path.
 $installerTemp=Join-Path $StorageRoot ('temp/install-'+[guid]::NewGuid().ToString('N'))
 New-Item -ItemType Directory -Path $installerTemp -Force | Out-Null
 $priorTemp=$env:TEMP;$priorTmp=$env:TMP
 try{
  $env:TEMP=$installerTemp;$env:TMP=$installerTemp
  $setup=Start-Process -FilePath $package -ArgumentList "/S /UPDATE /D=$installRoot" -WindowStyle Hidden -Wait -PassThru
 }finally{$env:TEMP=$priorTemp;$env:TMP=$priorTmp}
 if($setup.ExitCode -ne 0){throw "Installer exited with code $($setup.ExitCode)"}
 Assert-Hash $exe $NativeSha256
 if((Get-Item -LiteralPath $exe).VersionInfo.ProductVersion -cne $Version){throw 'Installed executable version differs'}
 $installationVerified=$true
 [ordered]@{state='INSTALLED_AWAITING_READINESS';version=$Version;nativeSha256=$NativeSha256;observedAt=[datetime]::UtcNow.ToString('o')}|ConvertTo-Json|Set-Content -LiteralPath (Join-Path $backup 'installation-verified.json') -Encoding utf8
 $new=Start-UpdatedHost -TargetVersion $Version -TargetExecutable $exe
 if($new.state -ne 'RUNNING' -or $new.appVersion -cne $Version){throw 'New Host readiness is unconfirmed'}
 try{$post=Read-UpdateReadiness $new}catch{$post=@{observation='UNCONFIRMED';error=$_.Exception.Message}}
 $newInterruptions=@($post.conversations|Where-Object {$_.state -eq 'INTERRUPTED'}|Where-Object {$after=$_;@($idle.conversations|Where-Object {$_.threadId -ceq $after.threadId -and $_.generation -eq $after.generation -and $_.state -ne 'INTERRUPTED'}).Count})
 @{observedAt=[DateTime]::UtcNow.ToString('o');readiness=$post;newInterruptedSnapshots=$newInterruptions;note='Snapshot comparison only; never continue or replay interrupted tasks'}|ConvertTo-Json -Depth 10|Set-Content -LiteralPath (Join-Path $backup 'tasks-after-readiness.json') -Encoding utf8
 if($newInterruptions.Count){Write-Warning 'New interrupted snapshots found after update; inspect original turns. No automatic continuation.'}
 $receipt=[ordered]@{state='INSTALLED_AND_RUNNING';version=$Version;installedAt=[DateTime]::UtcNow.ToString('o');installerSha256=$InstallerSha256;nativeSha256=$NativeSha256;instanceId=$new.instanceId;pid=$new.pid;backup=$backup;storageRoot=$StorageRoot;installerTemp=$installerTemp;taskContinuationVerified=$false;conversationCheckpoint=if($ConversationCheckpoint){Join-Path $backup 'conversations-before.json'}else{$null}}
 $receipt|ConvertTo-Json|Set-Content -LiteralPath (Join-Path $backup 'receipt.json') -Encoding utf8
 $receipt|ConvertTo-Json
}catch{
 if($installationVerified){Write-Warning "Installation bytes verified; startup verification remains unconfirmed: $($_.Exception.Message)"}else{Write-Warning "Update stopped before installation verification: $($_.Exception.Message)"}
 if($backup){Write-Warning "Backup retained at $backup. No automatic rollback or task replay was attempted."}
 throw
}finally{$lock.Dispose()}
