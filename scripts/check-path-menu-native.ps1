#Requires -Version 7.2
[CmdletBinding()]
param(
 [Parameter(Mandatory)][string]$Binary,
 [Parameter(Mandatory)][string]$FrontendDirectory,
 [Parameter(Mandatory)][string]$EvidenceDirectory
)
$ErrorActionPreference='Stop'
# This opens only the disposable WebView2 fixture; no Host or provider starts.
$oldEvidence=$env:AGBRIO_PATH_EVIDENCE;$oldFrontend=$env:AGBRIO_PATH_FRONTEND
try{
 $env:AGBRIO_PATH_EVIDENCE=[IO.Path]::GetFullPath($EvidenceDirectory)
 $env:AGBRIO_PATH_FRONTEND=(Resolve-Path -LiteralPath $FrontendDirectory).Path
 & (Join-Path $PSScriptRoot 'invoke-native-lib-test.ps1') -Binary $Binary -EvidenceDirectory $EvidenceDirectory -TestArguments @('--exact','message_media::path_menu_acceptance::native_path_menu_window','--ignored','--nocapture','--test-threads','1')
}finally{$env:AGBRIO_PATH_EVIDENCE=$oldEvidence;$env:AGBRIO_PATH_FRONTEND=$oldFrontend}
