#Requires -Version 7.2
[CmdletBinding()]
param(
 [string]$Executable=(Join-Path $PSScriptRoot '../ai-work-router.exe'),
 [string]$StorageRoot='',
 [string]$Reader=(Join-Path $PSScriptRoot 'read-update-active.mjs'),
 [string]$NodeExecutable='',
 [string]$OutputFile=''
)
$ErrorActionPreference='Stop'
[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
$OutputEncoding=[Text.UTF8Encoding]::new($false)
try{
 if(!$StorageRoot){$sid=[Security.Principal.WindowsIdentity]::GetCurrent().User.Value;$StorageRoot="D:/apps/AgbrioData/$sid"}
 if(!$NodeExecutable){$NodeExecutable=Join-Path (Split-Path -Parent ([IO.Path]::GetFullPath($Executable))) 'browser-executor-node.exe'}
 $homePath=if($env:CODEX_HOME){$env:CODEX_HOME}else{Join-Path $env:USERPROFILE '.codex'}
 $profile=Join-Path $StorageRoot 'AIWorkRouter/data/router.db'
 $lines=& $NodeExecutable $Reader $profile $homePath 2>$null
 if($LASTEXITCODE -ne 0){throw 'RUNNING_EXPORT_READ_FAILED'}
 $snapshot=($lines -join "`n")|ConvertFrom-Json
 if($snapshot.errorCode -or $null -eq $snapshot.runningConversations){throw 'RUNNING_EXPORT_READ_FAILED'}
 if(!$OutputFile){$name=([datetime]::UtcNow.ToString('yyyyMMdd-HHmmssfff'))+'-'+([guid]::NewGuid().ToString('N'))+'.json';$OutputFile=Join-Path $StorageRoot ('updates/running-conversations/'+$name)}
 $OutputFile=[IO.Path]::GetFullPath($OutputFile)
 if([IO.Path]::GetPathRoot($OutputFile) -ieq [IO.Path]::GetPathRoot($env:SystemRoot)){throw 'RUNNING_EXPORT_MUST_BE_OFF_SYSTEM_DRIVE'}
 $record=@{schemaVersion=1;exportedAt=$snapshot.checkedAt;conversations=@($snapshot.runningConversations);unconfirmedCount=@($snapshot.unconfirmedConversations).Count}
 $json=$record|ConvertTo-Json -Depth 6
 New-Item -ItemType Directory -Path (Split-Path -Parent $OutputFile) -Force|Out-Null
 $bytes=[Text.UTF8Encoding]::new($false).GetBytes($json)
 $file=[IO.File]::Open($OutputFile,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::Read)
 try{$file.Write($bytes,0,$bytes.Length)}finally{$file.Dispose()}
 @{exportSucceeded=$true;exportPath=$OutputFile;runningConversations=@($snapshot.runningConversations);captureUnconfirmedCount=$record.unconfirmedCount}|ConvertTo-Json -Depth 6
}catch{
 @{exportSucceeded=$false;exportPath=$null;runningConversations=@();exportError=$_.Exception.Message}|ConvertTo-Json -Depth 4
}finally{$global:LASTEXITCODE=0}
