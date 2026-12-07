#Requires -Version 7.2
$ErrorActionPreference='Stop'
$tree=[Management.Automation.Language.Parser]::ParseFile((Join-Path $PSScriptRoot '../tools/agbrio-control/update-local.ps1'),[ref]$null,[ref]$null)
$fn=$tree.Find({param($n)$n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Read-PostInstallRunning'},$true)
. ([scriptblock]::Create($fn.Extent.Text))
$script:calls=0
$r=Read-PostInstallRunning { $script:calls++;@{runningConversations=@(@{threadId='exact';turnId='native'});checkedAt=12}}
if($script:calls -ne 1 -or !$r.runningObservationAvailable -or $r.runningConversations[0].threadId -ne 'exact'){throw 'Running observation lost or repeated'}
$r=Read-PostInstallRunning {$script:calls++;throw 'fixture busy'}
if($script:calls -ne 2 -or $r.runningObservationAvailable -or $null -ne $r.runningConversations){throw 'Optional observation became a gate or empty-success claim'}
'ONE_POST_INSTALL_READ_NO_GATE_RETRY_OR_RESUME_PASS'
