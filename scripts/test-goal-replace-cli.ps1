# Executes the actual CLI branch with a fictional owner; no Host/provider writes.
$ErrorActionPreference='Stop'
$tree=[Management.Automation.Language.Parser]::ParseFile((Join-Path $PSScriptRoot '../tools/agbrio-control/control.ps1'),[ref]$null,[ref]$null)
$switch=$tree.Find({param($n)$n -is [Management.Automation.Language.SwitchStatementAst] -and $n.Condition.Extent.Text -eq '$Command'},$true)
$clause=$switch.Clauses|Where-Object {$_.Item1.Value -eq 'ReplaceCodexGoal'}
if(!$clause){throw 'ReplaceCodexGoal CLI command missing'}
$body=[scriptblock]::Create("switch('ReplaceCodexGoal'){ 'ReplaceCodexGoal' "+$clause.Item2.Extent.Text+' }')
$SessionId='00000000-0000-4000-8000-000000000021';$RequestId=[guid]::NewGuid();$ExpectedGeneration=0;$ExpectedInstance='fixture';$ExpectedGoalFingerprint='';$GoalObjective='t-new approved work';$ChangeJson=''
$script:calls=@();$script:prior=$null;$script:missing=$false
function Exact-Executable{'D:/fictional/Host.exe'}
function Exact-Owner{param($owner,$exe)$owner}
function Invoke-Control{param($operation,$instance,$request)
 if($operation -eq 'STATUS'){return @{instanceId='fixture'}}
 $payload=$ChangeJson|ConvertFrom-Json
 $script:calls+=@{action=$payload.action;id="$request";payload=$payload}
 switch($payload.action){
  'GOAL_RECEIPT' {return $script:prior}
  'READ_GOAL' {return @{target=@{threadId=$SessionId;generation=1};goal=$(if($script:missing){$null}else{@{fingerprint='original';status='blocked'}})}}
  'REPLACE_GOAL' {return [pscustomobject]@{kind='GOAL_CONTROL';receipt=@{id="$request";status='UNKNOWN';result=@{operation='REPLACE_GOAL';intent=$payload.input}}}}
  default {throw 'Unexpected operation'}
 }
}
$r=. $body
if(($script:calls.action -join ',') -ne 'GOAL_RECEIPT,READ_GOAL,REPLACE_GOAL'){throw 'Must reconcile before read and replacement'}
if($script:calls[-1].id -ne "$RequestId" -or $script:calls[-1].payload.input.objective -ne $GoalObjective -or $script:calls[-1].payload.input.expectedGoalFingerprint -ne 'original'){throw 'Lost exact request/Goal/new objective'}
$script:prior=$r;$script:calls=@();$repeat=. $body
if(($script:calls.action -join ',') -ne 'GOAL_RECEIPT' -or $repeat.receipt.status -ne 'UNKNOWN'){throw 'Unknown request repeated a native offer'}
$GoalObjective='t-different work';$script:calls=@();$caught=$false
try{$null=. $body}catch{$caught=$_.Exception.Message -eq 'GOAL_CONTROL_ARGUMENTS_CHANGED'}
if(!$caught -or ($script:calls.action -join ',') -ne 'GOAL_RECEIPT'){throw 'Reused RequestId silently changed its new objective'}
$script:prior=$null;$script:missing=$true;$GoalObjective='t-new approved work';$script:calls=@();$null=. $body
if($null -ne $script:calls[-1].payload.input.expectedGoalFingerprint){throw 'Missing Goal must be explicitly pinned as null'}
'GOAL_REPLACE_CLI_EXACT_INPUT_RECEIPT_FIRST_UNKNOWN_NO_RESEND_PASS'
