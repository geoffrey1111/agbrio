#Requires -Version 7.2
$ErrorActionPreference='Stop'
$tree=[Management.Automation.Language.Parser]::ParseFile((Join-Path $PSScriptRoot '../tools/agbrio-control/update-local.ps1'),[ref]$null,[ref]$null)
$fn=$tree.Find({param($n)$n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Read-ActiveForUpdate'},$true)
. ([scriptblock]::Create($fn.Extent.Text))
$script:calls=0
$r=Read-ActiveForUpdate -PollMilliseconds 0 -Observe { $script:calls++;if($script:calls -lt 3){$global:LASTEXITCODE=1;throw 'WATCH_STATUS_BUSY_RETRY_READ'};@{runningConversations=@(@{threadId='exact';turnId='new'});checkedAt=12;turnOutcomes=@(@{threadId='exact';turnId='old';outcome='INTERRUPTED';alreadyRunning=$true});interruptedConversations=@(@{threadId='exact';turnId='old';outcome='INTERRUPTED';alreadyRunning=$true})}}
if($script:calls -ne 3 -or !$r.runningObservationAvailable -or $LASTEXITCODE -ne 0){throw 'BUSY retry lost interruption or leaked exit 1'}
$script:calls=0
$r=Read-ActiveForUpdate -PollMilliseconds 0 -Observe {$script:calls++;$global:LASTEXITCODE=1;throw 'WATCH_STATUS_BUSY_RETRY_READ'}
if($script:calls -ne 3 -or $r.runningObservationAvailable -or $null -ne $r.runningConversations -or $LASTEXITCODE -ne 0){throw 'Permanent BUSY changed successful install exit or claimed idle'}
$script:calls=0
$r=Read-ActiveForUpdate -PollMilliseconds 0 -Observe {$script:calls++;$global:LASTEXITCODE=1;throw 'different failure'}
if($script:calls -ne 1 -or $r.runningObservationAvailable -or $LASTEXITCODE -ne 0){throw 'Non-BUSY observation retried or exit leaked'}
$fn=$tree.Find({param($n)$n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Read-CapturedTurnOutcomes'},$true)
. ([scriptblock]::Create($fn.Extent.Text))
# Reproduce permanent provider-session BUSY, then still report exact captured turns.
$script:comparisons=0
$r=Read-CapturedTurnOutcomes -PreviousTurns @(@{threadId='exact';turnId='old'}) -Compare {param($captured)$script:comparisons++;if($captured.Count -ne 1 -or $captured[0].turnId -ne 'old'){throw 'Capture changed'};@{turnOutcomes=@(@{threadId='exact';turnId='old';outcome='INTERRUPTED'});interruptedConversations=@(@{threadId='exact';turnId='old'})}}
if($script:comparisons -ne 1 -or !$r.interruptionObservationAvailable -or $r.interruptedConversations[0].threadId -ne 'exact' -or $r.interruptedConversations[0].turnId -ne 'old' -or $LASTEXITCODE -ne 0){throw 'Permanent WatchStatus BUSY hid exact interruption'}
$script:comparisons=0
$r=Read-CapturedTurnOutcomes -PreviousTurns @(@{threadId='exact';turnId='old'}) -Compare {$script:comparisons++;$global:LASTEXITCODE=1;throw 'metadata unavailable'}
if($script:comparisons -ne 1 -or $r.interruptionObservationAvailable -or $null -ne $r.interruptedConversations -or $LASTEXITCODE -ne 0){throw 'Added comparison retry, leaked failure or invented empty result'}
$body=($tree.EndBlock.Extent.Text)
if($body -match 'Read-ActiveForUpdate -PreviousTurns' -or $body -match 'Select-Object -First 32'){throw 'Post-update running observation or capture truncation returned'}
'CAPTURE_ONCE_COMPARE_ONCE_NO_POST_WATCHSTATUS_NO_EXIT_LEAK_PASS'

$control=[Management.Automation.Language.Parser]::ParseFile((Join-Path $PSScriptRoot '../tools/agbrio-control/control.ps1'),[ref]$null,[ref]$null)
$switch=$control.Find({param($n)$n -is [Management.Automation.Language.SwitchStatementAst] -and $n.Condition.Extent.Text -eq '$Command'},$true)
$body=($switch.Clauses|Where-Object {$_.Item1.Value -eq 'ReadTurnOutcomes'}).Item2.Extent.Text
function Invoke-Control($operation,$expected,$id){if($operation -eq 'STATUS'){return @{instanceId='fixture'}};$script:lastOperation=$operation;$script:lastPayload=$ChangeJson|ConvertFrom-Json;return @{turnOutcomes=@()}}
$block=[scriptblock]::Create('param([guid]$RequestId,[string]$ChangeJson,[string]$ExpectedInstance)'+$body.Substring(1,$body.Length-2))
$null=& $block -RequestId ([guid]::NewGuid()) -ChangeJson '{"previousTurns":[{"threadId":"exact","turnId":"old"},{"threadId":"other","turnId":"second"}]}'
if($script:lastOperation -ne 'CONVERSATION_COMMAND' -or $script:lastPayload.action -ne 'TURN_OUTCOMES' -or $script:lastPayload.previousTurns.Count -ne 2 -or $script:lastPayload.previousTurns[0].turnId -ne 'old'){throw 'CLI changed captured identities or used WatchStatus'}
'CAPTURED_TURN_CLI_EXACT_PAIRS_PASS'
