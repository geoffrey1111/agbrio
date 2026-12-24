# Offline CLI routing; no Host, process restart or production conversation.
$ErrorActionPreference='Stop'
$tokens=$null;$errors=$null
$ast=[Management.Automation.Language.Parser]::ParseFile((Resolve-Path "$PSScriptRoot/../tools/agbrio-control/control.ps1"),[ref]$tokens,[ref]$errors)
if($errors.Count){throw 'Parse failed'}
$switch=$ast.Find({param($n)$n -is [Management.Automation.Language.SwitchStatementAst] -and $n.Condition.Extent.Text -eq '$Command'},$true)
foreach($name in @('RefreshCodexMcpTools','CodexMcpToolsStatus')){
 $body=($switch.Clauses|Where-Object {$_.Item1.Value -eq $name}).Item2.Extent.Text
 $block=[scriptblock]::Create('switch("'+$name+'"){ "'+$name+'"'+$body+' }')
 $SessionId='11111111-2222-4333-8444-555555555555';$ExpectedInstance='fixture';$RequestId=[guid]::NewGuid();$script:sent=@()
 function Invoke-Control($op,$instance,$id){
  if($op -eq 'STATUS'){return @{instanceId='fixture-original'}}
  if($op -ne 'CONVERSATION_COMMAND' -or $instance -ne 'fixture-original'){throw 'Wrong owner route'}
  $script:sent+=,($ChangeJson|ConvertFrom-Json)
 }
 & $block
 if($script:sent.Count -ne 1 -or $script:sent[0].action -ne 'MCP_TOOLS' -or $script:sent[0].threadId -ne $SessionId -or $script:sent[0].statusOnly -ne ($name -eq 'CodexMcpToolsStatus')){throw 'CLI metadata route mismatch'}
 $SessionId='';$script:sent=@();$rejected=$false;try{& $block}catch{$rejected=$true}
 if(!$rejected -or $script:sent.Count){throw 'Missing exact ID accepted'}
}
'MCP_TOOLS_QUEUE_STATUS_ORIGINAL_OWNER_AND_ID_GUARD_PASS'
