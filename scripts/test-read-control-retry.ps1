$ErrorActionPreference='Stop'
$tree=[Management.Automation.Language.Parser]::ParseFile((Join-Path $PSScriptRoot '../tools/agbrio-control/control.ps1'),[ref]$null,[ref]$null)
$fn=$tree.Find({param($n)$n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Invoke-Control'},$true)
. ([scriptblock]::Create($fn.Extent.Text))
function Start-Sleep {param($Milliseconds)}
$identity=[guid]::NewGuid();$script:calls=@();$script:readRetryUsed=$false;$script:code='APP_CONTROL_RESPONSE_UNCONFIRMED'
function Invoke-ControlOnce {param($operation,$expected,$id)
 $script:calls+=,@($operation,$expected,"$id")
 if($script:calls.Count -eq 1){throw $script:code};return 'read-ok'
}
foreach($action in 'READ','WATCH_STATUS','RECEIPT','LIST_ARCHIVED'){
 $script:calls=@();$script:readRetryUsed=$false;$ChangeJson=@{action=$action}|ConvertTo-Json -Compress
 if((Invoke-Control 'CONVERSATION_COMMAND' 'same-host' $identity) -ne 'read-ok' -or $script:calls.Count -ne 2){throw "Read retry missing: $action"}
 foreach($call in $script:calls){if($call[1] -ne 'same-host' -or $call[2] -ne "$identity"){throw 'Original identity or Host changed'}}
}
foreach($action in 'SEND','RESUME_GOAL','REPLACE_GOAL','ARCHIVE','CANCEL_QUEUED'){
 $script:calls=@();$script:readRetryUsed=$false;$ChangeJson=@{action=$action}|ConvertTo-Json -Compress
 try{$null=Invoke-Control 'CONVERSATION_COMMAND' 'same-host' $identity}catch{}
 if($script:calls.Count -ne 1){throw "Write repeated: $action"}
}
$script:calls=@();$script:readRetryUsed=$false;$script:code='REPLY_TARGET_CHANGED_REFRESH';$ChangeJson='{"action":"READ"}'
try{$null=Invoke-Control 'CONVERSATION_COMMAND' 'same-host' $identity}catch{}
if($script:calls.Count -ne 1){throw 'Identity refusal was retried'}
function Invoke-ControlOnce {param($operation,$expected,$id);$script:calls+=,@($operation,$expected,"$id");throw [TimeoutException]::new('fixture timeout')}
$script:calls=@();$script:readRetryUsed=$false;try{$null=Invoke-Control 'STATUS' 'same-host' $identity}catch{}
if($script:calls.Count -ne 2){throw 'Read retry must stop after the second failure'}
function Invoke-ControlOnce {param($operation,$expected,$id);$script:calls+=,@($operation,$expected,"$id");throw [Management.Automation.MethodInvocationException]::new('Connect wrapper',[TimeoutException]::new('fixture timeout'))}
$script:calls=@();$script:readRetryUsed=$false;try{$null=Invoke-Control 'STATUS' 'same-host' $identity}catch{}
if($script:calls.Count -ne 2){throw 'PowerShell method exception must retain its transient inner cause'}
$script:counts=@{};$script:readRetryUsed=$false
function Invoke-ControlOnce {param($operation,$expected,$id);if(!$script:counts[$operation]){$script:counts[$operation]=0};$script:counts[$operation]++;if($script:counts[$operation] -eq 1){throw [TimeoutException]::new('fixture timeout')};return 'ok'}
$null=Invoke-Control 'STATUS' 'same-host' $identity
$ChangeJson='{"action":"READ"}';try{$null=Invoke-Control 'CONVERSATION_COMMAND' 'same-host' $identity}catch{}
if($script:counts['STATUS'] -ne 2 -or $script:counts['CONVERSATION_COMMAND'] -ne 1){throw 'The whole CLI invocation may retry only one read exchange'}
'READ_CONTROL_ONE_RETRY_SAME_ID_WRITES_NEVER_RETRIED_PASS'
