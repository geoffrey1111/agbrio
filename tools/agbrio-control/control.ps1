[CmdletBinding()]
param(
 [ValidateSet('DeliveryHelp','WatchStatus','ReadTurnOutcomes','StallStatus','SetStallExemption','HandoffCheck','TeamFolderCheck','NotifyManager','DeliveryNoticeReceipt','RespondConversationQuestion','CloseConversationQuestion','RefreshCodexMcpTools','CodexMcpToolsStatus','SendConversationFallback','ReadConversation','SendConversation','ReadMessageReceipt','ContinueConversation','ReadCodexGoal','ResumeCodexGoal','ReplaceCodexGoal','ReadCodexGoalReceipt','CancelQueuedReply','AcknowledgeUnknownReply','AcknowledgeRestartUnknowns','ArchiveConversation','UnarchiveConversation','ListArchivedConversations','UnloadIdleAntigravitySessions','ChainAutosyncStatus','ChainAutosyncConfigure','Status','UpdateReadiness','ResumeInterruptedQueue','Capabilities','Diagnostics','Start','Stop','Restart','PublishBoard','PublishReviewBoard','RegisterCodexNotices','ReadManagementZone','ReplaceZoneManager','AddZoneExecutors','ListManagementZones','ChangeManagementZone','SetMemberNotifications','ConversationOptions','CreateConversation','ConversationReceipt','AntigravityPermissions','SetAntigravityPermissions','SetAntigravityQueuedMessages','ReadOwnerOperationReceipt','ProductionMonitorStatus','ProductionMonitorConfigure','PatrolStatus','PatrolEnable','PatrolDisable','PatrolConfigure','ClaudeManagerWake','SetClaudeManagerWake','RefreshClaudePlugin','CheckClaudePlugin','ConnectClaudePlugin','SetClaudePluginAutoRenew')][string]$Command='Status',
 [int]$ReviewPort=47816,
 [string]$Title='互动审批看板',
 [string]$NoticeBindingFile='',
 [string]$ZoneId='',
 [ValidatePattern('^(CLAUDE_CODE|CODEX|ANTIGRAVITY|OPENCODE|GEMINI|COPILOT|QWEN|KIMI|CODEBUDDY|GROK|CURSOR|GOOSE|KIRO|HERMES|DROID|CLINE|KILO|JUNIE|DEVIN|MUSE|VIBE|AUGGIE|QODER|MINIMAX|OPENCLAW|DUO|BOB|POOLSIDE|COMMANDCODE|STAKPAK|AUTOHAND|DIMCODE|DIRAC|KIMCHI|ADDED_[A-Z0-9_]{1,32})$')][string]$Provider='CLAUDE_CODE',
 [string]$SessionId='',
 [string]$GoalObjective='',
 [string]$ExpectedGoalFingerprint='',
 [long]$ExpectedRevision=0,
 [string]$ExecutorsJson='',
 [string]$ChangeJson='',
 [string]$ChangeJsonFile='',
 [switch]$Compact,
 [switch]$Brief,
 [string]$MemberThreadId='',
 [long]$ExpectedGeneration=0,
 [ValidateSet('ON','OFF')][string]$AutoContinue,
 [ValidateSet('ON','OFF')][string]$AutoContinueReview,
 [ValidateSet('OFF','IMPORTANT','ALL')][string]$SubscriptionReportingMode='ALL',
 [ValidateSet('ASK','FULL_ACCESS')][string]$PermissionMode='ASK',
 [ValidateSet('queue','send-immediately')][string]$QueuedMessages='queue',
 [ValidateSet('ON','OFF')][string]$AutoRenew,
 [bool]$ClaudeWakeEnabled=$false,
 [string]$CreationInputFile='',
 [string]$PatrolConfigFile='',
 [string]$Folder='',
 [int]$IdleMinutes=0,
 [string]$Until='',
 [int]$Minutes=0,
 [int]$MaxCompactions=0,
 [string]$Reason='',
 [switch]$Clear,
 [string]$Executable=(Join-Path $PSScriptRoot '..\ai-work-router.exe'),
 [string]$ExpectedInstance='',
 [guid]$RequestId=[guid]::NewGuid()
)
$ErrorActionPreference='Stop'
$OutputEncoding=[Text.UTF8Encoding]::new($false)
[Console]::OutputEncoding=$OutputEncoding
[Console]::InputEncoding=$OutputEncoding
if($Command -eq 'DeliveryHelp'){
 @{schemaVersion=1;message='本地发送与问题卡操作';command='SendConversationFallback';cliPath=$PSCommandPath;requestId='Save one stable GUID before calling';input=@{threadId='<full native ID>';text='<authorized message>';queueRequested=$false;priorMcp=@{phase='READ_ONLY_FAILED';prepareAttempts=0;executeAttempts=0;actionId=$null}};usage='pwsh -NoProfile -File <cliPath> -Command SendConversationFallback -ChangeJsonFile <utf8.json> -RequestId <stable-guid>';authority='AUTHORIZED_LOCAL_SHELL_ONLY_NOT_REMOTE_MCP';forbidden='Any MCP prepare/execute attempt or actionId: reconcile original receipt instead';failure='Report BLOCKED with errorCode and replyId; do not silently finish at NOT_SENT';encoding='UTF-8 without BOM';directSend='SendConversation mode SEND: omitted/null expectedTurnId selects freshly read idle turn (rc.226+); explicit stale ID rejected; busy requires explicit QUEUE or STEER';fallbackModes='queueRequested false uses Claude AUTO (idle SEND, busy STEER); true explicitly queues';acknowledgeUnknown='Primary local owner unlock: AcknowledgeUnknownReply -SessionId <full-native-id> (or -ChangeJson {threadId,replyId?,confirmed:true}) marks UNKNOWN receipts ACKNOWLEDGED without resending and preserves QUEUED messages for dispatch';questions='RespondConversationQuestion {threadId,requestId,revision,answers:<exact-id map>}; CloseConversationQuestion {threadId,generation,requestId,revision} locally dismisses only isBlocking:false, never answers';noticeFallback='NotifyManager {threadId,generation,turnId,managerId,blocked:false} -RequestId <stable-guid> uses the existing local TASK subscription/plugin, metadata only; DeliveryNoticeReceipt {noticeId} distinguishes accepted vs native DELIVERED; ReadConversation works offline';network='Does not call ChatGPT MCP gateway or restart any provider'}|ConvertTo-Json -Depth 6
 return
}

