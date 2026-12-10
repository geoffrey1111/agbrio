[CmdletBinding()]
param(
 [ValidateSet('DeliveryHelp','WatchStatus','ReadTurnOutcomes','NotifyManager','DeliveryNoticeReceipt','RespondConversationQuestion','CloseConversationQuestion','RefreshCodexMcpTools','CodexMcpToolsStatus','SendConversationFallback','ReadConversation','SendConversation','ReadMessageReceipt','ContinueConversation','CancelQueuedReply','AcknowledgeUnknownReply','AcknowledgeRestartUnknowns','ArchiveConversation','UnarchiveConversation','ListArchivedConversations','UnloadIdleAntigravitySessions','ChainAutosyncStatus','ChainAutosyncConfigure','Status','UpdateReadiness','ResumeInterruptedQueue','Capabilities','Diagnostics','Start','Stop','Restart','PublishBoard','PublishReviewBoard','RegisterCodexNotices','ReadManagementZone','ReplaceZoneManager','AddZoneExecutors','ListManagementZones','ChangeManagementZone','SetMemberNotifications','ConversationOptions','CreateConversation','ConversationReceipt','AntigravityPermissions','SetAntigravityPermissions','SetAntigravityQueuedMessages','ProductionMonitorStatus','ProductionMonitorConfigure','PatrolStatus','PatrolEnable','PatrolDisable','PatrolConfigure','ClaudeManagerWake','SetClaudeManagerWake','RefreshClaudePlugin')][string]$Command='Status',
 [int]$ReviewPort=47816,
 [string]$Title='互动审批看板',
 [string]$NoticeBindingFile='',
 [string]$ZoneId='',
 [ValidateSet('CLAUDE_CODE','CODEX','ANTIGRAVITY')][string]$Provider='CLAUDE_CODE',
 [string]$SessionId='',
 [long]$ExpectedRevision=0,
 [string]$ExecutorsJson='',
 [string]$ChangeJson='',
 [string]$ChangeJsonFile='',
 [switch]$Compact,
 [string]$MemberThreadId='',
 [long]$ExpectedGeneration=0,
 [ValidateSet('ON','OFF')][string]$AutoContinue,
 [ValidateSet('ON','OFF')][string]$AutoContinueReview,
 [ValidateSet('OFF','IMPORTANT','ALL')][string]$SubscriptionReportingMode='ALL',
 [ValidateSet('ASK','FULL_ACCESS')][string]$PermissionMode='ASK',
 [ValidateSet('queue','send-immediately')][string]$QueuedMessages='queue',
 [bool]$ClaudeWakeEnabled=$false,
 [string]$CreationInputFile='',
 [string]$PatrolConfigFile='',
 [string]$Folder='',
 [int]$IdleMinutes=0,
 [string]$Executable=(Join-Path $PSScriptRoot '..\ai-work-router.exe'),
 [string]$ExpectedInstance='',
 [guid]$RequestId=[guid]::NewGuid()
)
$ErrorActionPreference='Stop'
$OutputEncoding=[Text.UTF8Encoding]::new($false)
[Console]::OutputEncoding=$OutputEncoding
[Console]::InputEncoding=$OutputEncoding
if($Command -eq 'DeliveryHelp'){
 @{schemaVersion=1;message='本地发送与问题卡操作';command='SendConversationFallback';cliPath=$PSCommandPath;requestId='Save one stable GUID before calling';input=@{threadId='<full native ID>';text='<authorized message>';queueRequested=$true;priorMcp=@{phase='READ_ONLY_FAILED';prepareAttempts=0;executeAttempts=0;actionId=$null}};usage='pwsh -NoProfile -File <cliPath> -Command SendConversationFallback -ChangeJsonFile <utf8.json> -RequestId <stable-guid>';authority='AUTHORIZED_LOCAL_SHELL_ONLY_NOT_REMOTE_MCP';forbidden='Any MCP prepare/execute attempt or actionId: reconcile original receipt instead';failure='Report BLOCKED with errorCode and replyId; do not silently finish at NOT_SENT';encoding='UTF-8 without BOM';directSend='SendConversation mode SEND: omitted/null expectedTurnId selects freshly read idle turn (rc.226+); explicit stale ID rejected; busy requires explicit QUEUE or STEER';fallbackModes='queueRequested false sends only when idle; true explicitly queues; Claude requires true';acknowledgeUnknown='Primary local owner unlock: AcknowledgeUnknownReply -SessionId <full-native-id> (or -ChangeJson {threadId,replyId?,confirmed:true}) marks UNKNOWN receipts ACKNOWLEDGED without resending and preserves QUEUED messages for dispatch';questions='RespondConversationQuestion {threadId,requestId,revision,answers:<exact-id map>}; CloseConversationQuestion {threadId,generation,requestId,revision} locally dismisses only isBlocking:false, never answers';noticeFallback='NotifyManager {threadId,generation,turnId,managerId,blocked:false} -RequestId <stable-guid> uses the existing local TASK subscription/plugin, metadata only; DeliveryNoticeReceipt {noticeId} distinguishes accepted vs native DELIVERED; ReadConversation works offline';network='Does not call ChatGPT MCP gateway or restart any provider'}|ConvertTo-Json -Depth 6
 return
}

