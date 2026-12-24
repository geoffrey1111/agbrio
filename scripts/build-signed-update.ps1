[CmdletBinding()]
param([Parameter(Mandatory=$true)][ValidatePattern('^[0-9]+\.[0-9]+\.[0-9]+(?:-[0-9A-Za-z.-]+)?$')][string]$Version,[string]$NotesFile='',[ValidateSet('lzma','zlib')][string]$Compression='lzma',[string]$HostedControlOrigin=$env:AGBRIO_HOSTED_CONTROL_ORIGIN,[switch]$SelfHostedOnly,[string]$SigningCredentialsDirectory='',[switch]$BundleOnly,[ValidatePattern('^[a-fA-F0-9]{64}$')][string]$ExpectedExecutableSha256,[string]$FrontendSnapshotDirectory='',[string]$AgyMcpProxyExecutable='',[string]$ClaudeEngine=$env:AGBRIO_CLAUDE_ENGINE)
$ErrorActionPreference='Stop'
function Get-SnapshotFrontendDirectory([string]$RepoRoot,[string]$Snapshot) {
 $relative=[IO.Path]::GetRelativePath((Join-Path $RepoRoot 'src-tauri'),$Snapshot).Replace('\','/')
 if([IO.Path]::IsPathRooted($relative) -or $relative.Contains(':')){
  # Extended Windows filesystem syntax cannot be mistaken for a URL by Tauri.
  if(!$IsWindows -or $Snapshot -notmatch '^[A-Za-z]:\\'){throw 'Cross-volume snapshot requires a Windows filesystem path'}
  return '\\?\'+[IO.Path]::GetFullPath($Snapshot)
 }
 return $relative
}
$baseVersion=[version]($Version.Split('-')[0])
if($baseVersion -lt [version]'0.1.1'){throw 'The first signed update must use version 0.1.1 or higher; installed 0.1.0 clients cannot update to a 0.1.0 prerelease'}
if($SelfHostedOnly -and $HostedControlOrigin){throw 'Choose a hosted origin or explicit SelfHostedOnly, not both'}
if(!$SelfHostedOnly){
 if(!$HostedControlOrigin){throw 'Set HostedControlOrigin for a free-hosted publisher build, or explicitly choose SelfHostedOnly; never silently remove hosted connectivity'}
 $publisherOrigin=$null
 if(![Uri]::TryCreate($HostedControlOrigin,[UriKind]::Absolute,[ref]$publisherOrigin) -or $publisherOrigin.Scheme -ne 'https' -or !$publisherOrigin.IsDefaultPort -or $publisherOrigin.UserInfo -or $publisherOrigin.AbsolutePath -ne '/' -or $publisherOrigin.Query -or $publisherOrigin.Fragment){throw 'HostedControlOrigin must be an HTTPS origin without credentials, path or query'}
 $HostedControlOrigin=$publisherOrigin.GetLeftPart([UriPartial]::Authority)
}
$repoRoot=(Resolve-Path (Join-Path $PSScriptRoot '..')).Path
# An absolute existing Cargo target permits reuse without creating another huge
# target tree. Relative Cargo paths depend on its child cwd, so reject ambiguity.
if($env:CARGO_TARGET_DIR -and ![IO.Path]::IsPathRooted($env:CARGO_TARGET_DIR)){throw 'CARGO_TARGET_DIR must be absolute for signed artifact readback'}
if($repoRoot -notin 'D:\desktop\starling-agents','D:\desktop\agbrio'){throw 'SINGLE_REPOSITORY_REQUIRED'}
$buildTarget=[IO.Path]::GetFullPath((Join-Path $repoRoot 'target'))
if($env:CARGO_TARGET_DIR -and [IO.Path]::GetFullPath($env:CARGO_TARGET_DIR) -ine $buildTarget){throw 'SINGLE_TARGET_DIRECTORY_REQUIRED'}
$env:CARGO_TARGET_DIR=$buildTarget
if((Get-Volume -DriveLetter D).SizeRemaining -lt 20000000000){throw 'D_BELOW_20GB_STOP_SIGNING'}
if($BundleOnly){
 $dependencyStamp=Join-Path $buildTarget 'release/deps/ai_work_router_lib.d'
 if(!(Test-Path -LiteralPath $dependencyStamp) -or !(Get-Content -LiteralPath $dependencyStamp -Raw).Contains('# env-dep:VITE_AGBRIO_APP_VERSION='+$Version)){throw 'Native build version stamp missing: build with VITE_AGBRIO_APP_VERSION matching Version before bundling'}
 if(!$ExpectedExecutableSha256){throw 'BundleOnly requires the independently verified existing executable SHA256'}
 $existingExecutable=Join-Path $buildTarget 'release/ai-work-router.exe'
 if(!(Test-Path -LiteralPath $existingExecutable) -or (Get-FileHash -LiteralPath $existingExecutable).Hash.ToLowerInvariant() -cne $ExpectedExecutableSha256.ToLowerInvariant()){throw 'Existing executable identity mismatch; no bundling permitted'}
 if((Get-Item -LiteralPath $existingExecutable).VersionInfo.ProductVersion -cne $Version){throw 'Existing executable version differs; build the new native version first'}
 $gateSnapshot=if($FrontendSnapshotDirectory){$FrontendSnapshotDirectory}else{Join-Path $repoRoot 'dist'}
 & (Join-Path $PSScriptRoot 'verify-embedded-frontend.ps1') -Executable $existingExecutable -FrontendSnapshotDirectory $gateSnapshot -ProofFile (Join-Path $repoRoot '.build-tmp/embedded-frontend-build.json') | Out-Null
}
$buildWorkspace=Join-Path $repoRoot '.build-tmp'
New-Item -ItemType Directory -Path $buildWorkspace -Force | Out-Null
$releaseRoot=Join-Path $buildWorkspace 'signing'
if(Test-Path -LiteralPath $releaseRoot){throw 'SIGNING_TEMP_ALREADY_EXISTS'}
if(!$ClaudeEngine){throw 'Specify -ClaudeEngine with the exact Desktop claude.exe for native hook validation'}
$pluginValidation=& (Join-Path $PSScriptRoot 'test-claude-plugin.ps1') -Engine $ClaudeEngine
New-Item -ItemType Directory -Path $releaseRoot | Out-Null
$pluginValidation | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $releaseRoot 'claude-plugin-validation.json') -Encoding utf8
if(!$SigningCredentialsDirectory){$SigningCredentialsDirectory='D:/apps/agbrio-signing'}
$public=(Get-Content -LiteralPath (Join-Path $SigningCredentialsDirectory 'agbrio-updater.key.pub') -Raw).Trim()
$configPublic=(Get-Content -LiteralPath (Join-Path $repoRoot 'src-tauri/tauri.conf.json') -Raw|ConvertFrom-Json).plugins.updater.pubkey.Trim()
if($public -cne $configPublic){throw 'PUBLIC_KEY_MISMATCH_NO_SIGN'}
if($env:TAURI_SIGNING_PRIVATE_KEY -or $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD){throw 'UNEXPECTED_SIGNING_ENV_NO_SIGN'}
$savedPrivate=$env:TAURI_SIGNING_PRIVATE_KEY;$savedPassword=$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD;$savedVersion=$env:VITE_AGBRIO_APP_VERSION;$savedHostedOrigin=$env:AGBRIO_HOSTED_CONTROL_ORIGIN
try{
 $env:AGBRIO_HOSTED_CONTROL_ORIGIN=if($SelfHostedOnly){$null}else{$HostedControlOrigin}
 if(!$env:TAURI_SIGNING_PRIVATE_KEY){
  $privateRoot=(Resolve-Path -LiteralPath $SigningCredentialsDirectory).Path
  $keyPath=Join-Path $privateRoot 'agbrio-updater.key';$passwordPath=Join-Path $privateRoot 'signing-password.dpapi'
  if(!(Test-Path -LiteralPath $keyPath) -or !(Test-Path -LiteralPath $passwordPath)){throw 'Set TAURI_SIGNING_PRIVATE_KEY and TAURI_SIGNING_PRIVATE_KEY_PASSWORD securely before a publisher build'}
  $env:TAURI_SIGNING_PRIVATE_KEY=$keyPath
  $securePassword=(Get-Content -LiteralPath $passwordPath -Raw).Trim() | ConvertTo-SecureString
  $secretPointer=[Runtime.InteropServices.Marshal]::SecureStringToBSTR($securePassword)
  try{$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD=[Runtime.InteropServices.Marshal]::PtrToStringBSTR($secretPointer)}finally{[Runtime.InteropServices.Marshal]::ZeroFreeBSTR($secretPointer)}
 }
 $env:VITE_AGBRIO_APP_VERSION=$Version
 $overlay=Join-Path $releaseRoot 'signed-build.json'
 # Keep publisher-owned bundler tools with the selected project target. The
 # shared platform cache can contain unrelated/locked tools and lives on C:.
 $configuration=@{version=$Version;bundle=@{createUpdaterArtifacts=$true;useLocalToolsDir=$true;windows=@{nsis=@{compression=$Compression}}}}
 if($FrontendSnapshotDirectory){
  $snapshot=(Resolve-Path -LiteralPath $FrontendSnapshotDirectory).Path
  $runtimeRoot=(Join-Path $repoRoot 'runtime')+[IO.Path]::DirectorySeparatorChar
  $inBuildWorkspace=$buildWorkspace -and $snapshot.StartsWith($buildWorkspace+[IO.Path]::DirectorySeparatorChar,[StringComparison]::OrdinalIgnoreCase)
  if((!$snapshot.StartsWith($runtimeRoot,[StringComparison]::OrdinalIgnoreCase) -and !$inBuildWorkspace) -or !(Test-Path -LiteralPath (Join-Path $snapshot 'index.html'))){throw 'Frontend snapshot must be a verified task-owned runtime or explicit build workspace directory'}
  $resources=@{'../dist'=$null};$resources[$snapshot.Replace('\','/')]='dist'
  if($AgyMcpProxyExecutable){
   $proxy=(Resolve-Path -LiteralPath $AgyMcpProxyExecutable).Path
   if(!(Test-Path -LiteralPath $proxy -PathType Leaf) -or [IO.Path]::GetFileName($proxy) -cne 'agy-mcp-proxy.exe'){throw 'Expected the verified independent AGY proxy executable'}
   $resources[(Get-SnapshotFrontendDirectory $repoRoot $proxy)]='agy-mcp-proxy.exe'
  }
  $configuration.bundle.resources=$resources
  # A drive-absolute Windows path can deserialize as FrontendDist::Url and
  # launch file:///D:/... instead of embedding portable application assets.
  $frontendRelative=Get-SnapshotFrontendDirectory $repoRoot $snapshot
  $configuration.build=@{frontendDist=$frontendRelative;beforeBuildCommand=''}
 }
 $configuration | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $overlay -Encoding utf8
 Push-Location $repoRoot
 try{
  . (Join-Path $PSScriptRoot 'release-resources.ps1')
  $tauri=Join-Path $repoRoot 'node_modules/@tauri-apps/cli/tauri.js'
  $bundleArguments=if($BundleOnly){@($tauri,'bundle','--bundles','nsis','--config',$overlay)}else{@($tauri,'build','--bundles','nsis','--config',$overlay)}
  Invoke-ReleaseProcess -FilePath node.exe -ProcessArguments $bundleArguments
  $gateSnapshot=if($FrontendSnapshotDirectory){$FrontendSnapshotDirectory}else{Join-Path $repoRoot 'dist'}
  & (Join-Path $PSScriptRoot 'verify-embedded-frontend.ps1') -Executable (Join-Path $buildTarget 'release/ai-work-router.exe') -FrontendSnapshotDirectory $gateSnapshot -ProofFile (Join-Path $releaseRoot 'embedded-frontend-build.json') | Out-Null
  $installer=Join-Path $buildTarget ('release/bundle/nsis/Starling_'+$Version+'_x64-setup.exe')
  if(!(Test-Path -LiteralPath ($installer+'.sig'))){throw 'No updater signature was generated; do not publish as an in-app update'}
  if($BundleOnly){
   # Tauri can patch only its temporary NSIS payload, leaving the build EXE UNK.
   # Hash the actual installer payload rather than assuming the build EXE changed.
   & (Join-Path $PSScriptRoot 'verify-nsis-native.ps1') -Installer $installer -ExpectedSha256 $ExpectedExecutableSha256 -ProofDirectory (Join-Path $releaseRoot 'native-proof') |
    ConvertTo-Json | Set-Content -LiteralPath (Join-Path $releaseRoot 'native-bundle-proof.json') -Encoding utf8
   & (Join-Path $PSScriptRoot 'verify-embedded-frontend.ps1') -Executable (Join-Path $releaseRoot 'native-proof/ai-work-router.exe') -FrontendSnapshotDirectory $gateSnapshot -ProofFile (Join-Path $releaseRoot 'embedded-frontend-payload.json') | Out-Null
  }
  Copy-Item -LiteralPath $installer,($installer+'.sig') -Destination $releaseRoot
  $arguments=@('scripts/create-update-manifest.mjs','--version',$Version,'--installer',(Join-Path $releaseRoot (Split-Path $installer -Leaf)),'--output',(Join-Path $releaseRoot 'latest.json'))
  if($NotesFile){$arguments+=@('--notes',$NotesFile)}
  & node @arguments
  if($LASTEXITCODE -ne 0){throw 'Manifest generation failed; nothing was published'}
 }finally{Pop-Location}
 & (Join-Path $PSScriptRoot 'publish-local-release.ps1') -Version $Version -StagingDirectory $releaseRoot
 Write-Output ('Signed artifacts prepared locally: '+(Join-Path $repoRoot 'release'))
 Write-Output 'Not published. Upload the exact installer, its signature and latest.json only after reviewing the release.'
}finally{$env:TAURI_SIGNING_PRIVATE_KEY=$savedPrivate;$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD=$savedPassword;$env:VITE_AGBRIO_APP_VERSION=$savedVersion;$env:AGBRIO_HOSTED_CONTROL_ORIGIN=$savedHostedOrigin}
