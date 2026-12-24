#Requires -Version 7.2
[CmdletBinding()]
param(
 [Parameter(Mandatory)][string]$Binary,
 [Parameter(Mandatory)][string]$EvidenceDirectory,
 [string[]]$TestArguments=@('--list')
)
$ErrorActionPreference='Stop'
$binaryPath=(Resolve-Path -LiteralPath $Binary).Path
if([IO.Path]::GetFileName($binaryPath) -notmatch '^(ai_work_router_lib|router_core)-[a-f0-9]+\.exe$'){throw 'NATIVE_TEST_BINARY_IDENTITY_REQUIRED'}
$evidence=[IO.Path]::GetFullPath($EvidenceDirectory)
New-Item -ItemType Directory -Path $evidence -Force | Out-Null
if(-not ('AgbrioNativeTestErrorMode' -as [type])){
 Add-Type -TypeDefinition 'using System.Runtime.InteropServices; public static class AgbrioNativeTestErrorMode { [DllImport("kernel32.dll")] public static extern uint SetErrorMode(uint mode); [DllImport("kernel32.dll")] public static extern uint GetErrorMode(); }'
}
# Inherited by the child. A loader failure must be an exit code, never a dialog
# on the owner's desktop. Restore only this disposable outer process afterward.
$oldMode=[AgbrioNativeTestErrorMode]::SetErrorMode(0x0001 -bor 0x0002 -bor 0x8000)
try{
 $configuredMode=[AgbrioNativeTestErrorMode]::GetErrorMode()
 if($configuredMode -ne 32771){throw 'NATIVE_TEST_ERROR_MODE_NOT_SET'}
 $kits=(Get-ItemProperty 'HKLM:/SOFTWARE/Microsoft/Windows Kits/Installed Roots').KitsRoot10
 $mt=Get-ChildItem -Path (Join-Path $kits 'bin/*/x64/mt.exe') | Sort-Object FullName -Descending | Select-Object -First 1
 if(!$mt){throw 'WINDOWS_SDK_MANIFEST_TOOL_REQUIRED'}
 $manifest=Join-Path $evidence 'test.manifest'
 '<?xml version="1.0" encoding="UTF-8" standalone="yes"?><assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0"><assemblyIdentity type="win32" name="Agbrio.Native.Test" version="1.0.0.0"/><dependency><dependentAssembly><assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/></dependentAssembly></dependency></assembly>' | Set-Content -LiteralPath $manifest -Encoding utf8
 $before=(Get-FileHash -LiteralPath $binaryPath -Algorithm SHA256).Hash
 & $mt.FullName -nologo -manifest $manifest ('-outputresource:'+$binaryPath+';#1')
 if($LASTEXITCODE -ne 0){throw 'NATIVE_TEST_MANIFEST_FAILED'}
 & $binaryPath @TestArguments 2>&1 | Tee-Object -FilePath (Join-Path $evidence 'test.log')
 $exitCode=$LASTEXITCODE
 [ordered]@{binary=$binaryPath;beforeManifestSha256=$before;sha256=(Get-FileHash -LiteralPath $binaryPath -Algorithm SHA256).Hash;commonControls='6.0.0.0';errorMode=$configuredMode;arguments=$TestArguments;exitCode=$exitCode;exitHex=('0x{0:X8}' -f ($exitCode -band 0xffffffffL))} | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $evidence 'result.json') -Encoding utf8
 if($exitCode -ne 0){throw ('NATIVE_TEST_FAILED_EXIT_'+$exitCode)}
}finally{[void][AgbrioNativeTestErrorMode]::SetErrorMode($oldMode)}
