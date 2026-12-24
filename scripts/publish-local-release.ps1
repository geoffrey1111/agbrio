#Requires -Version 7.2
# Local artifact verification/retention only. Never uploads, installs or restarts.
[CmdletBinding()]
param([Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+-rc\.\d+$')][string]$Version,
 [Parameter(Mandatory)][string]$StagingDirectory)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'release-resources.ps1')
$repo=(Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$temporary=Join-Path $repo '.build-tmp';$target=Join-Path $repo 'target'
$staging=(Resolve-Path -LiteralPath $StagingDirectory).Path
if(($repo -notin 'D:\desktop\starling-agents','D:\desktop\agbrio') -or $staging -ine (Join-Path $temporary 'signing')){throw 'GENERATED_STAGING_IDENTITY_REQUIRED'}
if((Get-Volume -DriveLetter D).SizeRemaining -lt 20000000000){throw 'D_BELOW_20GB_STOP_VERIFICATION'}
if(-not ('AgbrioReleaseErrorMode' -as [type])){Add-Type -TypeDefinition 'using System.Runtime.InteropServices; public static class AgbrioReleaseErrorMode { [DllImport("kernel32.dll")] public static extern uint SetErrorMode(uint mode); }'}
$oldMode=[AgbrioReleaseErrorMode]::SetErrorMode(32771)
try{
 $deps=Join-Path $target 'release/deps';$compilerArguments=@('--edition=2021',(Join-Path $PSScriptRoot 'verify-update-signature.rs'),'-L',('dependency='+$deps))
 foreach($crate in 'minisign_verify','base64ct','serde_json'){
  $library=Get-ChildItem -LiteralPath $deps -Filter ('lib'+$crate+'-*.rlib') | Select-Object -First 1
  if(!$library){throw ('SIGNATURE_LIBRARY_MISSING:'+ $crate)}
  $compilerArguments+=@('--extern',($crate+'='+$library.FullName))
 }
 $verifier=Join-Path $temporary 'verify-update-signature.exe';$compilerArguments+=@('-o',$verifier)
 Invoke-ReleaseProcess -FilePath rustc.exe -ProcessArguments $compilerArguments -MemoryRestartSafe
 Invoke-ReleaseProcess -FilePath $verifier -ProcessArguments @($staging,(Join-Path $repo 'src-tauri/tauri.conf.json'),$Version) -MemoryRestartSafe
}finally{[void][AgbrioReleaseErrorMode]::SetErrorMode($oldMode)}
$installer=Join-Path $staging ('Starling_'+$Version+'_x64-setup.exe')
$native=Get-Content -LiteralPath (Join-Path $staging 'native-bundle-proof.json') -Raw | ConvertFrom-Json
$frontend=Get-Content -LiteralPath (Join-Path $staging 'embedded-frontend-payload.json') -Raw | ConvertFrom-Json
if(!$native.nativeBytesOtherwiseIdentical -or !$native.onlyDocumentedBundleMarkerChanged -or !$frontend.passed){throw 'NATIVE_PAYLOAD_OR_FRONTEND_GATE_FAILED'}
$extracted=Join-Path $temporary 'resource-proof';New-Item -ItemType Directory -Path $extracted | Out-Null
& (Join-Path $env:ProgramFiles '7-Zip/7z.exe') x $installer 'starling-plugin/*' 'dist/*' ('-o'+$extracted) -y -bd -bso0
if($LASTEXITCODE -ne 0){throw 'RESOURCE_EXTRACTION_FAILED'}
$count=0
foreach($pair in @(@((Join-Path $repo 'tools/starling-plugin'),(Join-Path $extracted 'starling-plugin')),@((Join-Path $temporary 'frontend'),(Join-Path $extracted 'dist')))){
 foreach($file in Get-ChildItem -LiteralPath $pair[0] -File -Force -Recurse){
  $relative=[IO.Path]::GetRelativePath($pair[0],$file.FullName);$actual=Join-Path $pair[1] $relative
  if(!(Test-Path -LiteralPath $actual) -or (Get-FileHash -LiteralPath $actual).Hash -cne (Get-FileHash -LiteralPath $file.FullName).Hash){throw ('PACKED_RESOURCE_CHANGED:'+ $relative)}
  $count++
 }
}
$release=Join-Path $repo 'release';New-Item -ItemType Directory -Path $release -Force | Out-Null
$indexPath=Join-Path $release 'release-index.json';$entries=@()
if(Test-Path -LiteralPath $indexPath){$entries=@((Get-Content -LiteralPath $indexPath -Raw|ConvertFrom-Json).releases)}
$helpers=[ordered]@{}
foreach($name in 'update-local.ps1','storage-layout.ps1','control.ps1','export-running-conversations.ps1','read-update-active.mjs'){
 $key='tools/agbrio-control/'+$name;$helpers[$key]=(Get-FileHash -LiteralPath (Join-Path $repo $key)).Hash.ToLowerInvariant()
}
$entry=[ordered]@{version=$Version;sourceHead=(& git -C $repo rev-parse HEAD).Trim();installerSha256=(Get-FileHash -LiteralPath $installer).Hash.ToLowerInvariant();buildSha256=$native.expectedBuildSha256;nativeSha256=$native.bundledNativeSha256;signatureVerified=$true;tamperedBytesRejected=$true;embeddedFrontendFiles=@($frontend.javascriptFileNames).Count;resourceFilesVerified=$count;helpers=$helpers}
$entries=@($entries|Where-Object version -CNE $Version)+@($entry)
foreach($retained in $entries){$retained.helpers=$helpers}
Move-Item -LiteralPath $installer,($installer+'.sig') -Destination $release
Move-Item -LiteralPath (Join-Path $staging 'latest.json') -Destination (Join-Path $release ('Starling_'+$Version+'_latest.json'))
$installed=(Get-Item -LiteralPath 'D:/apps/AI Work Router/ai-work-router.exe').VersionInfo.ProductVersion
if($installed -notmatch '^\d+\.\d+\.\d+-rc\.\d+$'){throw 'INSTALLED_VERSION_UNCONFIRMED_NO_RETIREMENT'}
$keep=@($installed,$Version)|Select-Object -Unique
foreach($file in Get-ChildItem -LiteralPath $release -File){
 if($file.Name -match '^(?:Agbrio|Starling)_(\d+\.\d+\.\d+-rc\.\d+)_(x64-setup\.exe(?:\.sig)?|latest\.json)$' -and $Matches[1] -cnotin $keep){
  if($file.Attributes -band [IO.FileAttributes]::ReparsePoint){throw 'PACKAGE_REPARSE_POINT_NO_RETIREMENT'}
  Remove-Item -LiteralPath $file.FullName
 }
}
[ordered]@{releases=@($entries|Where-Object {$_.version -cin $keep})} | ConvertTo-Json -Depth 7 | Set-Content -LiteralPath $indexPath
$short='rc'+$Version.Split('-rc.')[1];$page=Join-Path $repo ('docs/releases/'+$short+'.md')
New-Item -ItemType Directory -Path (Split-Path -Parent $page) -Force | Out-Null
if(!(Test-Path -LiteralPath $page)){('# '+$short) | Set-Content -LiteralPath $page}
@('',('Installer SHA256: `'+$entry.installerSha256+'`'),('Source: `'+$entry.sourceHead+'`; native payload: `'+$entry.nativeSha256+'`.'),('Checks: Release/custom-protocol, '+$entry.embeddedFrontendFiles+' embedded JS names, signature/tamper rejection, NSIS native bytes and '+$count+' frontend/plugin resource files passed.'),('Install: `pwsh -NoProfile -File '+($repo -replace '\\','/')+'/scripts/update-release.ps1 -Version '+$Version+'` (general manager only).')) | Add-Content -LiteralPath $page
# Remove only generated package duplicates and this fixed build-temporary root.
foreach($name in @("Starling_${Version}_x64-setup.exe","Starling_${Version}_x64-setup.exe.sig")){
 $duplicate=Join-Path $target ('release/bundle/nsis/'+$name)
 if(Test-Path -LiteralPath $duplicate){Remove-Item -LiteralPath $duplicate}
}
$resolved=(Resolve-Path -LiteralPath $temporary).Path
if($resolved -ine (Join-Path $repo '.build-tmp') -or ((Get-Item -LiteralPath $resolved).Attributes -band [IO.FileAttributes]::ReparsePoint) -or @(Get-ChildItem -LiteralPath $resolved -Force -Recurse|Where-Object {$_.Attributes -band [IO.FileAttributes]::ReparsePoint}).Count){throw 'TEMP_CLEANUP_REPARSE_GUARD'}
Remove-Item -LiteralPath $resolved -Recurse
Write-Output ('LOCAL_SIGNED_RELEASE_READY: '+(Join-Path $release ('Starling_'+$Version+'_x64-setup.exe')))
