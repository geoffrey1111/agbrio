#Requires -Version 7.2
$ErrorActionPreference='Stop'
$fixture=Join-Path 'D:/desktop/临时处理' ('agbrio-hidden-storage-test-'+[guid]::NewGuid().ToString('N'))
$source=Join-Path $fixture 'local/AIWorkRouter'
$target=Join-Path $fixture 'root/AIWorkRouter'
$layout=(Resolve-Path (Join-Path $PSScriptRoot '../tools/agbrio-control/storage-layout.ps1')).Path
try{
 New-Item -ItemType Directory -Path "$source/.hidden-dir","$source/empty" -Force|Out-Null
 [IO.File]::WriteAllText("$source/.git",'synthetic worktree pointer')
 [IO.File]::WriteAllText("$source/.hidden-dir/system.dat",'synthetic immutable receipt')
 [IO.File]::SetAttributes("$source/.git",[IO.FileAttributes]::Hidden)
 $flags=[IO.FileAttributes]::Hidden -bor [IO.FileAttributes]::System -bor [IO.FileAttributes]::ReadOnly
 [IO.File]::SetAttributes("$source/.hidden-dir/system.dat",$flags)
 [IO.File]::SetAttributes("$source/.hidden-dir",[IO.FileAttributes]::Directory -bor [IO.FileAttributes]::Hidden)
 $invisible=$false
 try{Get-Item -LiteralPath "$source/.git" -ErrorAction Stop|Out-Null}catch{$invisible=$true}
 if(!$invisible){throw 'Original hidden-file lookup failure not reproduced'}
 $expected=@{}
 Get-ChildItem -LiteralPath $source -Recurse -File -Force|ForEach-Object {$expected[[IO.Path]::GetRelativePath($source,$_.FullName)]=(Get-FileHash -LiteralPath $_.FullName).Hash}
 & $layout -LocalDataRoot "$fixture/local" -StorageRoot "$fixture/root" -Executable "$fixture/never-run.exe" -Migrate -ProgressFile "$fixture/progress.json"|Out-Null
 foreach($relative in $expected.Keys){
  if((Get-FileHash -LiteralPath (Join-Path $target $relative)).Hash -cne $expected[$relative]){throw 'Hidden file content changed'}
  if((Get-FileHash -LiteralPath (Join-Path $source $relative)).Hash -cne $expected[$relative]){throw 'Legacy compatibility read changed'}
 }
 if(((Get-Item -LiteralPath "$target/.hidden-dir/system.dat" -Force).Attributes -band $flags) -ne $flags){throw 'File attributes lost'}
 if(!(Test-Path -LiteralPath "$target/empty" -PathType Container)){throw 'Empty directory lost'}
 & $layout -LocalDataRoot "$fixture/local" -StorageRoot "$fixture/root"|Out-Null
 $progress=Get-Content -LiteralPath "$fixture/progress.json" -Raw|ConvertFrom-Json
 if($progress.stage -ne 'COMPLETE' -or $progress.verifiedFiles -ne 2){throw 'Final progress receipt incorrect'}
 . $layout -FunctionsOnly
 $guardSource=Join-Path $fixture 'guard-source';$guardTarget=Join-Path $fixture 'guard-target'
 New-Item -ItemType Directory -Path $guardSource|Out-Null
 [IO.File]::WriteAllText("$guardSource/receipt.dat",'must remain in original tree')
 $runningExe=(Get-Process -Id $PID).Path
 $blocked=$false
 try{Move-AgbrioLayoutDirectory $guardSource $guardTarget "$fixture/retired" -StoppedExecutable $runningExe|Out-Null}catch{
  if($_.Exception.Message -notlike 'Host still running*'){throw};$blocked=$true
 }
 if(!$blocked -or (Test-Path -LiteralPath $guardTarget)){throw 'Running-process guard did not reject before copy'}
 $originalGuard=(Get-Command Assert-AgbrioStorageHostStopped).ScriptBlock
 $script:guardCalls=0
 function Assert-AgbrioStorageHostStopped {
  param([string]$StoppedExecutable)
  $script:guardCalls++
  if($script:guardCalls -ge 3){throw 'Host still running or restarted during migration; simulated restart'}
 }
 $blocked=$false
 try{Move-AgbrioLayoutDirectory $guardSource $guardTarget "$fixture/retired" -StoppedExecutable "$fixture/never-run.exe"|Out-Null}catch{
  if($_.Exception.Message -notlike 'Host still running*'){throw};$blocked=$true
 }finally{Set-Item Function:Assert-AgbrioStorageHostStopped $originalGuard}
 if(!$blocked -or ((Get-Item -LiteralPath $guardSource).Attributes -band [IO.FileAttributes]::ReparsePoint)){throw 'Late restart allowed a path switch'}
 if((Get-Content -LiteralPath "$guardSource/receipt.dat" -Raw) -cne 'must remain in original tree'){throw 'Original receipt changed on abort'}
 Write-Output 'STORAGE_HIDDEN_SYSTEM_READONLY_EMPTY_LEGACY_PROGRESS_AND_RESTART_GUARDS_PASS'
}finally{
 if(Test-Path -LiteralPath $fixture){
  $full=[IO.Path]::GetFullPath($fixture)
  if(!$full.StartsWith('D:\desktop\临时处理\agbrio-hidden-storage-test-',[StringComparison]::OrdinalIgnoreCase)){throw 'Unexpected test cleanup path'}
  $thread=if($env:CODEX_THREAD_ID -match '^[0-9a-f-]{36}$'){$env:CODEX_THREAD_ID.Substring(0,8)}else{'owner-test'}
  $trash=Join-Path 'D:/desktop/临时处理/_trash' ([datetime]::Now.ToString('yyyyMMdd')+'/'+$thread)
  New-Item -ItemType Directory -Path $trash -Force|Out-Null
  Move-Item -LiteralPath $fixture -Destination (Join-Path $trash ([IO.Path]::GetFileName($fixture))) -Force
 }
}
