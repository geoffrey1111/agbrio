# Offline parameter/guard regression; no production messages.
$ErrorActionPreference='Stop'
$tokens=$null;$errors=$null
$ast=[Management.Automation.Language.Parser]::ParseFile((Resolve-Path "$PSScriptRoot/../tools/agbrio-control/control.ps1"),[ref]$tokens,[ref]$errors)
if($errors.Count){throw 'Parse failed'}
$switch=$ast.Find({param($n)$n -is [Management.Automation.Language.SwitchStatementAst] -and $n.Condition.Extent.Text -eq '$Command'},$true)
$body=($switch.Clauses|Where-Object {$_.Item1.Value -eq 'ContinueConversation'}).Item2.Extent.Text
$block=[scriptblock]::Create('switch("ContinueConversation"){"ContinueConversation"'+$body+'}')
function Fixture($busy,$queued,$expected=1){
 $SessionId='antigravity:fixture';$ExpectedGeneration=$expected;$RequestId=[guid]::NewGuid();$script:sent=@()
 function Exact-Executable{'fixture'};function Exact-Owner{}
 function Invoke-Control($op,$instance,$id){
  if($op -eq 'STATUS'){return @{instanceId='fixture'}}
  $p=$ChangeJson|ConvertFrom-Json
  if($p.action -eq 'READ'){return @{externalBusy=$busy;ownedTurnId=$null;watch=@{generation=1;snapshot=@{turnId='managed:synthetic'}};replies=$(if($queued){@(@{status='QUEUED'})}else{@()})}}
  $script:sent+=,$p;return @{status='SENDING'}
 }
 & $block
}
Fixture $false $false|Out-Null
if($script:sent.Count -ne 1 -or $null -ne $script:sent[0].expectedTurnId -or $script:sent[0].text -ne '继续' -or $script:sent[0].mode -ne 'SEND'){throw 'ACP context regression'}
Fixture $false $true|Out-Null
if($script:sent[0].mode -ne 'QUEUE' -or !$script:sent[0].queueRequested){throw 'FIFO lost'}
$r=Fixture $true $false
if($r.state -ne 'ALREADY_RUNNING' -or $script:sent.Count){throw 'Busy conversation was sent again'}
$rejected=$false;try{Fixture $false $false 2|Out-Null}catch{$rejected=$true};if(!$rejected -or $script:sent.Count){throw 'Generation fence lost'}
'AGY_CONTINUE_NULL_ANCHOR_FIFO_BUSY_AND_GENERATION_PASS'
