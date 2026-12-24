[CmdletBinding()]
param(
 [Parameter(Mandatory)][string]$Installer,
 [Parameter(Mandatory)][ValidatePattern('^[a-fA-F0-9]{64}$')][string]$ExpectedSha256,
 [Parameter(Mandatory)][string]$ProofDirectory
)
$ErrorActionPreference='Stop'
$package=(Resolve-Path -LiteralPath $Installer).Path
if(Test-Path -LiteralPath $ProofDirectory){throw 'Preserve existing native proof directory'}
$command=Get-Command 7z.exe -ErrorAction SilentlyContinue
$archiver=if($command){$command.Source}else{Join-Path $env:ProgramFiles '7-Zip/7z.exe'}
if(!(Test-Path -LiteralPath $archiver -PathType Leaf)){throw '7-Zip required to verify the actual NSIS native payload'}
$directory=(New-Item -ItemType Directory -Path $ProofDirectory).FullName
& $archiver x $package 'ai-work-router.exe' ('-o'+$directory) -y -bd -bso0
if($LASTEXITCODE -ne 0){throw 'NSIS native extraction failed'}
$native=Join-Path $directory 'ai-work-router.exe'
& (Join-Path $PSScriptRoot 'verify-bundle-native.ps1') -Executable $native -ExpectedSha256 $ExpectedSha256