if($ChangeJsonFile){if($ChangeJson){throw 'Choose ChangeJson or ChangeJsonFile'};$ChangeJson=Get-Content -LiteralPath $ChangeJsonFile -Raw -Encoding utf8}
$sid=[Security.Principal.WindowsIdentity]::GetCurrent().User.Value
$hash=[Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($sid))).ToLowerInvariant()
$pipeName='agbrio-control-v1-'+$hash
$script:readRetryUsed=$false
function Invoke-ControlOnce([string]$Operation,[string]$Expected='',[guid]$Identity=[guid]::NewGuid()) {
 $pipe=[IO.Pipes.NamedPipeClientStream]::new('.', $pipeName, [IO.Pipes.PipeDirection]::InOut,[IO.Pipes.PipeOptions]::Asynchronous,[Security.Principal.TokenImpersonationLevel]::Identification)
 try {
  # The Host answers one exchange at a time. While others are being served, wait for a turn:
  # nothing has been sent yet, so waiting repeats nothing. No pipe at all means no Host.
  try {$pipe.Connect(2000)}
  catch [TimeoutException] {
   if(![IO.Directory]::GetFiles('\\.\pipe\',$pipeName).Count){throw}
   try {$pipe.Connect(18000)} catch [TimeoutException] {throw 'APP_CONTROL_BUSY_NOT_SENT'}
  }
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
  if($Operation -eq 'SET_CLAUDE_PLUGIN_AUTO_RENEW'){$payload.claudeAutoRenew=($AutoRenew -eq 'ON')}
  if($Operation -eq 'SET_CLAUDE_MANAGER_WAKE'){$payload.claudeWakeEnabled=$ClaudeWakeEnabled}
  if($Operation -eq 'SET_ANTIGRAVITY_PERMISSIONS'){$payload.permissionMode=$PermissionMode}
  if($Operation -eq 'SET_ANTIGRAVITY_QUEUED_MESSAGES'){$payload.queuedMessages=$QueuedMessages}
  if($Operation -eq 'CONVERSATION_COMMAND'){$payload.conversationCommand=ConvertFrom-Json -InputObject $ChangeJson -AsHashtable}
  if($Operation -eq 'RESUME_INTERRUPTED_QUEUE'){$payload.queueResume=ConvertFrom-Json -InputObject $ChangeJson -AsHashtable}
  if($Operation -eq 'CHAIN_AUTOSYNC_CONFIGURE'){$payload.chainAutosync=ConvertFrom-Json -InputObject $ChangeJson -AsHashtable}
  if($Operation -eq 'OWNER_OPERATION_RECEIPT'){$payload.conversationCommand=ConvertFrom-Json -InputObject $ChangeJson -AsHashtable}
  if($Operation -eq 'PRODUCTION_MONITOR_CONFIGURE'){$payload.productionMonitor=ConvertFrom-Json -InputObject $ChangeJson -AsHashtable}
  if($Operation -eq 'PATROL_CHANGE'){$change=ConvertFrom-Json -InputObject $ChangeJson -AsHashtable -NoEnumerate;if(!$change){throw 'PATROL_REQUEST_INVALID'};if($change.Contains('requestId') -and $change.requestId -ne $Identity.ToString()){throw 'PATROL_REQUEST_INVALID'};$change.requestId=$Identity.ToString();$payload.patrolChange=$change}
  if($Operation -eq 'PATROL_ENABLE' -and $PatrolConfigFile){$payload.patrolConfig=Get-Content -LiteralPath $PatrolConfigFile -Raw|ConvertFrom-Json}
  if($Operation -eq 'CREATE_CONVERSATION'){$payload.creationInput=$creationInput}
  $bytes=[Text.Encoding]::UTF8.GetBytes(($payload | ConvertTo-Json -Depth 8 -Compress)+"`n")
  $write=$pipe.WriteAsync($bytes,0,$bytes.Length);if(!$write.Wait(3000)){throw 'APP_CONTROL_WRITE_UNCONFIRMED'};[void]$write.GetAwaiter().GetResult()
  $buffer=[byte[]]::new(8192);$output=[IO.MemoryStream]::new();$deadline=[DateTime]::UtcNow.AddSeconds($(if($Operation -in 'CONVERSATION_OPTIONS','CREATE_CONVERSATION','REFRESH_CLAUDE_PLUGIN','CHECK_CLAUDE_PLUGIN','CONNECT_CLAUDE_PLUGIN','CONVERSATION_COMMAND'){120}else{5}))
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
   if(!$sent.Wait(1000)){throw 'APP_CONTROL_RESPONSE_UNCONFIRMED'};[void]$sent.GetAwaiter().GetResult()
   # Wait for this pipe instance to close before opening another. No command is
   # retried if completion of this exchange is uncertain.
   $closed=$pipe.ReadAsync($buffer,0,1)
   if(!$closed.Wait(1000)){throw 'APP_CONTROL_RESPONSE_UNCONFIRMED'}
   if($closed.GetAwaiter().GetResult() -ne 0){throw 'APP_CONTROL_RESPONSE_INVALID'}
   return $reply.data
  } finally {$output.Dispose()}
 } finally {$pipe.Dispose()}
}
function Invoke-Control([string]$Operation,[string]$Expected='',[guid]$Identity=[guid]::NewGuid()) {
 # Only explicitly read-only exchanges may be repeated, once, with the same
 # identity and expected Host. Never infer safety from a transport error alone.
 $readOnly=$Operation -in 'STATUS','CAPABILITIES','DIAGNOSTICS','READ_MANAGEMENT_ZONE','LIST_MANAGEMENT_ZONES','OWNER_OPERATION_RECEIPT'
 if($Operation -eq 'CONVERSATION_COMMAND'){
  $inputValue=ConvertFrom-Json -InputObject $ChangeJson -AsHashtable
  $readOnly=$inputValue.action -in 'READ','RECEIPT','NOTICE_RECEIPT','WATCH_STATUS','TURN_OUTCOMES','STALL_STATUS','HANDOFF_CHECK','TEAM_FOLDER_CHECK','LIST_ARCHIVED','READ_GOAL','GOAL_RECEIPT'
  if($inputValue.action -eq 'MCP_TOOLS'){$readOnly=$inputValue.statusOnly -eq $true}
 }
 try {return Invoke-ControlOnce $Operation $Expected $Identity}
 catch {
  $cause=$_.Exception
  while($cause.InnerException){$cause=$cause.InnerException}
  $transient=$cause -is [TimeoutException] -or $cause -is [IO.IOException] -or $_.Exception.Message -in 'APP_CONTROL_UNREACHABLE','APP_CONTROL_WRITE_UNCONFIRMED','APP_CONTROL_RESPONSE_UNCONFIRMED','WATCH_STATUS_BUSY_RETRY_READ'
  if(!$readOnly -or !$transient -or $script:readRetryUsed){throw}
  $script:readRetryUsed=$true
  Start-Sleep -Milliseconds 100
  return Invoke-ControlOnce $Operation $Expected $Identity
 }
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
  'ReadConversation' {if(!$SessionId){throw 'Full native SessionId required'};$ChangeJson=@{action='READ';threadId=$SessionId;compact=[bool]$Compact;brief=[bool]$Brief}|ConvertTo-Json -Compress;$owner=Invoke-Control 'STATUS' $ExpectedInstance;Invoke-Control 'CONVERSATION_COMMAND' $owner.instanceId $RequestId}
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
  'ReadCodexGoal' {
   if(!$SessionId){throw 'CONVERSATION_COMMAND_NATIVE_ID_REQUIRED'}
   $owner=Invoke-Control 'STATUS' $ExpectedInstance
   $ChangeJson=@{action='READ_GOAL';threadId=$SessionId}|ConvertTo-Json -Compress
   Invoke-Control 'CONVERSATION_COMMAND' $owner.instanceId
  }
  'ReadCodexGoalReceipt' {
   if(!$SessionId){throw 'CONVERSATION_COMMAND_NATIVE_ID_REQUIRED'}
   $owner=Invoke-Control 'STATUS' $ExpectedInstance
   $ChangeJson=@{action='GOAL_RECEIPT';threadId=$SessionId;goalRequestId="$RequestId"}|ConvertTo-Json -Compress
   Invoke-Control 'CONVERSATION_COMMAND' $owner.instanceId
  }
  'ReplaceCodexGoal' {
   if(!$SessionId -or !$GoalObjective.Trim() -or [Text.Encoding]::UTF8.GetByteCount($GoalObjective.Trim()) -gt 16000 -or $GoalObjective.Contains([char]0)){throw 'GOAL_REPLACE_INPUT_REQUIRED'}
   $goalText=$GoalObjective.Trim()
   $owner=Invoke-Control 'STATUS' $ExpectedInstance;$null=Exact-Owner $owner (Exact-Executable)
   $ChangeJson=@{action='GOAL_RECEIPT';threadId=$SessionId;goalRequestId="$RequestId"}|ConvertTo-Json -Compress
   $prior=Invoke-Control 'CONVERSATION_COMMAND' $owner.instanceId
   if($prior -is [pscustomobject] -and $prior.PSObject.Properties['receipt']){
    $saved=$prior.receipt.result
    if($saved.operation -ne 'REPLACE_GOAL' -or $saved.intent.objective -cne $goalText -or ($ExpectedGeneration -gt 0 -and $saved.intent.target.generation -ne $ExpectedGeneration) -or ($ExpectedGoalFingerprint -and $saved.intent.expectedGoalFingerprint -cne $ExpectedGoalFingerprint)){throw 'GOAL_CONTROL_ARGUMENTS_CHANGED'}
    $prior;break
   }
   $ChangeJson=@{action='READ_GOAL';threadId=$SessionId}|ConvertTo-Json -Compress
   $view=Invoke-Control 'CONVERSATION_COMMAND' $owner.instanceId
   if(!$view.target){throw 'GOAL_REPLACE_HOST_UPDATE_REQUIRED'}
   if($ExpectedGeneration -gt 0 -and $ExpectedGeneration -ne $view.target.generation){throw 'GOAL_TARGET_CHANGED'}
   if($ExpectedGoalFingerprint -and $ExpectedGoalFingerprint -cne $view.goal.fingerprint){throw 'GOAL_CHANGED_REFRESH'}
   $ChangeJson=@{action='REPLACE_GOAL';threadId=$SessionId;input=@{target=$view.target;expectedGoalFingerprint=$(if($view.goal){$view.goal.fingerprint}else{$null});objective=$goalText}}|ConvertTo-Json -Depth 8 -Compress
   Invoke-Control 'CONVERSATION_COMMAND' $owner.instanceId $RequestId
  }
  'ResumeCodexGoal' {
   if(!$SessionId){throw 'CONVERSATION_COMMAND_NATIVE_ID_REQUIRED'}
   $owner=Invoke-Control 'STATUS' $ExpectedInstance;$null=Exact-Owner $owner (Exact-Executable)
   # Reconcile the original action before reading a newer Goal or making an offer.
   $ChangeJson=@{action='GOAL_RECEIPT';threadId=$SessionId;goalRequestId="$RequestId"}|ConvertTo-Json -Compress
   $prior=Invoke-Control 'CONVERSATION_COMMAND' $owner.instanceId
   if($prior -is [pscustomobject] -and $prior.PSObject.Properties['receipt']){$prior;break}
   $ChangeJson=@{action='READ_GOAL';threadId=$SessionId}|ConvertTo-Json -Compress
   $view=Invoke-Control 'CONVERSATION_COMMAND' $owner.instanceId
   if(!$view.goal){throw 'GOAL_NO_LONGER_EXISTS'}
   if($ExpectedGeneration -gt 0 -and $ExpectedGeneration -ne $view.goalControls.target.generation){throw 'GOAL_TARGET_CHANGED'}
   if($ExpectedGoalFingerprint -and $ExpectedGoalFingerprint -cne $view.goal.fingerprint){throw 'GOAL_CHANGED_REFRESH'}
   # A stopped Goal may be left over from older work, so it is shown first and resumed only by its fingerprint.
   if(!$ExpectedGoalFingerprint -and $view.goal.status -ne 'active'){
    @{state='GOAL_CONFIRM_REQUIRED';threadId=$SessionId;goal=$view.goal;nativeWritePerformed=$false;requiredNextAction='Read goal.objective, createdAt and updatedAt. If it is still the current task, run ResumeCodexGoal again with -ExpectedGoalFingerprint <goal.fingerprint> and the same RequestId. If it is old work, leave it paused and use ContinueConversation or a normal message.'};break
   }
   $ChangeJson=@{action='RESUME_GOAL';threadId=$SessionId;input=@{target=$view.goalControls.target;expectedGoalFingerprint=$view.goal.fingerprint}}|ConvertTo-Json -Depth 8 -Compress
   Invoke-Control 'CONVERSATION_COMMAND' $owner.instanceId $RequestId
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
  'ResumeInterruptedQueue' {
   if(!$ChangeJson){throw 'QUEUE_RESUME_INPUT_REQUIRED: ChangeJson/ChangeJsonFile must contain threadId,generation,turnId,replyId,payloadHash from the original QUEUED receipt'}
   try {$resume=ConvertFrom-Json -InputObject $ChangeJson -AsHashtable}catch{throw 'QUEUE_RESUME_INPUT_INVALID: ChangeJson must be a JSON object'}
   if($resume -isnot [System.Collections.IDictionary] -or $resume.Count -ne 5 -or !($resume.Keys -contains 'threadId') -or !($resume.Keys -contains 'generation') -or !($resume.Keys -contains 'turnId') -or !($resume.Keys -contains 'replyId') -or !($resume.Keys -contains 'payloadHash')){throw 'QUEUE_RESUME_INPUT_INVALID: required exact keys threadId,generation,turnId,replyId,payloadHash'}
   $parsedThread=[guid]::Empty;$parsedReply=[guid]::Empty
   if(![guid]::TryParse([string]$resume.threadId,[ref]$parsedThread) -or ![guid]::TryParse([string]$resume.replyId,[ref]$parsedReply) -or $resume.generation -isnot [long] -and $resume.generation -isnot [int] -or $resume.generation -lt 1 -or [string]::IsNullOrWhiteSpace([string]$resume.turnId) -or [string]$resume.payloadHash -notmatch '^[a-fA-F0-9]{64}$'){throw 'QUEUE_RESUME_INPUT_INVALID: use original full Codex threadId, integer generation, terminal turnId, original replyId and payloadHash'}
   $owner=Invoke-Control 'STATUS' $ExpectedInstance;$null=Exact-Owner $owner (Exact-Executable);Invoke-Control 'RESUME_INTERRUPTED_QUEUE' $owner.instanceId $RequestId
  }
  'Capabilities' {Invoke-Control 'CAPABILITIES' $ExpectedInstance $RequestId}
  'Diagnostics' {Invoke-Control 'DIAGNOSTICS' $ExpectedInstance $RequestId}
  'AntigravityPermissions' {Invoke-Control 'ANTIGRAVITY_PERMISSIONS' $ExpectedInstance $RequestId}
  'CheckClaudePlugin' {
   $owner=Invoke-Control 'STATUS' $ExpectedInstance
   $null=Exact-Owner $owner (Exact-Executable)
   Invoke-Control 'CHECK_CLAUDE_PLUGIN' $owner.instanceId $RequestId
  }
  'ConnectClaudePlugin' {
   $owner=Invoke-Control 'STATUS' $ExpectedInstance
   $null=Exact-Owner $owner (Exact-Executable)
   Invoke-Control 'CONNECT_CLAUDE_PLUGIN' $owner.instanceId $RequestId
  }
  'SetClaudePluginAutoRenew' {
   if(!$AutoRenew){throw 'CLAUDE_RENEW_SETTING_REQUIRED'}
   $owner=Invoke-Control 'STATUS' $ExpectedInstance
   $null=Exact-Owner $owner (Exact-Executable)
   Invoke-Control 'SET_CLAUDE_PLUGIN_AUTO_RENEW' $owner.instanceId $RequestId
  }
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
  'ReadOwnerOperationReceipt' {
   $owner=Invoke-Control 'STATUS' $ExpectedInstance
   $null=Exact-Owner $owner (Exact-Executable)
   $ChangeJson=@{requestId=$RequestId.ToString()}|ConvertTo-Json -Compress
   Invoke-Control 'OWNER_OPERATION_RECEIPT' $owner.instanceId ([guid]::NewGuid())
  }
  'ProductionMonitorStatus' {Invoke-Control 'PRODUCTION_MONITOR_STATUS' $ExpectedInstance $RequestId}
  'ProductionMonitorConfigure' {if(!$ChangeJson){throw 'PRODUCTION_MONITOR_CONFIG_REQUIRED'};$owner=Invoke-Control 'STATUS' $ExpectedInstance;$null=Exact-Owner $owner (Exact-Executable);Invoke-Control 'PRODUCTION_MONITOR_CONFIGURE' $owner.instanceId $RequestId}
  'PatrolStatus' {Invoke-Control 'PATROL_STATUS' $ExpectedInstance $RequestId}
  'StallStatus' {
   $owner=Invoke-Control 'STATUS' $ExpectedInstance
   $null=Exact-Owner $owner (Exact-Executable)
   $ChangeJson=@{action='STALL_STATUS'}|ConvertTo-Json -Compress
   Invoke-Control 'CONVERSATION_COMMAND' $owner.instanceId $RequestId
  }
  'HandoffCheck' {
   # Without a target it checks the conversation that runs it. An app started inside another inherits
   # that one's variables, so Codex and Antigravity are looked at before Claude Code.
   $payload=@{action='HANDOFF_CHECK'}
   if($ZoneId){$payload.zoneId=$ZoneId}
   else{
    $payload.threadId=if($SessionId){$SessionId}elseif($env:CODEX_THREAD_ID){$env:CODEX_THREAD_ID}elseif($env:ANTIGRAVITY_CONVERSATION_ID){"antigravity:$env:ANTIGRAVITY_CONVERSATION_ID"}elseif($env:CLAUDE_CODE_SESSION_ID){"claude_code:$env:CLAUDE_CODE_SESSION_ID"}else{throw 'HANDOFF_CHECK_SESSION_REQUIRED'}
   }
   if($MaxCompactions -gt 0){$payload.maxCompactions=$MaxCompactions}
   $ChangeJson=$payload|ConvertTo-Json -Compress
   $owner=Invoke-Control 'STATUS' $ExpectedInstance
   $null=Exact-Owner $owner (Exact-Executable)
   Invoke-Control 'CONVERSATION_COMMAND' $owner.instanceId $RequestId
  }
  'TeamFolderCheck' {
   $target=if($Folder){$Folder}else{Join-Path $HOME 'starling-team'}
   if($target -match '^~[\\/]'){$target=Join-Path $HOME $target.Substring(2)}
   $ChangeJson=@{action='TEAM_FOLDER_CHECK';folder=[IO.Path]::GetFullPath($target)}|ConvertTo-Json -Compress
   $owner=Invoke-Control 'STATUS' $ExpectedInstance
   $null=Exact-Owner $owner (Exact-Executable)
   Invoke-Control 'CONVERSATION_COMMAND' $owner.instanceId $RequestId
  }
  'SetStallExemption' {
   if(!$SessionId){throw 'STALL_EXEMPTION_THREAD_REQUIRED'}
   $payload=@{action='SET_STALL_EXEMPTION';threadId=$SessionId;clear=[bool]$Clear}
   if(!$Clear){
    if($Minutes -gt 0){$payload.minutes=$Minutes}
    elseif($Until){$payload.until=$Until}
    else{throw 'STALL_EXEMPTION_UNTIL_OR_MINUTES_REQUIRED'}
    if($Reason){$payload.reason=$Reason}
   }
   $ChangeJson=$payload|ConvertTo-Json -Compress
   $owner=Invoke-Control 'STATUS' $ExpectedInstance
   $null=Exact-Owner $owner (Exact-Executable)
   Invoke-Control 'CONVERSATION_COMMAND' $owner.instanceId $RequestId
  }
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
 if($Command -eq 'CreateConversation' -and $code -eq 'CONVERSATION_CREATION_WATCH_LIMIT_REACHED_NOT_STARTED'){
  @{errorCode=$code;state='REJECTED';nativeWritePerformed=$false;automaticWriteRetry=$false;safeToRetry=$false;requestId=$RequestId.ToString()}|ConvertTo-Json -Compress;exit 1
 }
 if($Command -eq 'ResumeInterruptedQueue' -and $code -match '^(QUEUE_RESUME_INPUT_(?:REQUIRED|INVALID))(?::.*)?$'){
  @{errorCode=$Matches[1];message=$code;state='NOT_SENT';automaticWriteRetry=$false;requestId=$RequestId.ToString();requiredNextAction='CORRECT_LOCAL_INPUT_NO_NATIVE_WRITE_ATTEMPTED'}|ConvertTo-Json -Compress
  exit 1
 }
 if($Command -eq 'ReplaceCodexGoal' -and $code -eq 'GOAL_REPLACE_INPUT_REQUIRED'){@{errorCode=$code;state='NOT_SENT';automaticWriteRetry=$false;requestId=$RequestId.ToString()}|ConvertTo-Json -Compress;exit 1}
 if($code -notmatch '^(GOAL_|APP_|PUBLISHED_BOARD_|MANAGEMENT_|CONVERSATION_CREATION_|CONVERSATION_COMMAND_|ANTIGRAVITY_|PATROL_|PRODUCTION_MONITOR_|REPLY_|FALLBACK_|WATCH_|QUEUE_RESUME_|CODEX_|AUTO_CONTINUE_|QUESTION_|CLAUDE_|STALL_|STALLED_)[A-Z_]+$'){$code='APP_CONTROL_UNREACHABLE'}
 if($code -eq 'APP_CONTROL_BUSY_NOT_SENT'){@{errorCode=$code;state='NOT_SENT';automaticWriteRetry=$false;requestId=$RequestId.ToString();requiredNextAction='HOST_BUSY_NOTHING_SENT_RETRY_SAME_REQUEST_ID_LATER'}|ConvertTo-Json -Compress;exit 1}
 @{errorCode=$code;state='UNCONFIRMED';automaticWriteRetry=$false;requestId=$RequestId.ToString();requiredNextAction='REPORT_BLOCKED_AND_RECONCILE_ORIGINAL_REQUEST_NO_RESEND'} | ConvertTo-Json -Compress
 exit 1
}
