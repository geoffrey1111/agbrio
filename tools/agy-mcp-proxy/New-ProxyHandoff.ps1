#Requires -Version 7.2
[CmdletBinding()]
param([Parameter(Mandatory)][string]$ReleaseDirectory,[Parameter(Mandatory)][string]$VerificationFile,[Parameter(Mandatory)][string]$DeliveryDirectory)
$ErrorActionPreference='Stop'
$v=Get-Content -LiteralPath $VerificationFile -Raw|ConvertFrom-Json
if(!$v.signatureAndTamperedNegativePassed -or !$v.nativeByteProofPassed -or !$v.proxyBundleProofPassed){throw 'Signed package/native/proxy evidence is required'}
& (Join-Path $PSScriptRoot '../agbrio-control/new-local-update.ps1') -Version $v.version -ReleaseDirectory $ReleaseDirectory -VerificationFile $VerificationFile -DeliveryDirectory $DeliveryDirectory
$short='rc'+$v.version.Split('-rc.')[1]
$proxy=Join-Path ([IO.Path]::GetFullPath($ReleaseDirectory)) 'proxy-proof/agy-mcp-proxy.exe'
if((Get-FileHash -LiteralPath $proxy).Hash -ine $v.proxySha256){throw 'Bundled proxy bytes changed'}
$setup=Join-Path $DeliveryDirectory "Setup-Agbrio-AgyProxy-$short.ps1"
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'Setup-Proxy.ps1') -Destination $setup -Force
$update=Join-Path $DeliveryDirectory "Update-Starling-$short.ps1"
$values=@{SHORT=$short;PROXY=$proxy;SETUP_HASH=(Get-FileHash -LiteralPath $setup).Hash.ToLowerInvariant();UPDATE_HASH=(Get-FileHash -LiteralPath $update).Hash.ToLowerInvariant();PROXY_HASH=$v.proxySha256}
$text=Get-Content -LiteralPath (Join-Path $PSScriptRoot 'Authorize-And-Update.ps1.template') -Raw
foreach($key in $values.Keys){$text=$text.Replace('@@'+$key+'@@',([string]$values[$key]).Replace("'","''"))}
if($text -match '@@[A-Z_]+@@'){throw 'Unresolved handoff placeholder'}
$tokens=$null;$errors=$null;[Management.Automation.Language.Parser]::ParseInput($text,[ref]$tokens,[ref]$errors)|Out-Null
if($errors.Count){throw 'Proxy handoff script parse failed'}
$output=Join-Path $DeliveryDirectory "Enable-Agbrio-AgyProxy-$short.ps1"
[IO.File]::WriteAllText($output,$text,[Text.UTF8Encoding]::new($false))
@{wrapper=$output;wrapperSha256=(Get-FileHash -LiteralPath $output).Hash.ToLowerInvariant();proxySha256=$v.proxySha256;installed=$false;ownerAuthorized=$false}|ConvertTo-Json
