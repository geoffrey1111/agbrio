#Requires -Version 7.2
# Isolated script checks. No application, named pipe or provider is contacted.
$ErrorActionPreference='Stop'
$dir=Join-Path $PSScriptRoot '../tools/agbrio-control'
function Read-ScriptTree([string]$Name){
 $errors=$null
 $tree=[Management.Automation.Language.Parser]::ParseFile((Join-Path $dir $Name),[ref]$null,[ref]$errors)
 if($errors.Count){throw "Parse failure $Name"}
 return $tree
}
$cli=Read-ScriptTree 'control.ps1'
$commands=$cli.ParamBlock.Parameters.Where({$_.Name.VariablePath.UserPath -eq 'Command'})[0].Attributes[0].PositionalArguments.Value
foreach($cmd in 'CheckClaudePlugin','ConnectClaudePlugin','SetClaudePluginAutoRenew'){
 if($cmd -notin $commands){throw "Missing owner CLI command $cmd"}
 $switch=$cli.Find({param($n)$n -is [Management.Automation.Language.SwitchStatementAst] -and $n.Condition.Extent.Text -eq '$Command'},$true)
 $body=$switch.Clauses.Where({$_.Item1.Value -eq $cmd})[0].Item2
 if(!$body){throw "CLI action missing $cmd"}
 $RequestId=[guid]::NewGuid()
 $ExpectedInstance='exact'
 $AutoRenew='ON'
 $script:ops=@()
 function Exact-Executable {'fixture'}
 function Exact-Owner($owner,$exe){if($exe -ne 'fixture' -or $owner.instanceId -ne 'exact'){throw 'Owner mismatch'};$script:ops+='VERIFIED'}
 function Invoke-Control($op,$expected,$id){
  if($expected -ne 'exact'){throw 'Lost instance'}
  $script:ops+=$op
  if($op -eq 'STATUS'){return @{instanceId='exact'}}
  if($id -ne $RequestId){throw 'Lost request identity'}
 }
 & ([scriptblock]::Create($body.Extent.Text.Substring(1,$body.Extent.Text.Length-2)))
 $op=if($cmd -eq 'ConnectClaudePlugin'){'CONNECT_CLAUDE_PLUGIN'}elseif($cmd -eq 'CheckClaudePlugin'){'CHECK_CLAUDE_PLUGIN'}else{'SET_CLAUDE_PLUGIN_AUTO_RENEW'}
 if(($script:ops -join ',') -ne "STATUS,VERIFIED,$op"){throw 'Unexpected writes'}
}
$helper=Read-ScriptTree 'update-local.ps1'
$wrapper=Read-ScriptTree 'local-update-wrapper.ps1.template'
foreach($tree in $helper,$wrapper){
 if('ConnectClaudePlugin' -notin $tree.ParamBlock.Parameters.Name.VariablePath.UserPath){throw 'Missing explicit post-install switch'}
}
$fn=$helper.Find({param($n)$n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Invoke-UpdatedClaudeConnection'},$true)
if(!$fn){throw 'Missing post-install action'}
. ([scriptblock]::Create($fn.Extent.Text))
$script:calls=0
$ready=@{instanceId='new-owner';state='RUNNING'}
$mock={param($instance,$id)
 if($instance -ne 'new-owner' -or !$id){throw 'Unpinned action'}
 $script:calls++
 @{phase='WAITING_SESSION';authorization='RENEWED';policy=@{latestExpiresAt=100;autoRenew=$false};extra='PRIVATE'}
}
$r=Invoke-UpdatedClaudeConnection -Ready $ready -Connect $mock
if($script:calls -or $r.state -ne 'NOT_REQUESTED'){throw 'Unexpected default write'}
$r=Invoke-UpdatedClaudeConnection -Ready $ready -Enabled -Connect $mock
if($script:calls -ne 1 -or $r.state -ne 'WAITING_SESSION' -or $r.authorization -ne 'RENEWED' -or ($r|ConvertTo-Json) -match 'PRIVATE'){throw 'Unexpected configuration result'}
$r=Invoke-UpdatedClaudeConnection -Ready $ready -Enabled -Connect {$script:calls++;throw 'PRIVATE'}
if($script:calls -ne 2 -or $r.state -ne 'UNCONFIRMED' -or !$r.requestId -or ($r|ConvertTo-Json) -match 'PRIVATE'){throw 'Uncertain connection was repeated or leaked data'}
$r=Invoke-UpdatedClaudeConnection -Ready @{} -Enabled -Connect $mock
if($script:calls -ne 2 -or $r.state -ne 'UNCONFIRMED'){throw 'Missing Host identity must block the write'}
'CLAUDE_OWNER_CLI_EXACT_ONCE_NO_SECRET_PASS'
