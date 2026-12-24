#Requires -Version 7.2
[CmdletBinding()]
param([Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+-rc\.\d+$')][string]$Version,
 [Parameter(Mandatory)][string]$ClaudeEngine,
 [string]$SigningCredentialsDirectory='D:/apps/agbrio-signing',
 [switch]$BuildOnly)
$ErrorActionPreference='Stop'
$repo=(Resolve-Path (Join-Path $PSScriptRoot '..')).Path
if($repo -notin 'D:\desktop\starling-agents','D:\desktop\agbrio' -or (& git -C $repo branch --show-current).Trim() -cne 'dev'){throw 'SINGLE_REPOSITORY_DEV_REQUIRED'}
if(@(& git -C $repo status --porcelain).Count){throw 'COMMIT_AND_REVIEW_SOURCE_BEFORE_BUILD'}
$sourceHead=(& git -C $repo rev-parse HEAD).Trim()
if((Get-Volume -DriveLetter D).SizeRemaining -lt 20000000000){throw 'D_BELOW_20GB_STOP_BUILD'}
$target=Join-Path $repo 'target';$temporary=Join-Path $repo '.build-tmp'
New-Item -ItemType Directory -Path $target,$temporary,(Join-Path $temporary 'temp') -Force | Out-Null
$env:CARGO_TARGET_DIR=$target;$env:TEMP=Join-Path $temporary 'temp';$env:TMP=$env:TEMP
$env:CARGO_NET_OFFLINE='true';$env:VITE_AGBRIO_APP_VERSION=$Version
$env:AGBRIO_HOSTED_CONTROL_ORIGIN='https://starling-connect.geoffreygroup.cc'
$overlay=@{version=$Version;build=@{beforeBuildCommand='';frontendDist='../.build-tmp/frontend'};bundle=@{useLocalToolsDir=$true;resources=@{'../dist'=$null;'../.build-tmp/frontend'='dist';'../.build-tmp/agy-mcp-proxy.exe'='agy-mcp-proxy.exe'}}}
$env:TAURI_CONFIG=$overlay|ConvertTo-Json -Depth 8 -Compress
. (Join-Path $PSScriptRoot 'release-resources.ps1')
Push-Location $repo
try{
 Invoke-ReleaseProcess -FilePath node.exe -ProcessArguments @('scripts/build-release-frontend.mjs',$Version) -MemoryRestartSafe
 Invoke-ReleaseProcess -FilePath cargo.exe -MemoryRestartSafe -ProcessArguments @('build','--offline','--release','--manifest-path','tools/agy-mcp-proxy/Cargo.toml')
 Copy-Item -LiteralPath (Join-Path $target 'release/agy-mcp-proxy.exe') -Destination (Join-Path $temporary 'agy-mcp-proxy.exe')
 if((Get-Volume -DriveLetter D).SizeRemaining -lt 20000000000){throw 'D_BELOW_20GB_STOP_BUILD'}
 Invoke-ReleaseProcess -FilePath cargo.exe -MemoryRestartSafe -ProcessArguments @('build','--offline','--release','--manifest-path','src-tauri/Cargo.toml','--bin','ai-work-router','--features','tauri/custom-protocol')
 if((& git -C $repo rev-parse HEAD).Trim() -cne $sourceHead -or @(& git -C $repo status --porcelain).Count){throw 'SOURCE_CHANGED_DURING_BUILD_NO_SIGN'}
 $exe=Join-Path $target 'release/ai-work-router.exe'
 if((Get-Item -LiteralPath $exe).VersionInfo.ProductVersion -cne $Version){throw 'NATIVE_VERSION_MISMATCH'}
 & scripts/verify-embedded-frontend.ps1 -Executable $exe -FrontendSnapshotDirectory (Join-Path $temporary 'frontend') -ProofFile (Join-Path $temporary 'embedded-frontend.json') | Out-Null
 if(!$BuildOnly){
  & scripts/build-signed-update.ps1 -Version $Version -Compression zlib -HostedControlOrigin $env:AGBRIO_HOSTED_CONTROL_ORIGIN -SigningCredentialsDirectory $SigningCredentialsDirectory -BundleOnly -ExpectedExecutableSha256 ((Get-FileHash -LiteralPath $exe).Hash.ToLowerInvariant()) -FrontendSnapshotDirectory (Join-Path $temporary 'frontend') -AgyMcpProxyExecutable (Join-Path $temporary 'agy-mcp-proxy.exe') -ClaudeEngine $ClaudeEngine
 }
}finally{Pop-Location}
