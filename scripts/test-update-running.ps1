#Requires -Version 7.2
$ErrorActionPreference='Stop'
$tree=[Management.Automation.Language.Parser]::ParseFile((Join-Path $PSScriptRoot '../tools/agbrio-control/update-local.ps1'),[ref]$null,[ref]$null)
$fn=$tree.Find({param($n)$n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Read-PostInstallRunning'},$true)
. ([scriptblock]::Create($fn.Extent.Text))
$script:calls=0
$r=Read-PostInstallRunning -PollMilliseconds 0 -Observe { $script:calls++;if($script:calls -lt 3){$global:LASTEXITCODE=1;throw 'WATCH_STATUS_BUSY_RETRY_READ'};@{runningConversations=@(@{threadId='exact';turnId='new'});checkedAt=12;turnOutcomes=@(@{threadId='exact';turnId='old';outcome='INTERRUPTED';alreadyRunning=$true});interruptedConversations=@(@{threadId='exact';turnId='old';outcome='INTERRUPTED';alreadyRunning=$true})}} -PreviousTurns @(@{threadId='exact';turnId='old'})
if($script:calls -ne 3 -or !$r.runningObservationAvailable -or $LASTEXITCODE -ne 0 -or $r.interruptedConversations[0].turnId -ne 'old' -or !$r.interruptedConversations[0].alreadyRunning){throw 'BUSY retry lost interruption or leaked exit 1'}
$script:calls=0
$r=Read-PostInstallRunning -PollMilliseconds 0 -Observe {$script:calls++;$global:LASTEXITCODE=1;throw 'WATCH_STATUS_BUSY_RETRY_READ'}
if($script:calls -ne 3 -or $r.runningObservationAvailable -or $null -ne $r.runningConversations -or $LASTEXITCODE -ne 0){throw 'Permanent BUSY changed successful install exit or claimed idle'}
$script:calls=0
$r=Read-PostInstallRunning -PollMilliseconds 0 -Observe {$script:calls++;$global:LASTEXITCODE=1;throw 'different failure'}
if($script:calls -ne 1 -or $r.runningObservationAvailable -or $LASTEXITCODE -ne 0){throw 'Non-BUSY observation retried or exit leaked'}
'POSTINSTALL_BOUNDED_BUSY_RETRY_NO_EXIT_LEAK_NO_REPLAY_PASS'
