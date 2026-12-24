[CmdletBinding()]
param(
 [Parameter(Mandatory)][string]$Executable,
 [Parameter(Mandatory)][string]$FrontendSnapshotDirectory,
 [string]$ProofFile=''
)
$ErrorActionPreference='Stop'
function Get-MissingEmbeddedJsNames([byte[]]$Bytes,[string[]]$Names) {
 $image=[Text.Encoding]::Latin1.GetString($Bytes)
 foreach($name in $Names){if($image.IndexOf($name,[StringComparison]::Ordinal) -lt 0){$name}}
}
$exe=(Resolve-Path -LiteralPath $Executable).Path
$snapshot=(Resolve-Path -LiteralPath $FrontendSnapshotDirectory).Path
$index=Join-Path $snapshot 'index.html'
if(!(Test-Path -LiteralPath $index -PathType Leaf)){throw 'EMBEDDED_FRONTEND_SNAPSHOT_INDEX_MISSING'}
$names=@(Get-ChildItem -LiteralPath (Join-Path $snapshot 'assets') -Filter '*.js' -Recurse -File | Select-Object -ExpandProperty Name | Sort-Object -Unique)
if(!$names.Count){throw 'EMBEDDED_FRONTEND_SNAPSHOT_JS_MISSING'}
$bytes=[IO.File]::ReadAllBytes($exe)
if($bytes.Length -lt 2 -or $bytes[0] -ne 77 -or $bytes[1] -ne 90){throw 'EMBEDDED_FRONTEND_EXECUTABLE_NOT_PE'}
$missing=@(Get-MissingEmbeddedJsNames $bytes $names)
if($missing.Count){throw ('EMBEDDED_FRONTEND_MISSING: '+($missing -join ', '))}
$proof=[ordered]@{kind='NATIVE_EMBEDDED_FRONTEND_FILENAME_GATE';passed=$true;executable=$exe;executableSha256=(Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToLowerInvariant();productVersion=(Get-Item -LiteralPath $exe).VersionInfo.ProductVersion;frontendSnapshot=$snapshot;frontendIndexSha256=(Get-FileHash -LiteralPath $index -Algorithm SHA256).Hash.ToLowerInvariant();javascriptFileNames=$names;missingFileNames=@();windowAcceptance=$false}
if($ProofFile){$proof | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath $ProofFile -Encoding utf8}
[pscustomobject]$proof
