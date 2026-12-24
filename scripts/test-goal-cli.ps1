#Requires -Version 7.2
# Executes the real CLI branches with a fictional owner. No Host/provider calls.
$ErrorActionPreference='Stop'
$errors=$null
$tree=[Management.Automation.Language.Parser]::ParseFile((Join-Path $PSScriptRoot '../tools/agbrio-control/control.ps1'),[ref]$null,[ref]$errors)
if($errors.Count){throw 'CLI parse failed'}
$switch=$tree.Find({param($n)$n -is [Management.Automation.Language.SwitchStatementAst] -and $n.Condition.Extent.Text -eq '$Command'},$true)
$SessionId='00000000-0000-4000-8000-000000000001';$RequestId=[guid]::NewGuid();$ExpectedGeneration=0;$ExpectedGoalFingerprint='';$ExpectedInstance='fixture';$ChangeJson=''
$script:calls=@();$script:prior=$null
function Exact-Executable{'D:/fictional/Host.exe'}
function Exact-Owner{param($owner,$exe)$owner}
function Invoke-Control{param($operation,$instance,$request)
 if($operation -eq 'STATUS'){return @{instanceId='fixture'}}
 $payload=$ChangeJson|ConvertFrom-Json
 $script:calls+=@{action=$payload.action;id="$request";payload=$payload}
 switch($payload.action){
  'GOAL_RECEIPT' {return $script:prior}
  'READ_GOAL' {return @{goal=@{fingerprint='original';status='paused'};goalControls=@{target=@{threadId=$SessionId;generation=1}}}}
  'RESUME_GOAL' {return [pscustomobject]@{kind='GOAL_CONTROL';receipt=@{status='UNKNOWN';id="$request"}}}
  default {throw 'Unexpected operation'}
 }
}
function Run-Branch([string]$name){
 $clause=$switch.Clauses|Where-Object {$_.Item1.Value -eq $name}
 if(!$clause){throw "CLI command missing: $name"}
 . ([scriptblock]::Create("switch('$name'){ '$name' "+$clause.Item2.Extent.Text+' }'))
}
$shown=Run-Branch ResumeCodexGoal
if($shown.state -ne 'GOAL_CONFIRM_REQUIRED' -or $shown.goal.fingerprint -ne 'original' -or ($script:calls.action -join ',') -ne 'GOAL_RECEIPT,READ_GOAL'){throw 'A stopped Goal must be shown before anything resumes it'}
$ExpectedGoalFingerprint='another';$script:calls=@();$refused=$false
try{$null=Run-Branch ResumeCodexGoal}catch{$refused=$_.Exception.Message -eq 'GOAL_CHANGED_REFRESH'}
if(!$refused -or $script:calls.action -contains 'RESUME_GOAL'){throw 'A different Goal was resumed'}
$ExpectedGoalFingerprint='original';$script:calls=@()
$first=Run-Branch ResumeCodexGoal
if(($script:calls.action -join ',') -ne 'GOAL_RECEIPT,READ_GOAL,RESUME_GOAL'){throw 'Resume must reconcile before its bounded read and offer'}
if($script:calls[-1].id -ne "$RequestId" -or $script:calls[-1].payload.input.expectedGoalFingerprint -ne 'original'){throw 'Lost original request or Goal identity'}
$script:prior=$first;$script:calls=@();$second=Run-Branch ResumeCodexGoal
if(($script:calls.action -join ',') -ne 'GOAL_RECEIPT' -or $second.receipt.status -ne 'UNKNOWN'){throw 'An uncertain prior action was offered again'}
$script:calls=@();$null=Run-Branch ReadCodexGoal
if(($script:calls.action -join ',') -ne 'READ_GOAL'){throw 'Goal read performed a write'}
$script:calls=@();$null=Run-Branch ReadCodexGoalReceipt
if(($script:calls.action -join ',') -ne 'GOAL_RECEIPT' -or $script:calls[0].payload.goalRequestId -ne "$RequestId"){throw 'Receipt read lost original identity'}
'GOAL_CLI_BOUNDED_READ_ORIGINAL_ID_UNKNOWN_NO_RESEND_PASS'
