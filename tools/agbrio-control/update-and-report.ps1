#Requires -Version 7.2
[CmdletBinding()]
param([Parameter(Mandatory)][string]$UpdateWrapper,
 [Parameter(Mandatory)][string]$ExpectedWrapperSha256,
 [Parameter(Mandatory)][string]$CheckpointFile,
 [Parameter(Mandatory)][string]$ReportTextFile,
 [Parameter(Mandatory)][string]$ReportThreadId,
 [Parameter(Mandatory)][string]$ReceiptDirectory,
 [Parameter(Mandatory)][string]$Version,
 [string]$RequiredQueueThreadId='',
 [string]$RequiredQueueReplyId='',
 [string]$ExpectedQueuePayloadHash='',
 [string[]]$NoContinuationThreadIds=@(),
 [string]$RequiredCapabilityTool='',
 [switch]$VerifyAutoContinueOff,
 [int]$StartDelaySeconds=0,
 [switch]$ValidateOnly)
$ErrorActionPreference='Stop'
if($RequiredQueueThreadId -or $RequiredQueueReplyId -or $ExpectedQueuePayloadHash){
 if(!$RequiredQueueThreadId -or !$RequiredQueueReplyId -or $ExpectedQueuePayloadHash -notmatch '^[a-fA-F0-9]{64}$'){throw 'An exact original queue identity and payload hash are required'}
}
if((Get-FileHash -LiteralPath $UpdateWrapper).Hash -ine $ExpectedWrapperSha256){throw 'Pinned update wrapper changed'}
$checkpoint=Get-Content -LiteralPath $CheckpointFile -Raw|ConvertFrom-Json
if(!$checkpoint.observedAt -or !$checkpoint.hostInstance -or !$checkpoint.targets){throw 'A live execution checkpoint is required'}
$reportText=Get-Content -LiteralPath $ReportTextFile -Raw -Encoding utf8
if(!$reportText.Trim()){throw 'A concrete completion report is required'}
$sid=[Security.Principal.WindowsIdentity]::GetCurrent().User.Value
$bytes=[Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($sid))
$pipeName='agbrio-agy-oauth-v1-'+[Convert]::ToHexString($bytes).ToLowerInvariant()
function Invoke-Mcp([string]$Name,[hashtable]$Arguments){
 $id=[guid]::NewGuid().ToString()
 $message=@{operation='rpc';protocolVersion='2025-03-26';message=@{jsonrpc='2.0';id=$id;method='tools/call';params=@{name=$Name;arguments=$Arguments}}}|ConvertTo-Json -Depth 45 -Compress
 $pipe=[IO.Pipes.NamedPipeClientStream]::new('.',$pipeName,[IO.Pipes.PipeDirection]::InOut,[IO.Pipes.PipeOptions]::Asynchronous)
 try{
  $pipe.Connect(3000)
  $writer=[IO.StreamWriter]::new($pipe,[Text.UTF8Encoding]::new($false),4096,$true);$writer.WriteLine($message);$writer.Flush()
  $reader=[IO.StreamReader]::new($pipe,[Text.UTF8Encoding]::new($false),$false,4096,$true)
  $read=$reader.ReadLineAsync();if(!$read.Wait(100000)){throw 'MCP response unconfirmed; do not repeat a write'}
  $envelope=$read.Result|ConvertFrom-Json
  if(!$envelope.ok){throw "MCP proxy: $($envelope.error)"}
  $rpc=$envelope.value;if($rpc.id -cne $id -or $rpc.error){throw 'MCP RPC unconfirmed; do not repeat a write'}
  if($rpc.result.isError){throw ($rpc.result.content|Where-Object type -eq 'text'|Select-Object -First 1).text}
  if($null -ne $rpc.result.structuredContent){return $rpc.result.structuredContent}
  return (($rpc.result.content|Where-Object type -eq 'text'|Select-Object -First 1).text|ConvertFrom-Json)
 }finally{$pipe.Dispose()}
}
function Send-Reviewed([string]$Thread,[long]$Generation,[string]$Text,[string]$Identity,[bool]$Claude){
 $input=@{threadId=$Thread;generation=$Generation;sourceSequence=$null;expectedTurnId=$null;text=$Text;mode=if($Claude){'QUEUE'}else{'AUTO'};queueRequested=$Claude}
 $prepared=Invoke-Mcp 'starling_prepare_action' @{requestId=$Identity;operation='SEND_CHAT';input=$input}
 $reference=@{actionId=$prepared.id;expectedHash=$prepared.payloadHash}
 $reference|ConvertTo-Json|Set-Content -LiteralPath (Join-Path $ReceiptDirectory ($Identity+'-prepared.json')) -Encoding utf8
 $review=@{actionId=$prepared.id;expectedHash=$prepared.payloadHash;ruleId=$null;useOwnerAnswer=$false;assessment='Owner explicitly authorized the verified local update, exact interrupted-thread continuation, and completion report to this manager. No old task replay.'}
 # One execute only. Uncertain results remain for independent receipt readback.
 if($prepared.status -eq 'READY'){
  try{Invoke-Mcp 'starling_execute_action' $review|ConvertTo-Json -Depth 30|Set-Content -LiteralPath (Join-Path $ReceiptDirectory ($Identity+'-execute.json')) -Encoding utf8}catch{$_|Out-String|Set-Content -LiteralPath (Join-Path $ReceiptDirectory ($Identity+'-unconfirmed.txt')) -Encoding utf8}
 }
 Invoke-Mcp 'starling_action_receipt' $reference
}
if($ValidateOnly){
 & $UpdateWrapper -ValidateOnly
 if($LASTEXITCODE -ne 0){throw 'Update preflight failed'}
 $cap=Invoke-Mcp 'starling_capabilities' @{}
 if($cap.grant.scope -ne 'INSTANCE' -or $cap.grant.approvalMode -ne 'CONVERSATION_REVIEW'){throw 'The existing proxy grant cannot review this authorized report'}
 Write-Host 'DETACHED_UPDATE_REPORT_VALIDATED_ONLY; no stop, message or provider test'
 return
}
New-Item -ItemType Directory -Path $ReceiptDirectory -Force|Out-Null
if(Test-Path -LiteralPath (Join-Path $ReceiptDirectory 'state.json')){throw 'An update attempt already has a receipt here. Read it; never replay the job.'}
$log=Join-Path $ReceiptDirectory 'independent-update.log'
Start-Transcript -LiteralPath $log|Out-Null
$installedReady=$false
try{
 @{stage='STARTED';at=[datetime]::UtcNow.ToString('o');version=$Version}|ConvertTo-Json|Set-Content -LiteralPath (Join-Path $ReceiptDirectory 'state.json') -Encoding utf8
 if($StartDelaySeconds -gt 0){Start-Sleep -Seconds ([Math]::Min(60,$StartDelaySeconds))}
 # Refresh only candidate active identities immediately before stop. The first
 # read is cached metadata, not a provider-wide transcript poll.
 $watches=(Invoke-Mcp 'starling_read_app' @{view='WATCHES'}).watches
 $ids=@(@($checkpoint.targets.threadId)+@($watches|Where-Object {$_.enabled -and ($_.state -eq 'RUNNING' -or $_.snapshot.state -eq 'RUNNING')}|ForEach-Object threadId))|Select-Object -Unique
 $live=@()
 foreach($thread in $ids){
  try{
   $read=Invoke-Mcp 'starling_read_chat' @{threadId=$thread};$state=$read.state
   $provider=if($state.provider){$state.provider}elseif($thread.Contains(':')){$thread.Split(':')[0].ToUpperInvariant()}else{'CODEX'}
   $live+=@{threadId=$thread;nativeId=if($thread.Contains(':')){$thread.Split(':',2)[1]}else{$thread};generation=$state.watch.generation;cwd=$state.watch.cwd;provider=$provider;observedAt=[datetime]::UtcNow.ToString('o');wasExecuting=[bool]($state.externalBusy -eq $true -or $state.ownedTurnId -or $state.controllableTurnId -or $state.progress.promptPending -eq $true);ownedTurnId=$state.ownedTurnId;controlTurnId=$state.controllableTurnId;replyId=$state.progress.replyId;snapshotTurnId=$state.watch.snapshot.turnId;lastNativeEventAt=$state.progress.lastNativeEventAt}
  }catch{$live+=@{threadId=$thread;wasExecuting=$false;observation='READ_UNCONFIRMED';error=$_.Exception.Message}}
 }
 $checkpoint.targets=$live;$checkpoint.observedAt=[datetime]::UtcNow.ToString('o')
 $checkpoint|ConvertTo-Json -Depth 25|Set-Content -LiteralPath (Join-Path $ReceiptDirectory 'pre-stop-live-checkpoint.json') -Encoding utf8
 & $UpdateWrapper
 if($LASTEXITCODE -ne 0){throw 'Update wrapper did not confirm readiness'}
 $control=Join-Path (Split-Path -Parent $UpdateWrapper) ('control-readback.ps1')
 $status=& $control -Command Status -Executable 'D:/apps/AI Work Router/ai-work-router.exe'|Out-String|ConvertFrom-Json
 if($status.state -ne 'RUNNING' -or $status.appVersion -cne $Version){throw 'Updated Host readiness is unconfirmed'}
 $installedReady=$true
 $metadataReady=$false
 for($attempt=0;$attempt -lt 30;$attempt++){
  try{$metadata=Invoke-RestMethod -Uri 'http://127.0.0.1:47114/.well-known/oauth-protected-resource/mcp' -TimeoutSec 2 -NoProxy;if($metadata.resource -eq 'http://127.0.0.1:47114/mcp'){$metadataReady=$true;break}}catch{}
  Start-Sleep -Seconds 2
 }
 if(!$metadataReady){throw 'Host installed and running; its MCP listener is unconfirmed'}
 $proxyReady=$false
 for($attempt=0;$attempt -lt 7;$attempt++){try{$capabilities=Invoke-Mcp 'starling_capabilities' @{};$proxyReady=$true;break}catch{if($attempt -lt 6){Start-Sleep -Seconds 10}}}
 if(!$proxyReady){throw 'Host installed and running; proxy authorization/readiness is unconfirmed'}
 if($RequiredCapabilityTool -and !@($capabilities.tools|Where-Object {$_.name -ceq $RequiredCapabilityTool}).Count){throw 'Host installed; required tool discovery remains unconfirmed'}
 if($VerifyAutoContinueOff){
  $zones=& $control -Command ListManagementZones|Out-String|ConvertFrom-Json
  if($LASTEXITCODE -ne 0 -or $null -eq $zones.zones){throw 'Installed; member policy readback remains unconfirmed'}
  $members=@($zones.zones|ForEach-Object {$_.members})
  if(@($members|Where-Object {$_.autoContinue -isnot [bool]}).Count){throw 'Installed; member policy schema is unconfirmed'}
  $enabled=@($members|Where-Object {$_.autoContinue -eq $true})
  if($capabilities.memberAutoContinue.default -ne $false -or $enabled.Count){throw 'Installed; expected default-OFF member policy was not confirmed; no settings were changed'}
  @{observedAt=[datetime]::UtcNow.ToString('o');default=$false;memberCount=$members.Count;enabledCount=$enabled.Count;settingsChanged=$false}|ConvertTo-Json|Set-Content -LiteralPath (Join-Path $ReceiptDirectory 'auto-continue-off-readback.json') -Encoding utf8
 }

 if($capabilities.appVersion -cne $Version -or $capabilities.management.automaticCodexNoticeDelivery -cne 'WAIT_FOR_IDLE_NEVER_STEER' -or $capabilities.management.memberNotifications.cliCommand -cne 'SetMemberNotifications'){throw 'Host is installed; notification feature discovery does not match the verified version'}
 @{appVersion=$capabilities.appVersion;memberAutoContinue=$capabilities.memberAutoContinue;management=$capabilities.management;queuedMessageWithdrawal=$capabilities.queuedMessageWithdrawal;requiredTool=$RequiredCapabilityTool;observedAt=[datetime]::UtcNow.ToString('o')}|ConvertTo-Json -Depth 25|Set-Content -LiteralPath (Join-Path $ReceiptDirectory 'feature-readback.json') -Encoding utf8
 if($RequiredQueueReplyId){
  # Observation only: the updated Host owns the original durable FIFO writer.
  # Never manufacture another action or retry the original business message.
  $queueResult=@{threadId=$RequiredQueueThreadId;replyId=$RequiredQueueReplyId;status='READ_UNCONFIRMED';automaticReplay=$false}
  for($attempt=0;$attempt -lt 40;$attempt++){
   try{
    $chat=Invoke-Mcp 'starling_read_chat' @{threadId=$RequiredQueueThreadId}
    $original=@($chat.state.replies|Where-Object {$_.id -ceq $RequiredQueueReplyId})
    if($original.Count -eq 1){
     if($original[0].threadId -cne $RequiredQueueThreadId -or $original[0].payloadHash -cne $ExpectedQueuePayloadHash){throw 'Original queue identity changed; no replay permitted'}
     $queueResult=@{threadId=$RequiredQueueThreadId;replyId=$RequiredQueueReplyId;payloadHash=$original[0].payloadHash;status=$original[0].status;turnId=$original[0].turnId;errorCode=$original[0].errorCode;queueStatus=$chat.state.queueStatus;observedAt=[datetime]::UtcNow.ToString('o');automaticReplay=$false}
     $queueResult|ConvertTo-Json -Depth 12|Set-Content -LiteralPath (Join-Path $ReceiptDirectory 'required-original-queue-receipt.json') -Encoding utf8
     if($queueResult.status -in 'SENT','UNKNOWN','FAILED','CANCELLED','ACKNOWLEDGED'){break}
    }
   }catch{Write-Warning 'Original queue readback unconfirmed; no send or replay.'}
   Start-Sleep -Seconds 3
  }
  $queueResult|ConvertTo-Json -Depth 12|Set-Content -LiteralPath (Join-Path $ReceiptDirectory 'required-original-queue-receipt.json') -Encoding utf8
  $reportText+="`n原队列实际回读：reply $RequiredQueueReplyId，status=$($queueResult.status)，native turn=$($queueResult.turnId)。仅更新后的 Host 从原记录投递，没有另建业务消息；SENT 证明原生接受，不代表业务已完成。"
 }
 $results=@()
 foreach($target in $checkpoint.targets){
  if(!$target.wasExecuting){continue}
  try{
   $chat=Invoke-Mcp 'starling_read_chat' @{threadId=$target.threadId}
   $state=$chat.state
   $unconfirmed=@($state.replies|Where-Object {$_.status -in 'UNKNOWN','SENDING'}).Count -gt 0
   $busy=$state.externalBusy -eq $true -or $state.ownedTurnId -or $state.controllableTurnId -or $state.progress.promptPending -eq $true
   $generation=$state.watch.generation
   $completion=$state.watch.snapshot.state -in 'RESULT_READY','IDLE'
   if($target.threadId -in $NoContinuationThreadIds){$outcome='OWNER_NO_CONTINUATION_NO_SEND'}
   elseif($busy){$outcome='CURRENT_NATIVE_TURN_RUNNING_NO_SEND'}
   elseif($unconfirmed){$outcome='UNKNOWN_FENCE_RETAINED'}
   elseif($state.requests.Count -gt 0 -or @($state.asyncQuestions|Where-Object {$_ -and $_.responseSent -ne $true}).Count -gt 0){$outcome='OWNER_REQUEST_RETAINED'}
   elseif($state.goal.status -in 'paused','blocked','usageLimited','PAUSED','BLOCKED','USAGE_LIMITED'){$outcome='GOAL_STATE_RETAINED'}
   elseif($completion){$outcome='IDLE_OR_RESULT_VISIBLE_NO_REPLAY'}
   elseif($generation -ne $target.generation -or !$state.watch.enabled){$outcome='TARGET_CHANGED_OR_PAUSED'}
   elseif(!$target.snapshotTurnId -or $state.watch.snapshot.turnId -cne $target.snapshotTurnId){$outcome='ORIGINAL_TURN_CHANGED_NO_SEND'}
   elseif($state.watch.snapshot.state -eq 'INTERRUPTED'){
    $receipt=Send-Reviewed $target.threadId $generation '继续' ('update-'+$Version+'-continue-'+$target.threadId.Replace(':','-')) ($state.provider -eq 'CLAUDE_CODE')
    $outcome='INTERRUPTED_CONTINUATION_REVIEWED_ONCE'
   }else{$outcome='STATE_UNCONFIRMED_NO_SEND'}
   $results+=@{threadId=$target.threadId;result=$outcome}
  }catch{$results+=@{threadId=$target.threadId;result='READ_UNCONFIRMED_NO_SEND';error=$_.Exception.Message}}
 }
 ConvertTo-Json -InputObject $results -Depth 25|Set-Content -LiteralPath (Join-Path $ReceiptDirectory 'original-target-readback.json') -Encoding utf8
 $reportText+="`n`n更新前活跃原对话核对（不是业务完成证明）：`n"+($results|ForEach-Object {"- $($_.threadId)：$($_.result)"}|Out-String)
 $target=$null
 for($attempt=0;$attempt -lt 12;$attempt++){try{$target=Invoke-Mcp 'starling_read_chat' @{threadId=$ReportThreadId};break}catch{if($attempt -lt 11){Start-Sleep -Seconds 5}}}
 if(!$target){throw 'Host installed and running; the exact reporting manager could not be read'}
 $report=Send-Reviewed $ReportThreadId $target.state.watch.generation $reportText ('update-'+$Version+'-completion-report') $true
 $report|ConvertTo-Json -Depth 35|Set-Content -LiteralPath (Join-Path $ReceiptDirectory 'completion-report-receipt.json') -Encoding utf8
 @{stage='INSTALLED_AND_RUNNING';version=$Version;host=$status;report=$report;at=[datetime]::UtcNow.ToString('o')}|ConvertTo-Json -Depth 35|Set-Content -LiteralPath (Join-Path $ReceiptDirectory 'state.json') -Encoding utf8
 # Read only this actual requested completion report; never send a test or a
 # second report if the manager is busy or its native row arrives late.
 $referenceFile=Join-Path $ReceiptDirectory ('update-'+$Version+'-completion-report-prepared.json')
 $reference=Get-Content -LiteralPath $referenceFile -Raw|ConvertFrom-Json -AsHashtable
 for($attempt=0;$attempt -lt 240;$attempt++){
  if($report.delivery.status -in 'SENT','FAILED','CANCELLED','ACKNOWLEDGED'){break}
  Start-Sleep -Seconds 5
  try{$report=Invoke-Mcp 'starling_action_receipt' $reference;$report|ConvertTo-Json -Depth 35|Set-Content -LiteralPath (Join-Path $ReceiptDirectory 'completion-report-receipt.json') -Encoding utf8}catch{Write-Warning 'Completion report readback unavailable; retaining the original identity.'}
 }
}catch{
 @{stage=if($installedReady){'INSTALLED_REPORT_OR_READBACK_UNCONFIRMED'}else{'UNCONFIRMED_RETAIN_RECEIPTS_NO_REPLAY'};version=$Version;error=$_.Exception.Message;at=[datetime]::UtcNow.ToString('o')}|ConvertTo-Json|Set-Content -LiteralPath (Join-Path $ReceiptDirectory 'state.json') -Encoding utf8
 throw
}finally{Stop-Transcript|Out-Null}
