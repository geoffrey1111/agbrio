#Requires -Version 7.2
[CmdletBinding()]
param([Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+-rc\.\d+$')][string]$Version,
 [switch]$ValidateOnly,[switch]$ConnectClaudePlugin,[switch]$BackupDatabase,[switch]$Force=$true)
$ErrorActionPreference='Stop'
$repo=(Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$release=Join-Path $repo 'release'
$index=Get-Content -LiteralPath (Join-Path $release 'release-index.json') -Raw | ConvertFrom-Json
$entry=@($index.releases|Where-Object version -CEQ $Version)
if($entry.Count -ne 1){throw 'EXACT_RELEASE_NOT_FOUND'}
$entry=$entry[0];
# Packages up to rc.284 carry the earlier product name; a signed file is never renamed.
$installer=@('Starling_','Agbrio_')|ForEach-Object {Join-Path $release ($_+$Version+'_x64-setup.exe')}|Where-Object {Test-Path -LiteralPath $_}|Select-Object -First 1
if(!$installer){throw 'EXACT_PACKAGE_NOT_FOUND'}
if((Get-FileHash -LiteralPath $installer).Hash -ine $entry.installerSha256){throw 'PINNED_INSTALLER_CHANGED'}
foreach($p in $entry.helpers.PSObject.Properties){
 if((Get-FileHash -LiteralPath (Join-Path $repo $p.Name)).Hash -ine $p.Value){throw ('PINNED_HELPER_CHANGED:'+ $p.Name)}
}
if(!$ValidateOnly){
 $ancestorId=$PID;$seen=[Collections.Generic.HashSet[int]]::new()
 while($ancestorId -gt 0 -and $seen.Add($ancestorId)){
  $ancestor=Get-CimInstance Win32_Process -Property ProcessId,ParentProcessId,Name,ExecutablePath -Filter "ProcessId=$ancestorId"
  if(!$ancestor){break};if($ancestor.Name -ieq 'ai-work-router.exe'){throw 'RUN_FROM_INDEPENDENT_POWERSHELL_NOT_HOST_CHILD'}
  $ancestorId=[int]$ancestor.ParentProcessId
 }
}
$tools=Join-Path $repo 'tools/agbrio-control';$global:LASTEXITCODE=0
& (Join-Path $tools 'update-local.ps1') -Installer $installer -InstallerSha256 $entry.installerSha256 -Version $Version -NativeSha256 $entry.nativeSha256 -Executable 'D:/apps/AI Work Router/ai-work-router.exe' -ControlScript (Join-Path $tools 'control.ps1') -StorageLayoutScript (Join-Path $tools 'storage-layout.ps1') -ExportScript (Join-Path $tools 'export-running-conversations.ps1') -ActiveReader (Join-Path $tools 'read-update-active.mjs') -NodeExecutable 'D:/apps/AI Work Router/browser-executor-node.exe' -ConnectClaudePlugin:$ConnectClaudePlugin -BackupDatabase:$BackupDatabase -ValidateOnly:$ValidateOnly -Force:$Force
if($LASTEXITCODE -ne 0){throw ('UPDATE_FAILED_EXIT_'+$LASTEXITCODE)}
