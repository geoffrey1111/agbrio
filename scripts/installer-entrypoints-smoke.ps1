param([string]$UtilsPath='target/release/nsis/x64/utils.nsh')
$ErrorActionPreference='Stop'
# Execute the actual production NSIS repair macro only in isolated fixture
# directories. Never use the real Desktop, registry, Startup or pinned folder.
$utils=(Resolve-Path -LiteralPath $UtilsPath).Path
$hook=(Resolve-Path -LiteralPath 'src-tauri/brand-installer-hooks.nsh').Path
$root=Join-Path (Get-Location).Path ('runtime/installer-entrypoints-'+[guid]::NewGuid().ToString('N'))
$old=Join-Path $root 'Legacy App With Spaces'
$current=Join-Path $root 'Current App With Spaces'
$links=Join-Path $root 'Fixture Links'
New-Item -ItemType Directory -Path $old,$current,$links -Force|Out-Null
$oldExe=Join-Path $old 'ai-work-router.exe'
$newExe=Join-Path $current 'ai-work-router.exe'
[IO.File]::WriteAllText($oldExe,'fixture old executable, never run')
[IO.File]::WriteAllText($newExe,'fixture new executable, never run')
$registry='HKCU:\Software\StarlingIsolatedFixture'
if(Test-Path -LiteralPath $registry){throw 'FIXTURE_REGISTRY_ALREADY_PRESENT'}
$shell=New-Object -ComObject WScript.Shell
try {
 foreach($name in @('Agbrio','AI Work Router','Custom name','Pinned entry','Startup entry')){
  $link=$shell.CreateShortcut((Join-Path $links ($name+'.lnk')))
  $link.TargetPath=$oldExe;$link.Arguments='--fixture-preserve';$link.Save()
 }
 $foreign=Join-Path $links 'Unrelated.lnk'
 $link=$shell.CreateShortcut($foreign);$link.TargetPath=Join-Path $env:WINDIR 'System32/notepad.exe';$link.Save()
 $foreignHash=(Get-FileHash -LiteralPath $foreign).Hash
 foreach($pair in @(@('Codex (Agbrio shared)','launch.ps1'),@('Codex (return to normal)','return-normal.ps1'))){
  $link=$shell.CreateShortcut((Join-Path $links ($pair[0]+'.lnk')))
  $link.TargetPath=Join-Path $env:WINDIR 'System32/WindowsPowerShell/v1.0/powershell.exe'
  $link.Arguments='-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File "'+(Join-Path $current ('codex-shared\'+$pair[1]))+'"'
  $link.Save()
 }
 # Earlier product names: the entry of this exact copy goes, one for another copy stays.
 New-Item -ItemType Directory -Path (Join-Path $links 'Desktop'),(Join-Path $links 'Programs/Agbrio'),(Join-Path $links 'Programs/AI Work Router') -Force|Out-Null
 $retired=@((Join-Path $links 'Desktop/Agbrio.lnk'),(Join-Path $links 'Programs/Agbrio/Agbrio.lnk'))
 $kept=@((Join-Path $links 'Desktop/AI Work Router.lnk'),(Join-Path $links 'Programs/AI Work Router/AI Work Router.lnk'))
 foreach($path in $retired){$link=$shell.CreateShortcut($path);$link.TargetPath=$newExe;$link.Save()}
 foreach($path in $kept){$link=$shell.CreateShortcut($path);$link.TargetPath=$oldExe;$link.Save()}
 foreach($row in @(@('Agbrio',$current),@('AI Work Router',$old))){
  New-Item -Path "$registry\$($row[0])","$registry\Uninstall\$($row[0])" -Force|Out-Null
  Set-Item -LiteralPath "$registry\$($row[0])" -Value $row[1]
 }
 $bare=Join-Path $root 'Folder Without The App'
 foreach($base in $current,$bare){
  New-Item -ItemType Directory -Path (Join-Path $base 'dist/assets') -Force|Out-Null
  [IO.File]::WriteAllText((Join-Path $base 'dist/assets/main-old.js'),'old');[IO.File]::WriteAllText((Join-Path $base 'dist/index.html'),'page')
 }
 $binary=Join-Path $root 'fixture.exe'
 $fixture=Join-Path $root 'fixture.nsi'
 $source=@'
Unicode true
RequestExecutionLevel user
SilentInstall silent
Name "Starling entrypoint fixture"
OutFile "__BINARY__"
!include LogicLib.nsh
!include FileFunc.nsh
!include "Win\COM.nsh"
!include "__UTILS__"
!define MAINBINARYNAME "ai-work-router"
!define BUNDLEID "com.starling.isolated.fixture"
!define MANUKEY "Software\StarlingIsolatedFixture"
!define STARLING_UNINSTALL_ROOT "Software\StarlingIsolatedFixture\Uninstall"
!include "__HOOK__"
Section
 !insertmacro STARLING_CLEAR_WEB_FILES "__NEW__"
 !insertmacro STARLING_CLEAR_WEB_FILES "__BARE__"
 !insertmacro STARLING_RETIRE_ENTRIES "__LINKS__\Desktop" "__LINKS__\Programs" "__NEW__" "Agbrio"
 !insertmacro STARLING_RETIRE_ENTRIES "__LINKS__\Desktop" "__LINKS__\Programs" "__NEW__" "AI Work Router"
 !insertmacro STARLING_RETIRE_REGISTRATION "__NEW__" "Agbrio"
 !insertmacro STARLING_RETIRE_REGISTRATION "__NEW__" "AI Work Router"
 !insertmacro STARLING_REPAIR_LINKS "__LINKS__" "__OLD__" "__NEW__"
 !insertmacro STARLING_REMOVE_SHARED_ENTRY "__LINKS__" "__NEW__"
 !insertmacro STARLING_CREATE_CANONICAL_ENTRIES "__LINKS__\Desktop" "__LINKS__\Programs" "__NEW__"
SectionEnd
'@
 foreach($pair in @(@('__BINARY__',$binary),@('__UTILS__',$utils),@('__HOOK__',$hook),@('__LINKS__',$links),@('__OLD__',$old),@('__NEW__',$current),@('__BARE__',$bare))){$source=$source.Replace($pair[0],$pair[1])}
 [IO.File]::WriteAllText($fixture,$source,[Text.UTF8Encoding]::new($false))
 $targetDirectory=Split-Path (Split-Path (Split-Path (Split-Path $utils)))
 $makensis=Join-Path $targetDirectory '.tauri/NSIS/makensis.exe'
 if(!(Test-Path -LiteralPath $makensis)){$makensis=Join-Path $env:LOCALAPPDATA 'tauri/NSIS/makensis.exe'}
 & $makensis /V2 $fixture
 if($LASTEXITCODE -ne 0){throw 'NSIS_FIXTURE_COMPILE_FAILED'}
 foreach($round in 1..2){
  $run=Start-Process -FilePath $binary -WindowStyle Hidden -PassThru -Wait
  if($run.ExitCode -ne 0){throw 'NSIS_FIXTURE_FAILED'}
  foreach($file in Get-ChildItem -LiteralPath $links -Filter '*.lnk'){
   if($file.FullName -eq $foreign){continue}
   $link=$shell.CreateShortcut($file.FullName)
   if($link.TargetPath -ine $newExe -or $link.Arguments -cne '--fixture-preserve'){throw 'REPAIRED_LINK_TARGET_OR_ARGUMENTS_WRONG'}
  }
  if(Test-Path -LiteralPath (Join-Path $links 'Codex (Agbrio shared).lnk')){throw 'SHARED_ENTRY_NOT_REMOVED'}
  if(Test-Path -LiteralPath (Join-Path $links 'Codex (return to normal).lnk')){throw 'SHARED_ENTRY_NOT_REMOVED'}
  foreach($canonical in @((Join-Path $links 'Desktop/Starling.lnk'),(Join-Path $links 'Programs/Starling/Starling.lnk'))){if(!(Test-Path -LiteralPath $canonical)){throw 'CANONICAL_LINK_MISSING'};$canonicalLink=$shell.CreateShortcut($canonical);if($canonicalLink.TargetPath -ine $newExe){throw 'CANONICAL_LINK_TARGET_INVALID'};[void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($canonicalLink)}
  if((Test-Path -LiteralPath (Join-Path $current 'dist/assets')) -or !(Test-Path -LiteralPath (Join-Path $current 'dist/index.html')) -or !(Test-Path -LiteralPath $newExe)){throw 'STALE_WEB_FILES_WRONG'}
  if(!(Test-Path -LiteralPath (Join-Path $bare 'dist/assets/main-old.js'))){throw 'FOREIGN_FOLDER_CLEARED'}
  foreach($path in $retired){if(Test-Path -LiteralPath $path){throw 'EARLIER_ENTRY_NOT_RETIRED'}}
  foreach($path in $kept){if(!(Test-Path -LiteralPath $path)){throw 'OTHER_COPY_ENTRY_REMOVED'}}
  if(Test-Path -LiteralPath (Join-Path $links 'Programs/Agbrio')){throw 'EMPTY_MENU_FOLDER_LEFT'}
  if((Test-Path -LiteralPath "$registry\Agbrio") -or (Test-Path -LiteralPath "$registry\Uninstall\Agbrio")){throw 'EARLIER_REGISTRATION_NOT_RETIRED'}
  if(!(Test-Path -LiteralPath "$registry\AI Work Router") -or !(Test-Path -LiteralPath "$registry\Uninstall\AI Work Router")){throw 'OTHER_COPY_REGISTRATION_REMOVED'}
  if((Get-FileHash -LiteralPath $foreign).Hash -cne $foreignHash){throw 'FOREIGN_SHORTCUT_CHANGED'}
 }
 @{productionNSISRepair='PASS';sharedEntriesRemoved=2;staleWebFilesCleared=$true;earlierNameRetired=$true;otherCopyKept=$true;repairedLinks=5;canonicalLinks=2;pathWithSpaces=$true;repeatSafe=$true;argumentsPreserved=$true;unrelatedPreserved=$true;realShellChanges=0}|ConvertTo-Json -Compress
} finally {
 if(Test-Path -LiteralPath $registry){Remove-Item -LiteralPath $registry -Recurse}
 if($link){[void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($link)}
 [void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($shell)
}
# Fixture remains under runtime on failure for diagnosis; remove after PASS.
if((Resolve-Path -LiteralPath $root).Path.StartsWith((Join-Path (Get-Location).Path 'runtime/installer-entrypoints-'),[StringComparison]::OrdinalIgnoreCase)){
 Remove-Item -LiteralPath $root -Recurse -Force
 if(Test-Path -LiteralPath $root){throw 'FIXTURE_CLEANUP_FAILED'}
}
