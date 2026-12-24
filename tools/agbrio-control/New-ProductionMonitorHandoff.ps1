#Requires -Version 7.2
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Version,[Parameter(Mandatory)][string]$ReleaseDirectory,
 [Parameter(Mandatory)][string]$VerificationFile,[Parameter(Mandatory)][string]$ConfigurationFile,
 [Parameter(Mandatory)][string]$DeliveryDirectory)
$ErrorActionPreference='Stop'
$null=& (Join-Path $PSScriptRoot 'new-local-update.ps1') -Version $Version -ReleaseDirectory $ReleaseDirectory -VerificationFile $VerificationFile -DeliveryDirectory $DeliveryDirectory
$short='rc'+$Version.Split('-rc.')[1]
$update=Join-Path $DeliveryDirectory "Update-Starling-$short.ps1"
$helper=Join-Path $DeliveryDirectory 'configure-production-monitor.ps1'
$config=Join-Path $DeliveryDirectory 'production-monitor.json'
if((Test-Path -LiteralPath $helper) -or (Test-Path -LiteralPath $config)){throw 'Preserve the existing configuration handoff'}
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'configure-production-monitor.ps1') -Destination $helper
Copy-Item -LiteralPath $ConfigurationFile -Destination $config
$verification=Get-Content -LiteralPath $VerificationFile -Raw|ConvertFrom-Json
$values=@{VERSION=$Version;SHORT=$short;UPDATE_HASH=(Get-FileHash $update).Hash;CONFIGURE_HASH=(Get-FileHash $helper).Hash;CONFIG_HASH=(Get-FileHash $config).Hash;NATIVE_HASH=$verification.nativeSha256;EXECUTABLE='D:/apps/AI Work Router/ai-work-router.exe'}
$text=Get-Content -LiteralPath (Join-Path $PSScriptRoot 'production-monitor-handoff.ps1.template') -Raw
foreach($key in $values.Keys){$text=$text.Replace('@@'+$key+'@@',([string]$values[$key]).Replace("'","''"))}
if($text -match '@@[A-Z_]+@@'){throw 'Unresolved handoff placeholder'}
$tokens=$null;$errors=$null;[Management.Automation.Language.Parser]::ParseInput($text,[ref]$tokens,[ref]$errors)|Out-Null
if($errors.Count){throw 'Generated handoff parse failed'}
$target=Join-Path $DeliveryDirectory "Install-ProductionMonitor-$short.ps1"
if(Test-Path -LiteralPath $target){throw 'Preserve existing handoff'}
[IO.File]::WriteAllText([IO.Path]::GetFullPath($target),$text,[Text.UTF8Encoding]::new($false))
[pscustomobject]@{wrapper=$target;sha256=(Get-FileHash $target).Hash;installed=$false;configured=$false}|ConvertTo-Json
