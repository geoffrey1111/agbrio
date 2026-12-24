$ErrorActionPreference='Stop'
$tree=[Management.Automation.Language.Parser]::ParseFile((Join-Path $PSScriptRoot '../tools/agbrio-control/control.ps1'),[ref]$null,[ref]$null)
$outer=$tree.Find({param($n)$n -is [Management.Automation.Language.TryStatementAst] -and $n.Body.Extent.Text.Contains('$result=switch($Command)')},$true)
$catchText=$outer.CatchClauses[0].Body.Extent.Text.Trim();$catchText=$catchText.Substring(1,$catchText.Length-2).Replace('exit 1','return')
$Command='CreateConversation';$RequestId=[guid]::NewGuid()
function Envelope($code){try{throw $code}catch{. ([scriptblock]::Create($catchText))}}
$r=Envelope 'CONVERSATION_CREATION_WATCH_LIMIT_REACHED_NOT_STARTED'|ConvertFrom-Json
if($r.state -ne 'REJECTED' -or $r.nativeWritePerformed -ne $false -or $r.requestId -ne "$RequestId" -or $r.automaticWriteRetry -ne $false){throw 'Creation capacity precheck was masked or reclassified as unknown'}
$r=Envelope 'CONVERSATION_CREATION_UNCONFIRMED_CHECK_ORIGINAL_RECEIPT'|ConvertFrom-Json
if($r.state -ne 'UNCONFIRMED'){throw 'An uncertain creation must retain its original uncertainty'}
'CREATION_CAPACITY_PRECHECK_REJECTED_ORIGINAL_UNKNOWN_PRESERVED_PASS'
