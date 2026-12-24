# Offline CLI contract test. Never connects to a real owner pipe or conversation.
$ErrorActionPreference='Stop'
$path=Join-Path $PSScriptRoot '../tools/agbrio-control/control.ps1'
$help=& $path -Command DeliveryHelp -Executable 'D:/missing-fixture/ai-work-router.exe' | ConvertFrom-Json
if($help.command -ne 'SendConversationFallback' -or $help.input.priorMcp.prepareAttempts -ne 0){throw 'Offline help unavailable'}
$tokens=$null;$errors=$null
$ast=[Management.Automation.Language.Parser]::ParseFile((Resolve-Path $path),[ref]$tokens,[ref]$errors)
if($errors.Count){throw 'CLI parse failed'}
$switch=$ast.Find({param($n)$n -is [Management.Automation.Language.SwitchStatementAst] -and $n.Condition.Extent.Text -eq '$Command'},$true)
$case=$switch.Clauses | Where-Object {$_.Item1.Value -eq 'SendConversationFallback'}
if(!$case){throw 'Fallback command missing'}
$body=$case.Item2.Extent.Text
$block=[scriptblock]::Create('param([guid]$RequestId,[string]$ChangeJson)'+$body.Substring(1,$body.Length-2))
function Invoke-Fixture([guid]$RequestId,[string]$ChangeJson){
 $script:calls=@()
 function Invoke-Control($operation,$expected,$identity){
  $script:calls+=,$operation
  if($operation -eq 'STATUS'){return @{instanceId='isolated-owner'}}
  if($operation -ne 'CONVERSATION_COMMAND' -or $expected -ne 'isolated-owner'){throw 'Wrong transport'}
  $script:captured=$ChangeJson|ConvertFrom-Json
  return @{status='QUEUED';replyId=$identity.ToString()}
 }
 function Exact-Owner($owner,$exe){if($owner.instanceId -ne 'isolated-owner'){throw 'Owner changed'}}
 function Exact-Executable{return 'isolated-executable'}
 & $block @PSBoundParameters
}
$id=[guid]::NewGuid()
$request=@{threadId='fixture-native-id';text='已授权的交付报告';queueRequested=$true;priorMcp=@{phase='READ_ONLY_FAILED';prepareAttempts=0;executeAttempts=0;actionId=$null}}|ConvertTo-Json -Depth 5
$result=Invoke-Fixture -RequestId $id -ChangeJson $request
if($result.replyId -ne $id.ToString() -or $result.status -ne 'QUEUED'){throw 'Stable request identity lost'}
if($script:captured.action -ne 'SEND_FALLBACK' -or $script:captured.text -ne '已授权的交付报告' -or $script:captured.priorMcp.executeAttempts -ne 0){throw 'Fallback payload changed'}
if(($script:calls -join ',') -ne 'STATUS,CONVERSATION_COMMAND'){throw 'Unexpected transport/retry'}
$failed=$false
try{Invoke-Fixture -ChangeJson $request | Out-Null}catch{$failed=$true}
if(!$failed){throw 'Unsaved request identity accepted'}
$mainTry=$ast.EndBlock.Statements | Where-Object {$_ -is [Management.Automation.Language.TryStatementAst]} | Select-Object -Last 1
$handler=$mainTry.CatchClauses[0].Body.Extent.Text.Replace('exit 1','')
$RequestId=$id
foreach($code in @('REPLY_PREVIOUS_PENDING_CHECK_FIRST','FALLBACK_FORBIDDEN_RECONCILE_ORIGINAL_MCP_ACTION','QUEUE_RESUME_INPUT_INVALID','QUEUE_RESUME_NATIVE_STATE_CHANGED','QUEUE_RESUME_HEAD_CHANGED','QUEUE_RESUME_PREDECESSOR_PENDING')){
 $probe=[scriptblock]::Create('try {throw "'+$code+'"} catch '+$handler)
 $errorResult=& $probe | ConvertFrom-Json
 if($errorResult.errorCode -ne $code -or $errorResult.automaticWriteRetry -ne $false){throw 'Specific reply error was masked or retried'}
}
'DELIVERY_HELP_OFFLINE_UTF8_EXACT_OWNER_SINGLE_FALLBACK_REQUEST_PASS'

