#Requires -Version 7.2
[CmdletBinding()]
param(
 [Parameter(Mandatory)][string]$Engine,
 [string]$PluginDirectory=(Join-Path $PSScriptRoot '../tools/starling-plugin')
)
$ErrorActionPreference='Stop'
$executable=(Resolve-Path -LiteralPath $Engine).Path
if([IO.Path]::GetFileName($executable) -ine 'claude.exe'){throw 'Use the exact Desktop Claude Code engine executable'}
$plugin=(Resolve-Path -LiteralPath $PluginDirectory).Path
$manifest=Get-Content -LiteralPath "$plugin/.claude-plugin/plugin.json" -Raw | ConvertFrom-Json
if($manifest.name -cne 'starling-agents'){throw 'Unexpected plugin identity'}
. (Join-Path $PSScriptRoot 'release-resources.ps1')
$report=Invoke-ReleaseProcess -FilePath $executable -ProcessArguments @('plugin','validate',$plugin,'--strict','--json') -MemoryRestartSafe
$parsed=($report -join [Environment]::NewLine)|ConvertFrom-Json
$modules=@($parsed.contents | Where-Object type -eq 'hooks' | ForEach-Object {$_.modules} | Where-Object module -eq './register.mjs')
if(!$parsed.success -or !$parsed.strict -or $modules.Count -ne 1){throw 'CLAUDE_PLUGIN_MODULE_UNVERIFIED'}
$patterns=$modules[0].hooks.pattern
foreach($required in 'session.start','turn.start','turn.complete','session.end','command.run'){
 if(@($patterns|Where-Object {$_ -ceq $required}).Count -ne 1){throw "Missing or duplicate hook $required"}
}
[pscustomobject]@{state='VALIDATED';strict=$true;pluginVersion=$manifest.version;engineVersion=(Get-Item -LiteralPath $executable).VersionInfo.ProductVersion;engineSha256=(Get-FileHash -LiteralPath $executable).Hash;moduleSha256=(Get-FileHash -LiteralPath "$plugin/hooks/register.mjs").Hash;hooks=$patterns}
