# Real CLI branch, fictional transport only.
$ErrorActionPreference='Stop'
$errors=$null;$tree=[Management.Automation.Language.Parser]::ParseFile((Join-Path $PSScriptRoot '../tools/agbrio-control/control.ps1'),[ref]$null,[ref]$errors);if($errors.Count){throw 'CLI parse failed'}
$switch=$tree.Find({param($n)$n -is [Management.Automation.Language.SwitchStatementAst] -and $n.Condition.Extent.Text -eq '$Command'},$true)
$Command='ResumeInterruptedQueue';$ExpectedInstance='fixture';$RequestId=[guid]::NewGuid();$script:calls=@();$ChangeJson=''
function Exact-Executable{'D:/fixture/Host.exe'};function Exact-Owner{param($o,$e)$o}
function Invoke-Control{param($operation,$instance,$request);$script:calls+=@{operation=$operation;request="$request";json=$ChangeJson};if($operation -eq 'STATUS'){return @{instanceId='fixture'}};return @{state='RELEASED_TO_ORIGINAL_FIFO'}}
function Run-Branch{$c=$switch.Clauses|Where-Object {$_.Item1.Value -eq 'ResumeInterruptedQueue'};. ([scriptblock]::Create("switch('ResumeInterruptedQueue'){ 'ResumeInterruptedQueue' "+$c.Item2.Extent.Text+' }'))}
foreach($bad in @('', '{}','{"threadId":"not-exact"}')){$ChangeJson=$bad;$thrown=$false;try{Run-Branch}catch{$thrown=$true};if(!$thrown -or $script:calls.Count){throw 'Bad resume must fail locally, without any Host call'}}
$expected=@{threadId=[guid]::NewGuid().ToString();generation=1;turnId='original-native-turn';replyId=[guid]::NewGuid().ToString();payloadHash=('a'*64)}
$ChangeJson=$expected|ConvertTo-Json -Compress;$value=Run-Branch
if($value.state -ne 'RELEASED_TO_ORIGINAL_FIFO' -or ($script:calls.operation -join ',') -ne 'STATUS,RESUME_INTERRUPTED_QUEUE' -or $script:calls[-1].request -ne "$RequestId"){throw 'Lost resume payload or original request id'}
if(($script:calls[-1].json|ConvertFrom-Json).replyId -ne $expected.replyId){throw 'Resume changed original reply'}
'QUEUE_RESUME_CLI_VALIDATED_ORIGINAL_FIELDS_PASS'

# The real outer catch must preserve local preflight errors, not label them IPC uncertainty.
$outer=$tree.Find({param($n)$n -is [Management.Automation.Language.TryStatementAst] -and $n.Body.Extent.Text.Contains('$result=switch($Command)')},$true)
$catchText=$outer.CatchClauses[0].Body.Extent.Text.Trim();$catchText=$catchText.Substring(1,$catchText.Length-2).Replace('exit 1','return')
function Run-Envelope {try {Run-Branch}catch{. ([scriptblock]::Create($catchText))}}
$script:calls=@();$ChangeJson='';$failure=Run-Envelope|ConvertFrom-Json
if($failure.errorCode -ne 'QUEUE_RESUME_INPUT_REQUIRED' -or $failure.state -ne 'NOT_SENT' -or $script:calls.Count){throw 'Outer catch masked a local preflight error as transport uncertainty'}
'QUEUE_RESUME_REAL_OUTER_CATCH_PRESERVES_LOCAL_NOT_SENT_PASS'

foreach($bad in @('{}','not json')){$ChangeJson=$bad;$failure=Run-Envelope|ConvertFrom-Json;if($failure.errorCode -ne 'QUEUE_RESUME_INPUT_INVALID' -or $failure.state -ne 'NOT_SENT' -or $script:calls.Count){throw 'Invalid local JSON was masked or reached IPC'}}
$ChangeJson=$expected|ConvertTo-Json -Compress
function Invoke-Control{param($operation,$instance,$request);throw 'APP_CONTROL_RESPONSE_UNCONFIRMED'}
$failure=Run-Envelope|ConvertFrom-Json
if($failure.errorCode -ne 'APP_CONTROL_RESPONSE_UNCONFIRMED' -or $failure.state -ne 'UNCONFIRMED' -or $failure.requestId -ne "$RequestId"){throw 'Real transport uncertainty was hidden or original identity changed'}
'QUEUE_RESUME_INVALID_JSON_NOT_SENT_AND_REAL_UNCERTAINTY_RETAINED_PASS'
