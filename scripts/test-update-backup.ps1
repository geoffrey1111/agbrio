#Requires -Version 7.2
$ErrorActionPreference='Stop'
$source=Join-Path $PSScriptRoot '../tools/agbrio-control/update-local.ps1'
$tokens=$null;$errors=$null;$tree=[Management.Automation.Language.Parser]::ParseFile((Resolve-Path $source),[ref]$tokens,[ref]$errors)
if($errors.Count){throw 'Updater parse failed'}
foreach($name in 'Get-AgbrioBackupPlan','Copy-AgbrioBackupTree'){
 $fn=$tree.Find({param($n)$n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq $name},$true)
 Invoke-Expression $fn.Extent.Text
}
$root=Join-Path 'D:/desktop/临时处理' ('agbrio-backup-fixture-'+[guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path (Join-Path $root 'source/real'),(Join-Path $root 'external') -Force|Out-Null
[IO.File]::WriteAllText((Join-Path $root 'source/router.db'),'fictional critical database bytes')
[IO.File]::WriteAllText((Join-Path $root 'source/real/file.txt'),'ordinary data')
[IO.File]::WriteAllText((Join-Path $root 'external/outside.txt'),'must not follow this alias')
New-Item -ItemType Junction -Path (Join-Path $root 'source/internal-alias') -Target (Join-Path $root 'source/real')|Out-Null
New-Item -ItemType Junction -Path (Join-Path $root 'source/external-alias') -Target (Join-Path $root 'external')|Out-Null
$plan=Get-AgbrioBackupPlan (Join-Path $root 'source')
if($plan.files.Count -ne 2 -or $plan.links.Count -ne 2){throw 'Links were traversed or ordinary bytes lost'}
Copy-AgbrioBackupTree (Join-Path $root 'source') (Join-Path $root 'backup') (Join-Path $root 'manifest.json')
if((Get-FileHash -LiteralPath (Join-Path $root 'source/router.db')).Hash -cne (Get-FileHash -LiteralPath (Join-Path $root 'backup/router.db')).Hash){throw 'Critical copy bytes mismatch'}
if(Test-Path -LiteralPath (Join-Path $root 'backup/external-alias')){throw 'External link was materialized'}
$manifest=Get-Content -LiteralPath (Join-Path $root 'manifest.json') -Raw|ConvertFrom-Json
if($manifest.filesCopied -ne 2 -or $manifest.links.Count -ne 2){throw 'Backup manifest did not retain link metadata'}
$trash='D:/desktop/临时处理/_trash/20261203/01a22f5c'
New-Item -ItemType Directory -Path $trash -Force|Out-Null
$resolved=[IO.Path]::GetFullPath($root)
if(!$resolved.StartsWith([IO.Path]::GetFullPath('D:/desktop/临时处理/') ,[StringComparison]::OrdinalIgnoreCase)){throw 'Fixture cleanup path escaped'}
Move-Item -LiteralPath $resolved -Destination (Join-Path $trash (Split-Path $resolved -Leaf))
Write-Output 'BACKUP_ORDINARY_BYTES_INTERNAL_AND_EXTERNAL_JUNCTIONS_NO_FOLLOW_PASS'
