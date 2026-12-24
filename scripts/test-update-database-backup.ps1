#Requires -Version 7.2
# Runs the updater's own backup function on made-up files; never touches the installed app.
$ErrorActionPreference='Stop'
$tokens=$null;$errors=$null
$tree=[Management.Automation.Language.Parser]::ParseFile((Join-Path $PSScriptRoot '../tools/agbrio-control/update-local.ps1'),[ref]$tokens,[ref]$errors)
if($errors.Count){throw $errors[0]}
$function=$tree.Find({param($n)$n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Backup-StoppedDatabase'},$true)
. ([scriptblock]::Create($function.Extent.Text))
$root=Join-Path $PSScriptRoot ('../.build-tmp/backup-check-'+[guid]::NewGuid().ToString('N'))
try{
 $data=Join-Path $root 'AIWorkRouter/data';$null=New-Item -ItemType Directory -Path $data -Force
 [IO.File]::WriteAllText((Join-Path $data 'router.db'),'made-up database bytes')
 $copy=Backup-StoppedDatabase $root '9.9.9-rc.1';$copy=Backup-StoppedDatabase $root '9.9.9-rc.1'
 if([IO.File]::ReadAllText($copy) -cne 'made-up database bytes'){throw 'Copy differs'}
 if(@(Get-ChildItem -LiteralPath (Split-Path $copy)).Count -ne 1){throw 'More than one copy'}
 [IO.File]::WriteAllText((Join-Path $data 'router.db-journal'),'x')
 $stopped=$false;try{$null=Backup-StoppedDatabase $root '9.9.9-rc.2'}catch{$stopped="$_" -eq 'DATABASE_BACKUP_UNFINISHED_WRITE'}
 if(!$stopped){throw 'Unfinished write was not refused'}
 Write-Output 'UPDATE_DATABASE_BACKUP_PASS'
}finally{if(Test-Path -LiteralPath $root){Remove-Item -LiteralPath $root -Recurse -Force}}
