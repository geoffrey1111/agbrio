#Requires -Version 7.2
[CmdletBinding()]
param([Parameter(Mandatory)][ValidatePattern('^[0-9]+\.[0-9]+\.[0-9]+-rc\.[0-9]+$')][string]$Version,
 [Parameter(Mandatory)][string]$ReleaseDirectory,[Parameter(Mandatory)][string]$VerificationFile,
 [Parameter(Mandatory)][string]$DeliveryDirectory,[string]$Executable='D:/apps/AI Work Router/ai-work-router.exe')
$ErrorActionPreference='Stop'
$destination=[IO.Path]::GetFullPath($DeliveryDirectory)
if([IO.Path]::GetPathRoot($destination) -ieq [IO.Path]::GetPathRoot($env:SystemRoot)){throw 'Delivery must be off the system drive'}
$v=Get-Content -LiteralPath $VerificationFile -Raw|ConvertFrom-Json
if($v.version -cne $Version -or !$v.signatureAndTamperedNegativePassed -or !$v.nativeByteProofPassed){throw 'Required package verification evidence is missing'}
$package=Join-Path ([IO.Path]::GetFullPath($ReleaseDirectory)) ("Starling_${Version}_x64-setup.exe")
$native=Join-Path $ReleaseDirectory 'native-proof/ai-work-router.exe'
if((Get-FileHash -LiteralPath $package).Hash -ine $v.installerSha256 -or (Get-FileHash -LiteralPath $native).Hash -ine $v.nativeSha256){throw 'Verified package bytes changed'}
New-Item -ItemType Directory -Path $destination -Force|Out-Null
$short='rc'+$Version.Split('-rc.')[1]
$helper=Join-Path $destination ("update-local-$short.ps1");$layout=Join-Path $destination ("storage-layout-$short.ps1")
$controlHelper=Join-Path $destination ("control-update-$short.ps1")
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'update-local.ps1') -Destination $helper -Force
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'storage-layout.ps1') -Destination $layout -Force
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'control.ps1') -Destination $controlHelper -Force
$activeReader=Join-Path $destination ("read-update-active-$short.mjs")
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'read-update-active.mjs') -Destination $activeReader -Force
$exportScript=Join-Path $destination ("Export-RunningConversations-$short.ps1")
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'export-running-conversations.ps1') -Destination $exportScript -Force
$exportText=[IO.File]::ReadAllText($exportScript)
$exportText=$exportText.Replace('[string]$Executable=(Join-Path $PSScriptRoot ''../ai-work-router.exe'')',('[string]$Executable='''+([IO.Path]::GetFullPath($Executable)).Replace("'","''")+''''))
$exportText=$exportText.Replace("'read-update-active.mjs'",("'read-update-active-"+$short+".mjs'"))
[IO.File]::WriteAllText($exportScript,$exportText,[Text.UTF8Encoding]::new($false))

$node=Join-Path (Split-Path -Parent ([IO.Path]::GetFullPath($Executable))) 'browser-executor-node.exe'
$values=@{VERSION=$Version;SHORT_VERSION=$short;INSTALLER=$package;INSTALLER_HASH=$v.installerSha256;NATIVE_HASH=$v.nativeSha256;HELPER_HASH=(Get-FileHash -LiteralPath $helper).Hash.ToLowerInvariant();LAYOUT_HASH=(Get-FileHash -LiteralPath $layout).Hash.ToLowerInvariant();EXECUTABLE=[IO.Path]::GetFullPath($Executable)}
$text=Get-Content -LiteralPath (Join-Path $PSScriptRoot 'local-update-wrapper.ps1.template') -Raw
$values.EXPORT_SCRIPT_HASH=(Get-FileHash -LiteralPath $exportScript).Hash.ToLowerInvariant()
$values.ACTIVE_READER_HASH=(Get-FileHash -LiteralPath $activeReader).Hash.ToLowerInvariant()
$values.NODE_PATH=$node
$values.NODE_HASH=(Get-FileHash -LiteralPath $node).Hash.ToLowerInvariant()
$values.CONTROL_HASH=(Get-FileHash -LiteralPath $controlHelper).Hash.ToLowerInvariant()
foreach($key in $values.Keys){$text=$text.Replace('@@'+$key+'@@',([string]$values[$key]).Replace("'","''"))}
if($text -match '@@[A-Z_]+@@'){throw 'Unresolved wrapper placeholder'}
$tokens=$null;$errors=$null;[Management.Automation.Language.Parser]::ParseInput($text,[ref]$tokens,[ref]$errors)|Out-Null
if($errors.Count){throw 'Generated wrapper parse failed'}
$output=Join-Path $destination ("Update-Starling-$short.ps1")
[IO.File]::WriteAllText($output,$text,[Text.UTF8Encoding]::new($false))
[pscustomobject]@{wrapper=$output;wrapperSha256=(Get-FileHash -LiteralPath $output).Hash;helperSha256=$values.HELPER_HASH;layoutSha256=$values.LAYOUT_HASH;installed=$false}|ConvertTo-Json