if($ChangeJsonFile){if($ChangeJson){throw 'Choose ChangeJson or ChangeJsonFile'};$ChangeJson=Get-Content -LiteralPath $ChangeJsonFile -Raw -Encoding utf8}
$sid=[Security.Principal.WindowsIdentity]::GetCurrent().User.Value
$hash=[Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($sid))).ToLowerInvariant()
$pipeName='agbrio-control-v1-'+$hash
function Invoke-Control([string]$Operation,[string]$Expected='',[guid]$Identity=[guid]::NewGuid()) {
 $pipe=[IO.Pipes.NamedPipeClientStream]::new('.', $pipeName, [IO.Pipes.PipeDirection]::InOut,[IO.Pipes.PipeOptions]::Asynchronous,[Security.Principal.TokenImpersonationLevel]::Identification)
 try {
  $pipe.Connect(2000)
  $payload=@{apiVersion=1;requestId=$Identity.ToString();command=$Operation;expectedInstance=if($Expected){$Expected}else{$null}}
  if($Operation -eq 'PUBLISH_REVIEW_BOARD'){$payload.folder=$Folder;$payload.reviewPort=$ReviewPort;$payload.title=$Title}
  if($Operation -eq 'PUBLISH_BOARD'){$payload.folder=$Folder}
  if($Operation -eq 'REGISTER_CODEX_NOTICES'){$payload.noticeBinding=Get-Content -LiteralPath $NoticeBindingFile -Raw|ConvertFrom-Json}
  if($Operation -in 'READ_MANAGEMENT_ZONE','REPLACE_ZONE_MANAGER','ADD_ZONE_EXECUTORS'){$payload.zoneId=$ZoneId}
  if($Operation -eq 'REPLACE_ZONE_MANAGER'){
   $payload.expectedRevision=$ExpectedRevision
   $payload.newManager=@{provider=$Provider;sessionId=$SessionId}
  }
  if($Operation -eq 'ADD_ZONE_EXECUTORS'){
   $payload.expectedRevision=$ExpectedRevision
   $payload.executors=ConvertFrom-Json -InputObject $ExecutorsJson -AsHashtable -NoEnumerate
  }
  if($Operation -eq 'CHANGE_MANAGEMENT_ZONE'){$change=ConvertFrom-Json -InputObject $ChangeJson -AsHashtable -NoEnumerate;if(!$change -or $change -isnot [System.Collections.IDictionary]){throw 'MANAGEMENT_REQUEST_INVALID'};if($change.Contains('requestId') -and $change.requestId -ne $Identity.ToString()){throw 'MANAGEMENT_REQUEST_INVALID'};$change.requestId=$Identity.ToString();$payload.managementChange=$change}
  if($Operation -eq 'SET_CLAUDE_MANAGER_WAKE'){$payload.claudeWakeEnabled=$ClaudeWakeEnabled}
  if($Operation -eq 'SET_ANTIGRAVITY_PERMISSIONS'){$payload.permissionMode=$PermissionMode}
  if($Operation -eq 'SET_ANTIGRAVITY_QUEUED_MESSAGES'){$payload.queuedMessages=$QueuedMessages}
  if($Operation -eq 'CONVERSATION_COMMAND'){$payload.conversationCommand=ConvertFrom-Json -InputObject $ChangeJson -AsHashtable}
  if($Operation -eq 'RESUME_INTERRUPTED_QUEUE'){$payload.queueResume=ConvertFrom-Json -InputObject $ChangeJson -AsHashtable}
  if($Operation -eq 'CHAIN_AUTOSYNC_CONFIGURE'){$payload.chainAutosync=ConvertFrom-Json -InputObject $ChangeJson -AsHashtable}
  if($Operation -eq 'PRODUCTION_MONITOR_CONFIGURE'){$payload.productionMonitor=ConvertFrom-Json -InputObject $ChangeJson -AsHashtable}
  if($Operation -eq 'PATROL_CHANGE'){$change=ConvertFrom-Json -InputObject $ChangeJson -AsHashtable -NoEnumerate;if(!$change){throw 'PATROL_REQUEST_INVALID'};if($change.Contains('requestId') -and $change.requestId -ne $Identity.ToString()){throw 'PATROL_REQUEST_INVALID'};$change.requestId=$Identity.ToString();$payload.patrolChange=$change}
  if($Operation -eq 'PATROL_ENABLE' -and $PatrolConfigFile){$payload.patrolConfig=Get-Content -LiteralPath $PatrolConfigFile -Raw|ConvertFrom-Json}
  if($Operation -eq 'CREATE_CONVERSATION'){$payload.creationInput=$creationInput}
  $bytes=[Text.Encoding]::UTF8.GetBytes(($payload | ConvertTo-Json -Depth 8 -Compress)+"`n")
  $write=$pipe.WriteAsync($bytes,0,$bytes.Length);if(!$write.Wait(3000)){throw 'APP_CONTROL_WRITE_UNCONFIRMED'};$write.GetAwaiter().GetResult()
  $buffer=[byte[]]::new(8192);$output=[IO.MemoryStream]::new();$deadline=[DateTime]::UtcNow.AddSeconds($(if($Operation -in 'CONVERSATION_OPTIONS','CREATE_CONVERSATION','REFRESH_CLAUDE_PLUGIN','CONVERSATION_COMMAND'){120}else{5}))
  try {
   while($true){
    $remaining=[int][Math]::Max(1,($deadline-[DateTime]::UtcNow).TotalMilliseconds)
    $read=$pipe.ReadAsync($buffer,0,$buffer.Length);if(!$read.Wait($remaining)){throw 'APP_CONTROL_RESPONSE_UNCONFIRMED'};$count=$read.GetAwaiter().GetResult()
    if($count -eq 0){throw 'APP_CONTROL_RESPONSE_UNCONFIRMED'}
    $end=[Array]::IndexOf($buffer,[byte]10,0,$count);$length=if($end -ge 0){$end}else{$count}
    if($output.Length+$length -gt 131072){throw 'APP_CONTROL_RESPONSE_TOO_LARGE'};$output.Write($buffer,0,$length)
    if($end -ge 0){break};if([DateTime]::UtcNow -ge $deadline){throw 'APP_CONTROL_RESPONSE_UNCONFIRMED'}
   }
   $reply=[Text.Encoding]::UTF8.GetString($output.ToArray()) | ConvertFrom-Json
   if($reply.errorCode){throw [string]$reply.errorCode}
   if($reply.apiVersion -ne 1 -or $reply.requestId -ne $Identity.ToString()){throw 'APP_CONTROL_RESPONSE_INVALID'}
   $ack=[Text.Encoding]::ASCII.GetBytes("ACK`n");$sent=$pipe.WriteAsync($ack,0,$ack.Length)
   if(!$sent.Wait(1000)){throw 'APP_CONTROL_RESPONSE_UNCONFIRMED'};$sent.GetAwaiter().GetResult()
   # Wait for this pipe instance to close before opening another. No command is
   # retried if completion of this exchange is uncertain.
   $closed=$pipe.ReadAsync($buffer,0,1)
   if(!$closed.Wait(1000)){throw 'APP_CONTROL_RESPONSE_UNCONFIRMED'}
   if($closed.GetAwaiter().GetResult() -ne 0){throw 'APP_CONTROL_RESPONSE_INVALID'}
   return $reply.data
  } finally {$output.Dispose()}
 } finally {$pipe.Dispose()}
}
function Exact-Executable {
 $resolved=(Resolve-Path -LiteralPath $Executable).Path
 if([IO.Path]::GetFileName($resolved) -ne 'ai-work-router.exe'){throw 'APP_CONTROL_EXECUTABLE_INVALID'}
 $item=Get-Item -LiteralPath $resolved
 if($item.Attributes -band [IO.FileAttributes]::ReparsePoint){throw 'APP_CONTROL_EXECUTABLE_INVALID'}
 return $resolved
}
function Exact-Owner($Status,[string]$Path) {
 $process=Get-CimInstance Win32_Process -Filter ('ProcessId='+[int]$Status.pid)
 if(!$process -or $process.ExecutablePath -ine $Path){throw 'APP_CONTROL_EXECUTABLE_MISMATCH'}
 return $process
}
function Start-Host([string]$Path) {
 $existing=@(Get-CimInstance Win32_Process -Filter "Name='ai-work-router.exe'" | Where-Object {$_.ExecutablePath -ieq $Path})
 if($existing.Count){$state=Invoke-Control 'STATUS';$null=Exact-Owner $state $Path;return $state}
 # The desktop Explorer owns this launch, so a terminal/agent job cannot
 # terminate the resident app when its parent conversation closes.
 $currentSession=([Diagnostics.Process]::GetCurrentProcess()).SessionId
 $explorers=@(Get-CimInstance Win32_Process -Filter "Name='explorer.exe'" | Where-Object {$_.SessionId -eq $currentSession})
 if(!$explorers.Count){throw 'APP_CONTROL_DESKTOP_OWNER_UNAVAILABLE'}
 foreach($explorer in $explorers){$ownerInfo=Invoke-CimMethod -InputObject $explorer -MethodName GetOwnerSid;if($ownerInfo.Sid -ne $sid){throw 'APP_CONTROL_DESKTOP_OWNER_MISMATCH'}}
 $shellWindows=(New-Object -ComObject Shell.Application).Windows()
 try {
  $location=[object]0;$root=[object]0;$handle=[int]0
  $desktopShell=$shellWindows.FindWindowSW([ref]$location,[ref]$root,8,[ref]$handle,1)
  if(!$desktopShell -or !$desktopShell.Document.Application){throw 'APP_CONTROL_INDEPENDENT_START_UNAVAILABLE'}
  $desktopShell.Document.Application.ShellExecute($Path,'',(Split-Path -Parent $Path),'open',0)
 } finally {if($shellWindows){[void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($shellWindows)}}
 $deadline=[DateTime]::UtcNow.AddSeconds(30)
 while([DateTime]::UtcNow -lt $deadline){
  try {$state=Invoke-Control 'STATUS';$null=Exact-Owner $state $Path;return $state} catch {
   if($_.Exception.Message -eq 'APP_CONTROL_EXECUTABLE_MISMATCH'){throw}
   Start-Sleep -Milliseconds 250
  }
 }
 throw 'APP_CONTROL_START_UNCONFIRMED'
}
function Stop-Host([string]$Path) {
 $instanceValue=[guid]::Empty
 if(!$ExpectedInstance -or ![guid]::TryParse($ExpectedInstance,[ref]$instanceValue)){throw 'APP_CONTROL_EXPECTED_INSTANCE_REQUIRED'}
 $state=Invoke-Control 'STATUS'
 if($state.instanceId -ne $ExpectedInstance){throw 'APP_CONTROL_INSTANCE_CHANGED'}
 $owner=Exact-Owner $state $Path
 # One write only. Even if its response is lost, inspect the old process; never
 # resend or kill it, and never continue restart until its exit is proven.
 $uncertain=$false
 try {$null=Invoke-Control 'SHUTDOWN' $ExpectedInstance $RequestId} catch {if($_.Exception.Message -match 'APP_CONTROL_BUSY_TURNS|APP_CONTROL_UPDATE_WRITER_BUSY|APP_CONTROL_UPDATE_STATE_UNCONFIRMED'){throw};$uncertain=$true}
 $deadline=[DateTime]::UtcNow.AddSeconds(30)
 while([DateTime]::UtcNow -lt $deadline){
  $current=Get-CimInstance Win32_Process -Filter ('ProcessId='+$owner.ProcessId)
  if(!$current -or $current.CreationDate -ne $owner.CreationDate){return @{state='STOPPED';instanceId=$ExpectedInstance;pid=$owner.ProcessId;receiptUncertain=$uncertain}}
  Start-Sleep -Milliseconds 250
 }
 throw 'APP_CONTROL_SHUTDOWN_UNCONFIRMED'
}
try {
 $result=switch($Command){
  'Status' {Invoke-Control 'STATUS' $ExpectedInstance $RequestId}
  'ReadConversation' {if(!$SessionId){throw 'Full native SessionId required'};$ChangeJson=@{action='READ';threadId=$SessionId;compact=[bool]$Compact}|ConvertTo-Json -Compress;$owner=Invoke-Control 'STATUS' $ExpectedInstance;Invoke-Control 'CONVERSATION_COMMAND' $owner.instanceId $RequestId}
  'RefreshCodexMcpTools' {
   if(!$SessionId){throw 'Full native Codex SessionId required'}
   $ChangeJson=@{action='MCP_TOOLS';threadId=$SessionId;statusOnly=$false}|ConvertTo-Json -Compress
   $owner=Invoke-Control 'STATUS' $ExpectedInstance;Invoke-Control 'CONVERSATION_COMMAND' $owner.instanceId $RequestId
  }
  'CodexMcpToolsStatus' {
   if(!$SessionId){throw 'Full native Codex SessionId required'}
   $ChangeJson=@{action='MCP_TOOLS';threadId=$SessionId;statusOnly=$true}|ConvertTo-Json -Compress
   $owner=Invoke-Control 'STATUS' $ExpectedInstance;Invoke-Control 'CONVERSATION_COMMAND' $owner.instanceId $RequestId
  }
  'SendConversationFallback' {
   if(!$PSBoundParameters.ContainsKey('RequestId')){throw 'FALLBACK_ORIGINAL_REQUEST_ID_REQUIRED'}
   if(!$ChangeJson){throw 'FALLBACK_INPUT_REQUIRED_USE_DELIVERY_HELP'}
   $payload=ConvertFrom-Json -InputObject $ChangeJson -AsHashtable;$payload.action='SEND_FALLBACK';$ChangeJson=$payload|ConvertTo-Json -Depth 8 -Compress
   $owner=Invoke-Control 'STATUS' $ExpectedInstance;$null=Exact-Owner $owner (Exact-Executable);Invoke-Control 'CONVERSATION_COMMAND' $owner.instanceId $RequestId
  }
  'NotifyManager' {if(!$PSBoundParameters.ContainsKey('RequestId') -or !$ChangeJson){throw 'CLAUDE_NOTICE_ORIGINAL_REQUEST_REQUIRED'};$payload=ConvertFrom-Json -InputObject $ChangeJson -AsHashtable;$payload.action='NOTIFY_MANAGER';$ChangeJson=$payload|ConvertTo-Json -Depth 6 -Compress;$owner=Invoke-Control 'STATUS' $ExpectedInstance;$null=Exact-Owner $owner (Exact-Executable);Invoke-Control 'CONVERSATION_COMMAND' $owner.instanceId $RequestId}
  'DeliveryNoticeReceipt' {if(!$ChangeJson){throw 'CLAUDE_NOTICE_ID_REQUIRED'};$payload=ConvertFrom-Json -InputObject $ChangeJson -AsHashtable;$payload.action='NOTICE_RECEIPT';$ChangeJson=$payload|ConvertTo-Json -Compress;$owner=Invoke-Control 'STATUS' $ExpectedInstance;Invoke-Control 'CONVERSATION_COMMAND' $owner.instanceId $RequestId}
  'RespondConversationQuestion' {if(!$ChangeJson){throw 'QUESTION_INPUT_REQUIRED'};$payload=ConvertFrom-Json -InputObject $ChangeJson -AsHashtable;$payload.action='RESPOND_QUESTION';$ChangeJson=$payload|ConvertTo-Json -Depth 10 -Compress;$owner=Invoke-Control 'STATUS' $ExpectedInstance;$null=Exact-Owner $owner (Exact-Executable);Invoke-Control 'CONVERSATION_COMMAND' $owner.instanceId $RequestId}
  'CloseConversationQuestion' {if(!$ChangeJson){throw 'QUESTION_INPUT_REQUIRED'};$payload=ConvertFrom-Json -InputObject $ChangeJson -AsHashtable;$payload.action='CLOSE_QUESTION';$ChangeJson=$payload|ConvertTo-Json -Depth 8 -Compress;$owner=Invoke-Control 'STATUS' $ExpectedInstance;$null=Exact-Owner $owner (Exact-Executable);Invoke-Control 'CONVERSATION_COMMAND' $owner.instanceId $RequestId}
  'SendConversation' {
   if(!$PSBoundParameters.ContainsKey('RequestId')){throw 'REPLY_ORIGINAL_REQUEST_ID_REQUIRED'}
   if(!$ChangeJson){throw 'Exact threadId/generation/mode/text required'}
   $payload=ConvertFrom-Json -InputObject $ChangeJson -AsHashtable;$payload.action='SEND';$ChangeJson=$payload|ConvertTo-Json -Depth 8 -Compress
   $owner=Invoke-Control 'STATUS' $ExpectedInstance;$null=Exact-Owner $owner (Exact-Executable);Invoke-Control 'CONVERSATION_COMMAND' $owner.instanceId $RequestId
  }
  'ReadTurnOutcomes' {if(!$ChangeJson){throw 'Captured previousTurns required'};$statusInput=ConvertFrom-Json -InputObject $ChangeJson -AsHashtable;$statusInput.action='TURN_OUTCOMES';$ChangeJson=$statusInput|ConvertTo-Json -Depth 6 -Compress;$owner=Invoke-Control 'STATUS' $ExpectedInstance;Invoke-Control 'CONVERSATION_COMMAND' $owner.instanceId $RequestId}
  'WatchStatus' {$statusInput=if($ChangeJson){ConvertFrom-Json -InputObject $ChangeJson -AsHashtable}else{@{}};$statusInput.action='WATCH_STATUS';$ChangeJson=$statusInput|ConvertTo-Json -Depth 6 -Compress;$owner=Invoke-Control 'STATUS' $ExpectedInstance;Invoke-Control 'CONVERSATION_COMMAND' $owner.instanceId $RequestId}
  'ReadMessageReceipt' {
   if(!$ChangeJson){throw 'Exact threadId/replyId required'}
   $payload=ConvertFrom-Json -InputObject $ChangeJson -AsHashtable;$payload.action='RECEIPT';$ChangeJson=$payload|ConvertTo-Json -Compress
   $owner=Invoke-Control 'STATUS' $ExpectedInstance;Invoke-Control 'CONVERSATION_COMMAND' $owner.instanceId $RequestId
  }
  'ContinueConversation' {
   if(!$SessionId){throw 'CONVERSATION_COMMAND_NATIVE_ID_REQUIRED'}
   $owner=Invoke-Control 'STATUS' $ExpectedInstance;$null=Exact-Owner $owner (Exact-Executable)
   if($SessionId.StartsWith('antigravity:')){
    # ACP has no native turn ID; a managed: snapshot is never a send anchor.
    $ChangeJson=@{action='READ';threadId=$SessionId;compact=$true}|ConvertTo-Json -Compress
    $view=Invoke-Control 'CONVERSATION_COMMAND' $owner.instanceId
    if($ExpectedGeneration -gt 0 -and $ExpectedGeneration -ne $view.watch.generation){throw 'REPLY_TARGET_CHANGED_REFRESH'}
    if($view.externalBusy -or $view.ownedTurnId){@{state='ALREADY_RUNNING';threadId=$SessionId;nativeSendPerformed=$false};break}
    $queue=@($view.replies|Where-Object status -eq 'QUEUED').Count -gt 0
    $ChangeJson=@{action='SEND';threadId=$SessionId;generation=$view.watch.generation;expectedTurnId=$null;mode=$(if($queue){'QUEUE'}else{'SEND'});queueRequested=$queue;text='继续';options=@{}}|ConvertTo-Json -Depth 5 -Compress
   }else{
    $payload=@{action='CONTINUE';threadId=$SessionId};if($ExpectedGeneration -gt 0){$payload.generation=$ExpectedGeneration};$ChangeJson=$payload|ConvertTo-Json -Compress
   }
   Invoke-Control 'CONVERSATION_COMMAND' $owner.instanceId $RequestId
  }

  'CancelQueuedReply' {if(!$ChangeJson){throw 'Exact threadId/generation/replyId/expectedHash required'};$payload=ConvertFrom-Json -InputObject $ChangeJson -AsHashtable;$payload.action='CANCEL_QUEUED';$ChangeJson=$payload|ConvertTo-Json -Compress;$owner=Invoke-Control 'STATUS' $ExpectedInstance;$null=Exact-Owner $owner (Exact-Executable);Invoke-Control 'CONVERSATION_COMMAND' $owner.instanceId $RequestId}
  'AcknowledgeUnknownReply' {
   if($ChangeJson){
    $payload=ConvertFrom-Json -InputObject $ChangeJson -AsHashtable
    if(!$payload.threadId){throw 'CONVERSATION_COMMAND_NATIVE_ID_REQUIRED'}
    if(!$payload.ContainsKey('confirmed')){$payload.confirmed=$true}
   }else{
    if(!$SessionId){throw 'CONVERSATION_COMMAND_NATIVE_ID_REQUIRED'}
    $payload=@{threadId=$SessionId;confirmed=$true}
   }
   $payload.action='ACKNOWLEDGE_UNKNOWN'
   $ChangeJson=$payload|ConvertTo-Json -Compress
   $owner=Invoke-Control 'STATUS' $ExpectedInstance;$null=Exact-Owner $owner (Exact-Executable)
   Invoke-Control 'CONVERSATION_COMMAND' $owner.instanceId $RequestId
  }
  'AcknowledgeRestartUnknowns' {
   $ChangeJson=(@{action='ACKNOWLEDGE_RESTART_UNKNOWNS';confirmed=$true}|ConvertTo-Json -Compress)
   $owner=Invoke-Control 'STATUS' $ExpectedInstance;$null=Exact-Owner $owner (Exact-Executable)
   Invoke-Control 'CONVERSATION_COMMAND' $owner.instanceId $RequestId
  }
  'ArchiveConversation' {
   if($ChangeJson){
    $payload=ConvertFrom-Json -InputObject $ChangeJson -AsHashtable
    if($payload.threadId -and !$payload.threadIds){$payload.threadIds=@($payload.threadId);$payload.Remove('threadId')}
    if(!$payload.threadIds){throw 'ARCHIVE_THREAD_IDS_REQUIRED'}
   }else{
    if(!$SessionId){throw 'ARCHIVE_THREAD_IDS_REQUIRED'}
    $payload=@{threadIds=@($SessionId)}
   }
   $payload.action='ARCHIVE'
   $ChangeJson=$payload|ConvertTo-Json -Compress
   $owner=Invoke-Control 'STATUS' $ExpectedInstance;$null=Exact-Owner $owner (Exact-Executable)
   Invoke-Control 'CONVERSATION_COMMAND' $owner.instanceId $RequestId
  }
  'UnarchiveConversation' {
   if($ChangeJson){
    $payload=ConvertFrom-Json -InputObject $ChangeJson -AsHashtable
    if($payload.threadId -and !$payload.threadIds){$payload.threadIds=@($payload.threadId);$payload.Remove('threadId')}
    if(!$payload.threadIds){throw 'UNARCHIVE_THREAD_IDS_REQUIRED'}
   }else{
    if(!$SessionId){throw 'UNARCHIVE_THREAD_IDS_REQUIRED'}
    $payload=@{threadIds=@($SessionId)}
   }
   $payload.action='UNARCHIVE'
   $ChangeJson=$payload|ConvertTo-Json -Compress
   $owner=Invoke-Control 'STATUS' $ExpectedInstance;$null=Exact-Owner $owner (Exact-Executable)
   Invoke-Control 'CONVERSATION_COMMAND' $owner.instanceId $RequestId
  }
  'ListArchivedConversations' {
   $ChangeJson=(@{action='LIST_ARCHIVED'}|ConvertTo-Json -Compress)
   $owner=Invoke-Control 'STATUS' $ExpectedInstance;$null=Exact-Owner $owner (Exact-Executable)
   Invoke-Control 'CONVERSATION_COMMAND' $owner.instanceId $RequestId
  }
  'UnloadIdleAntigravitySessions' {
   $payload=@{action='UNLOAD_IDLE_ANTIGRAVITY';idleMinutes=$IdleMinutes}
   $ChangeJson=$payload|ConvertTo-Json -Compress
   $owner=Invoke-Control 'STATUS' $ExpectedInstance;$null=Exact-Owner $owner (Exact-Executable)
   Invoke-Control 'CONVERSATION_COMMAND' $owner.instanceId $RequestId
  }
  'UpdateReadiness' {Invoke-Control 'UPDATE_READINESS' $ExpectedInstance $RequestId}
  'ResumeInterruptedQueue' {$owner=Invoke-Control 'STATUS' $ExpectedInstance;$null=Exact-Owner $owner (Exact-Executable);Invoke-Control 'RESUME_INTERRUPTED_QUEUE' $owner.instanceId $RequestId}
  'Capabilities' {Invoke-Control 'CAPABILITIES' $ExpectedInstance $RequestId}
  'Diagnostics' {Invoke-Control 'DIAGNOSTICS' $ExpectedInstance $RequestId}
  'AntigravityPermissions' {Invoke-Control 'ANTIGRAVITY_PERMISSIONS' $ExpectedInstance $RequestId}
  'RefreshClaudePlugin' {$owner=Invoke-Control 'STATUS' $ExpectedInstance;$null=Exact-Owner $owner (Exact-Executable);Invoke-Control 'REFRESH_CLAUDE_PLUGIN' $owner.instanceId $RequestId}
  'ClaudeManagerWake' {Invoke-Control 'CLAUDE_MANAGER_WAKE' $ExpectedInstance}
  'SetClaudeManagerWake' {if(!$PSBoundParameters.ContainsKey('ClaudeWakeEnabled')){throw 'CLAUDE_WAKE_SETTING_REQUIRED'};$owner=Invoke-Control 'STATUS' $ExpectedInstance;$null=Exact-Owner $owner (Exact-Executable);Invoke-Control 'SET_CLAUDE_MANAGER_WAKE' $owner.instanceId $RequestId}
  'SetAntigravityPermissions' {if(!$PSBoundParameters.ContainsKey('PermissionMode')){throw 'ANTIGRAVITY_PERMISSION_SETTING_INVALID'};$owner=Invoke-Control 'STATUS' $ExpectedInstance;$null=Exact-Owner $owner (Exact-Executable);Invoke-Control 'SET_ANTIGRAVITY_PERMISSIONS' $owner.instanceId $RequestId}
  'SetAntigravityQueuedMessages' {if(!$PSBoundParameters.ContainsKey('QueuedMessages')){throw 'ANTIGRAVITY_QUEUED_MESSAGES_INVALID'};$owner=Invoke-Control 'STATUS' $ExpectedInstance;$null=Exact-Owner $owner (Exact-Executable);Invoke-Control 'SET_ANTIGRAVITY_QUEUED_MESSAGES' $owner.instanceId $RequestId}
  'ConversationOptions' {Invoke-Control 'CONVERSATION_OPTIONS' $ExpectedInstance $RequestId}
  'ConversationReceipt' {
   if(!$PSBoundParameters.ContainsKey('RequestId')){throw 'CONVERSATION_CREATION_ORIGINAL_REQUEST_ID_REQUIRED'}
   Invoke-Control 'CONVERSATION_RECEIPT' $ExpectedInstance $RequestId
  }
  'CreateConversation' {
   if(!$CreationInputFile){throw 'CONVERSATION_CREATION_INPUT_FILE_REQUIRED_NOT_STARTED'}
   $creationInput=Get-Content -LiteralPath $CreationInputFile -Raw|ConvertFrom-Json -AsHashtable
   $original=[guid]::Empty
   if(!$creationInput -or ![guid]::TryParse([string]$creationInput.requestId,[ref]$original)){throw 'CONVERSATION_CREATION_ORIGINAL_REQUEST_ID_REQUIRED'}
   if($PSBoundParameters.ContainsKey('RequestId') -and $RequestId -ne $original){throw 'CONVERSATION_CREATION_REQUEST_ID_MISMATCH_NOT_STARTED'}
   $RequestId=$original
   $owner=Invoke-Control 'STATUS' $ExpectedInstance
   $null=Exact-Owner $owner (Exact-Executable)
   Invoke-Control 'CREATE_CONVERSATION' $owner.instanceId $RequestId
  }
  'PublishReviewBoard' {if(!$Folder){throw 'REVIEW_BOARD_ROOT_REQUIRED'};$owner=Invoke-Control 'STATUS' $ExpectedInstance;Invoke-Control 'PUBLISH_REVIEW_BOARD' $owner.instanceId $RequestId}
  'PublishBoard' {if(!$Folder){throw 'PUBLISHED_BOARD_FOLDER_REQUIRED'};$owner=Invoke-Control 'STATUS' $ExpectedInstance;Invoke-Control 'PUBLISH_BOARD' $owner.instanceId $RequestId}
  'RegisterCodexNotices' {if(!$NoticeBindingFile){throw 'CLAUDE_NOTICE_BINDING_REQUIRED'};$owner=Invoke-Control 'STATUS' $ExpectedInstance;Invoke-Control 'REGISTER_CODEX_NOTICES' $owner.instanceId $RequestId}
  'PatrolConfigure' {if(!$ChangeJson){throw 'PATROL_REQUEST_INVALID'};$owner=Invoke-Control 'STATUS' $ExpectedInstance;$null=Exact-Owner $owner (Exact-Executable);Invoke-Control 'PATROL_CHANGE' $owner.instanceId $RequestId}
  'ChainAutosyncStatus' {Invoke-Control 'CHAIN_AUTOSYNC_STATUS' $ExpectedInstance $RequestId}
  'ChainAutosyncConfigure' {if(!$ChangeJson){throw 'CHAIN_CONFIG_REQUIRED'};$owner=Invoke-Control 'STATUS' $ExpectedInstance;$null=Exact-Owner $owner (Exact-Executable);Invoke-Control 'CHAIN_AUTOSYNC_CONFIGURE' $owner.instanceId $RequestId}
  'ProductionMonitorStatus' {Invoke-Control 'PRODUCTION_MONITOR_STATUS' $ExpectedInstance $RequestId}
  'ProductionMonitorConfigure' {if(!$ChangeJson){throw 'PRODUCTION_MONITOR_CONFIG_REQUIRED'};$owner=Invoke-Control 'STATUS' $ExpectedInstance;$null=Exact-Owner $owner (Exact-Executable);Invoke-Control 'PRODUCTION_MONITOR_CONFIGURE' $owner.instanceId $RequestId}
  'PatrolStatus' {Invoke-Control 'PATROL_STATUS' $ExpectedInstance $RequestId}
  'PatrolEnable' {$owner=Invoke-Control 'STATUS' $ExpectedInstance;$null=Exact-Owner $owner (Exact-Executable);Invoke-Control 'PATROL_ENABLE' $owner.instanceId $RequestId}
  'PatrolDisable' {$owner=Invoke-Control 'STATUS' $ExpectedInstance;$null=Exact-Owner $owner (Exact-Executable);Invoke-Control 'PATROL_DISABLE' $owner.instanceId $RequestId}
  'ListManagementZones' {Invoke-Control 'LIST_MANAGEMENT_ZONES' $ExpectedInstance $RequestId}
  'SetMemberNotifications' {
   if(!$ZoneId -or !$MemberThreadId -or $ExpectedRevision -lt 1 -or $ExpectedGeneration -lt 1 -or (!$PSBoundParameters.ContainsKey('SubscriptionReportingMode') -and !$PSBoundParameters.ContainsKey('AutoContinue') -and !$PSBoundParameters.ContainsKey('AutoContinueReview'))){throw 'MANAGEMENT_REQUEST_INVALID'}
   $memberChange=@{requestId=$RequestId.ToString();action='MEMBER_REPORTING';zoneId=$ZoneId;revision=$ExpectedRevision;threadId=$MemberThreadId;generation=$ExpectedGeneration}
   if($PSBoundParameters.ContainsKey('SubscriptionReportingMode')){$memberChange.reportMode=$SubscriptionReportingMode}
   if($PSBoundParameters.ContainsKey('AutoContinue')){$memberChange.autoContinue=($AutoContinue -eq 'ON')}
   if($PSBoundParameters.ContainsKey('AutoContinueReview')){$memberChange.autoContinueReview=($AutoContinueReview -eq 'ON')}
   $ChangeJson=$memberChange|ConvertTo-Json -Compress
   $owner=Invoke-Control 'STATUS' $ExpectedInstance
   $null=Exact-Owner $owner (Exact-Executable)
   Invoke-Control 'CHANGE_MANAGEMENT_ZONE' $owner.instanceId $RequestId
  }
  'ChangeManagementZone' {
   if(!$ChangeJson){throw 'MANAGEMENT_REQUEST_INVALID'}
   $owner=Invoke-Control 'STATUS' $ExpectedInstance
   $null=Exact-Owner $owner (Exact-Executable)
   Invoke-Control 'CHANGE_MANAGEMENT_ZONE' $owner.instanceId $RequestId
  }
  'ReadManagementZone' {
   if(!$ZoneId){throw 'MANAGEMENT_ZONE_NOT_FOUND'}
   Invoke-Control 'READ_MANAGEMENT_ZONE' $ExpectedInstance $RequestId
  }
  'ReplaceZoneManager' {
   if(!$ZoneId -or !$SessionId -or $ExpectedRevision -lt 1){throw 'MANAGEMENT_REQUEST_INVALID'}
   $owner=Invoke-Control 'STATUS' $ExpectedInstance
   $null=Exact-Owner $owner (Exact-Executable)
   Invoke-Control 'REPLACE_ZONE_MANAGER' $owner.instanceId $RequestId
  }
  'AddZoneExecutors' {
   if(!$ZoneId -or !$ExecutorsJson -or $ExpectedRevision -lt 1){throw 'MANAGEMENT_REQUEST_INVALID'}
   $owner=Invoke-Control 'STATUS' $ExpectedInstance
   $null=Exact-Owner $owner (Exact-Executable)
   Invoke-Control 'ADD_ZONE_EXECUTORS' $owner.instanceId $RequestId
  }
  'Start' {Start-Host (Exact-Executable)}
  'Stop' {Stop-Host (Exact-Executable)}
  'Restart' {$path=Exact-Executable;$null=Stop-Host $path;Start-Host $path}
 }
 $result | ConvertTo-Json -Depth 30 -Compress
} catch {
 $code=$_.Exception.Message
 if($code -notmatch '^(APP_|PUBLISHED_BOARD_|MANAGEMENT_|CONVERSATION_CREATION_|CONVERSATION_COMMAND_|ANTIGRAVITY_|PATROL_|REPLY_|FALLBACK_|WATCH_|QUEUE_RESUME_|CODEX_|AUTO_CONTINUE_|QUESTION_|CLAUDE_)[A-Z_]+$'){$code='APP_CONTROL_UNREACHABLE'}
 @{errorCode=$code;state='UNCONFIRMED';automaticWriteRetry=$false;requestId=$RequestId.ToString();requiredNextAction='REPORT_BLOCKED_AND_RECONCILE_ORIGINAL_REQUEST_NO_RESEND'} | ConvertTo-Json -Compress
 exit 1
}
