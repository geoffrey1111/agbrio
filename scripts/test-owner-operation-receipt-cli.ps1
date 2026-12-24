$ErrorActionPreference='Stop'
$source=Join-Path $PSScriptRoot '../tools/agbrio-control/control.ps1'
$tree=[Management.Automation.Language.Parser]::ParseFile($source,[ref]$null,[ref]$null)
$switch=$tree.Find({param($n)$n -is [Management.Automation.Language.SwitchStatementAst] -and $n.Condition.Extent.Text -eq '$Command'},$true)
$clause=$switch.Clauses|Where-Object {$_.Item1.Value -eq 'ReadOwnerOperationReceipt'}
if(!$clause){throw 'Receipt CLI missing'}
$RequestId=[guid]::NewGuid();$ExpectedInstance='fixture';$ChangeJson='';$script:calls=@()
function Exact-Executable{'D:/fixture/host.exe'}
function Exact-Owner{param($owner,$exe)$owner}
function Invoke-Control{param($operation,$instance,$identity)
 $script:calls+=@{operation=$operation;identity="$identity";payload=$ChangeJson}
 if($operation -eq 'STATUS'){return @{instanceId='exact'}}
 if($operation -ne 'OWNER_OPERATION_RECEIPT'){throw 'Read unexpectedly invoked a write'}
 if($identity -eq $RequestId){throw 'Query reused old write request as transport identity'}
 if(($ChangeJson|ConvertFrom-Json).requestId -ne "$RequestId"){throw 'Original request lookup lost'}
 return @{state='REJECTED';response=@{errorCode='PRODUCTION_MONITOR_CONFIG_INVALID'}}
}
$body=[scriptblock]::Create("switch('ReadOwnerOperationReceipt'){ 'ReadOwnerOperationReceipt' "+$clause.Item2.Extent.Text+' }')
$r=. $body
if($script:calls.Count -ne 2 -or $r.state -ne 'REJECTED'){throw 'Receipt read did not return original refusal'}
'OWNER_OPERATION_RECEIPT_READ_ONLY_ORIGINAL_ID_NOT_REPLAYED_PASS'
