#Requires -Version 7.2
[CmdletBinding()]
param(
 [string]$StorageRoot='',
 [string]$LocalDataRoot=$env:LOCALAPPDATA,
 [string]$Executable='',
 [string]$ProgressFile='',
 [switch]$Migrate,
 [switch]$ValidateOnly,
 [switch]$FunctionsOnly,
 [switch]$InitializeRootOnly
)
$ErrorActionPreference='Stop'
function Get-AgbrioStorageRoot {
 param([string]$Override='')
 $selected=if($Override){$Override}elseif($env:AGBRIO_STORAGE_ROOT){$env:AGBRIO_STORAGE_ROOT}else{Join-Path 'D:/apps/AgbrioData' ([Security.Principal.WindowsIdentity]::GetCurrent().User.Value)}
 if(![IO.Path]::IsPathFullyQualified($selected)){throw 'Starling storage must be an absolute path'}
 $selected=[IO.Path]::GetFullPath($selected)
 if([IO.Path]::GetPathRoot($selected) -ieq [IO.Path]::GetPathRoot($env:SystemRoot)){throw 'Starling storage must be outside the Windows system drive'}
 return $selected
}
function Get-AgbrioLayout {
 param([string]$Root,[string]$LocalRoot)
 $rows=@(
  [pscustomobject]@{source=(Join-Path $LocalRoot 'AIWorkRouter');target=(Join-Path $Root 'AIWorkRouter')},
  [pscustomobject]@{source=(Join-Path $LocalRoot 'com.geoffrey.aiworkrouter');target=(Join-Path $Root 'WebView')}
 )
 $demo=Join-Path $LocalRoot 'com.geoffrey.agbrio.demo'
 if(Test-Path -LiteralPath $demo){$rows+=[pscustomobject]@{source=$demo;target=(Join-Path $Root 'legacy-demo')}}
 return $rows
}
function Test-AgbrioLayoutLink {
 param([string]$Source,[string]$Target)
 $item=Get-Item -LiteralPath $Source -Force -ErrorAction SilentlyContinue
 if(!$item){return $false}
 if(!($item.Attributes -band [IO.FileAttributes]::ReparsePoint)){return $false}
 if($item.LinkType -ne 'Junction' -or !$item.Target -or [IO.Path]::GetFullPath([string]@($item.Target)[0]) -ine [IO.Path]::GetFullPath($Target)){throw "Unexpected storage link: $Source"}
 return $true
}
function Get-AgbrioDirectoryBytes {
 param([string]$Path)
 if(!(Test-Path -LiteralPath $Path)){return [long]0}
 if((Get-Item -LiteralPath $Path -Force).Attributes -band [IO.FileAttributes]::ReparsePoint){throw "Unexpected linked size root: $Path"}
 return [long]((Get-ChildItem -LiteralPath $Path -Recurse -File -Force -ErrorAction Stop | Measure-Object Length -Sum).Sum)
}
function Get-AgbrioStoragePlan {
 param([string]$Root,[string]$LocalRoot)
 $total=[long]0
 foreach($row in (Get-AgbrioLayout $Root $LocalRoot)){
  if(!(Test-AgbrioLayoutLink $row.source $row.target)){$total+=Get-AgbrioDirectoryBytes $row.source}
 }
 return [pscustomobject]@{root=$Root;legacyBytes=$total;migrationRequiredBytes=($total*2+3GB);ready=($total -eq 0 -and (Test-AgbrioLayoutLink (Join-Path $LocalRoot 'AIWorkRouter') (Join-Path $Root 'AIWorkRouter')))}
}
function Initialize-AgbrioPrivateRoot {
 param([string]$Root)
 foreach($parent in @($Root,(Split-Path $Root -Parent))){
  if((Test-Path -LiteralPath $parent) -and ((Get-Item -LiteralPath $parent -Force).Attributes -band [IO.FileAttributes]::ReparsePoint)){throw "Linked private storage root: $parent"}
 }
 New-Item -ItemType Directory -Path $Root -Force | Out-Null
 $ownerSid=[Security.Principal.WindowsIdentity]::GetCurrent().User.Value
 $icacls=Join-Path $env:SystemRoot 'System32/icacls.exe'
 & $icacls $Root '/inheritance:r' '/grant:r' ("*${ownerSid}:(OI)(CI)F") '*S-1-5-18:(OI)(CI)F' '*S-1-5-32-544:(OI)(CI)F' '/Q' | Out-Null
 if($LASTEXITCODE -ne 0){throw 'Could not protect private Starling storage'}
 $allowed=@($ownerSid,'S-1-5-18','S-1-5-32-544')
 foreach($rule in (Get-Acl -LiteralPath $Root).Access){
  $ruleSid=$rule.IdentityReference.Translate([Security.Principal.SecurityIdentifier]).Value
  if($rule.AccessControlType -eq 'Allow' -and $ruleSid -notin $allowed){throw 'Unexpected reader on private Starling storage'}
 }
}
function Assert-AgbrioStorageHostStopped {
 param([string]$StoppedExecutable)
 if(!$StoppedExecutable){return}
 $exact=[IO.Path]::GetFullPath($StoppedExecutable)
 $name=[IO.Path]::GetFileName($exact).Replace("'","''")
 $running=@(Get-CimInstance Win32_Process -Filter "Name='$name'" | Where-Object {!$_.ExecutablePath -or $_.ExecutablePath -ieq $exact})
 if($running.Count){throw 'Host still running or restarted during migration; no further storage switch allowed'}
}
function Write-AgbrioMigrationProgress {
 param([string]$Stage,[long]$Verified=0,[long]$Total=0,[long]$Bytes=0)
 $status=[ordered]@{stage=$Stage;verifiedFiles=$Verified;totalFiles=$Total;verifiedBytes=$Bytes;observedAt=[datetime]::UtcNow.ToString('o')}
 $verb=if($Stage -eq 'COPYING'){'copied'}else{'verified'}
 Write-Host ("Storage {0}: {1}/{2} files {4} ({3:N1} MiB)." -f $Stage,$Verified,$Total,($Bytes/1MB),$verb)
 if($ProgressFile){[IO.File]::WriteAllText($ProgressFile,($status|ConvertTo-Json -Compress))}
}
function Get-AgbrioStreamHash {
 param([string]$Path)
 $stream=[IO.File]::OpenRead($Path)
 try{return [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($stream))}finally{$stream.Dispose()}
}
function Move-AgbrioLayoutDirectory {
 param([string]$Source,[string]$Target,[string]$RetirementRoot,[string]$StoppedExecutable)
 Assert-AgbrioStorageHostStopped $StoppedExecutable
 if(Test-AgbrioLayoutLink $Source $Target){return}
 $sourceFull=[IO.Path]::GetFullPath($Source);$targetFull=[IO.Path]::GetFullPath($Target)
 if($targetFull.StartsWith($sourceFull+'\',[StringComparison]::OrdinalIgnoreCase) -or $sourceFull.StartsWith($targetFull+'\',[StringComparison]::OrdinalIgnoreCase)){throw 'Storage migration paths overlap'}
 if(!(Test-Path -LiteralPath $Source)){
  New-Item -ItemType Directory -Path $Target -Force | Out-Null
  Assert-AgbrioStorageHostStopped $StoppedExecutable
  New-Item -ItemType Junction -Path $Source -Target $Target | Out-Null
  return
 }
 if(Test-Path -LiteralPath $Target){throw "Destination already exists; retain both originals for review: $Target"}
 # Verify a complete new copy before switching any live path. Do not rewrite
 # database paths, request identities, hashes, OAuth or UNKNOWN receipts.
 $entries=@(Get-ChildItem -LiteralPath $Source -Recurse -Force -ErrorAction Stop)
 if($entries | Where-Object {$_.Attributes -band [IO.FileAttributes]::ReparsePoint}){throw "Nested links require separate review: $Source"}
 $files=@($entries | Where-Object {!$_.PSIsContainer})
 Write-AgbrioMigrationProgress 'COPYING' 0 $files.Count
 [IO.Directory]::CreateDirectory($Target)|Out-Null
 $directories=@($entries|Where-Object {$_.PSIsContainer}|Sort-Object {$_.FullName.Length})
 foreach($directory in $directories){[IO.Directory]::CreateDirectory([IO.Path]::Combine($Target,[IO.Path]::GetRelativePath($Source,$directory.FullName)))|Out-Null}
 $copied=[long]0;$copiedBytes=[long]0;$copyTimer=[Diagnostics.Stopwatch]::StartNew()
 foreach($file in $files){
  [IO.File]::Copy($file.FullName,[IO.Path]::Combine($Target,[IO.Path]::GetRelativePath($Source,$file.FullName)),$false)
  $copied++;$copiedBytes+=$file.Length
  if($copyTimer.ElapsedMilliseconds -ge 2000){
   Assert-AgbrioStorageHostStopped $StoppedExecutable
   Write-AgbrioMigrationProgress 'COPYING' $copied $files.Count $copiedBytes
   $copyTimer.Restart()
  }
 }
 foreach($directory in $directories){[IO.File]::SetAttributes([IO.Path]::Combine($Target,[IO.Path]::GetRelativePath($Source,$directory.FullName)),$directory.Attributes)}
 Write-AgbrioMigrationProgress 'COPYING' $copied $files.Count $copiedBytes
 Assert-AgbrioStorageHostStopped $StoppedExecutable
 Write-AgbrioMigrationProgress 'VERIFYING' 0 $files.Count
 $verified=[long]0;$verifiedBytes=[long]0;$timer=[Diagnostics.Stopwatch]::StartNew()
 foreach($file in $files){
  $copy=[IO.Path]::Combine($Target,[IO.Path]::GetRelativePath($Source,$file.FullName))
  $copyInfo=[IO.FileInfo]::new($copy)
  if(!$copyInfo.Exists -or $copyInfo.Length -ne $file.Length -or (Get-AgbrioStreamHash $copy) -cne (Get-AgbrioStreamHash $file.FullName)){throw "Migration copy verification failed: $($file.FullName)"}
  $verified++;$verifiedBytes+=$file.Length
  if($timer.ElapsedMilliseconds -ge 2000){
   Assert-AgbrioStorageHostStopped $StoppedExecutable
   Write-AgbrioMigrationProgress 'VERIFYING' $verified $files.Count $verifiedBytes
   $timer.Restart()
  }
 }
 if(@(Get-ChildItem -LiteralPath $Source -Recurse -File -Force).Count -ne $files.Count){throw 'Migration source changed during verification'}
 Assert-AgbrioStorageHostStopped $StoppedExecutable
 Write-AgbrioMigrationProgress 'SWITCHING' $verified $files.Count $verifiedBytes
 $parked=$Source+'.agbrio-relocated-'+[guid]::NewGuid().ToString('N')
 # Same-directory rename is atomic. If junction creation fails, restore the
 # original path before any Host is allowed to restart.
 Assert-AgbrioStorageHostStopped $StoppedExecutable
 Move-Item -LiteralPath $Source -Destination $parked -Force
 try{New-Item -ItemType Junction -Path $Source -Target $Target | Out-Null}catch{Move-Item -LiteralPath $parked -Destination $Source -Force;throw}
 New-Item -ItemType Directory -Path $RetirementRoot -Force | Out-Null
 $retired=Join-Path $RetirementRoot ([IO.Path]::GetFileName($parked))
 # Preserve the old complete tree using the owner's exact Move-only policy.
 Move-Item -LiteralPath $parked -Destination $retired -Force
 Write-AgbrioMigrationProgress 'COMPLETE' $verified $files.Count $verifiedBytes
 [pscustomobject]@{source=$Source;target=$Target;verifiedFiles=$files.Count;originalMovedTo=$retired}
}
if($FunctionsOnly){return}
$StorageRoot=Get-AgbrioStorageRoot $StorageRoot
if($InitializeRootOnly){Initialize-AgbrioPrivateRoot $StorageRoot;return}
$plan=Get-AgbrioStoragePlan $StorageRoot $LocalDataRoot
if($ValidateOnly){$plan|ConvertTo-Json;return}
if(!$Migrate -and $plan.legacyBytes -gt 0){throw 'AGBRIO_STORAGE_MIGRATION_REQUIRED: run the pinned independent updater before launching this version'}
if($Migrate -and !$Executable){throw 'Exact installed executable required for stopped-Host migration'}
if($Migrate){Assert-AgbrioStorageHostStopped $Executable}
if([IO.DriveInfo]::new([IO.Path]::GetPathRoot($StorageRoot)).AvailableFreeSpace -lt $plan.migrationRequiredBytes){throw 'Insufficient storage migration space; no live paths changed'}
Initialize-AgbrioPrivateRoot $StorageRoot
$retirement=Join-Path 'D:/desktop/临时处理/_trash' ([datetime]::Now.ToString('yyyyMMdd')+'/01a22f5c/storage-relocation-'+[guid]::NewGuid().ToString('N'))
foreach($row in (Get-AgbrioLayout $StorageRoot $LocalDataRoot)){Move-AgbrioLayoutDirectory $row.source $row.target $retirement -StoppedExecutable $Executable}
New-Item -ItemType Directory -Path (Join-Path $StorageRoot 'temp') -Force | Out-Null
[pscustomobject]@{state='STORAGE_READY';root=$StorageRoot;data=(Join-Path $StorageRoot 'AIWorkRouter/data');webview=(Join-Path $StorageRoot 'WebView');temp=(Join-Path $StorageRoot 'temp');legacyPathsAreCompatibilityJunctions=$true}|ConvertTo-Json
