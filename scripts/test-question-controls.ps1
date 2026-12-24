# Isolated owner CLI schema and raw UTF-8 boundary; no live pipe or native message.
$ErrorActionPreference='Stop'
$path=Join-Path $PSScriptRoot '../tools/agbrio-control/control.ps1'
$tokens=$null;$errors=$null
$ast=[Management.Automation.Language.Parser]::ParseFile((Resolve-Path $path),[ref]$tokens,[ref]$errors)
if($errors.Count){throw 'CLI parse failed'}
$switch=$ast.Find({param($n)$n -is [Management.Automation.Language.SwitchStatementAst] -and $n.Condition.Extent.Text -eq '$Command'},$true)
function Invoke-Control($operation,$expected,$id){if($operation -eq 'STATUS'){return @{instanceId='fixture'}};$script:lastPayload=$ChangeJson|ConvertFrom-Json;return @{state='fixture';requestId=$id}}
function Exact-Executable{return 'fixture-executable'}
function Exact-Owner($owner,$exe){if($owner.instanceId -ne 'fixture' -or $exe -ne 'fixture-executable'){throw 'Wrong owner'}}
foreach($pair in @(@('RespondConversationQuestion','RESPOND_QUESTION'),@('CloseConversationQuestion','CLOSE_QUESTION'),@('NotifyManager','NOTIFY_MANAGER'),@('DeliveryNoticeReceipt','NOTICE_RECEIPT'))){
 $body=($switch.Clauses|Where-Object {$_.Item1.Value -eq $pair[0]}).Item2.Extent.Text
 $block=[scriptblock]::Create('param([guid]$RequestId,[string]$ChangeJson,[string]$ExpectedInstance)'+$body.Substring(1,$body.Length-2))
 $id=[guid]::NewGuid();$null=& $block -RequestId $id -ChangeJson '{"threadId":"exact","generation":1,"requestId":"native-question","revision":1,"answers":{"exact-native-key":"真实用户回答"}}'
 if($script:lastPayload.action -ne $pair[1] -or $script:lastPayload.threadId -ne 'exact' -or $script:lastPayload.answers.'exact-native-key' -ne '真实用户回答'){throw 'Owner payload identity or UTF-8 lost'}
}
$start=[Diagnostics.ProcessStartInfo]::new('pwsh');$start.ArgumentList.Add('-NoProfile');$start.ArgumentList.Add('-File');$start.ArgumentList.Add((Resolve-Path $path).Path);$start.ArgumentList.Add('-Command');$start.ArgumentList.Add('DeliveryHelp');$start.RedirectStandardOutput=$true;$start.UseShellExecute=$false;$start.CreateNoWindow=$true
$process=[Diagnostics.Process]::Start($start);$bytes=[IO.MemoryStream]::new();$process.StandardOutput.BaseStream.CopyTo($bytes);$process.WaitForExit();if($process.ExitCode -ne 0){throw 'Offline help failed'}
$raw=$bytes.ToArray();$help=([Text.UTF8Encoding]::new($false,$true).GetString($raw))|ConvertFrom-Json
if($raw[0] -eq 239 -or $help.message -ne '本地发送与问题卡操作' -or $help.encoding -ne 'UTF-8 without BOM'){throw 'Output is not exact UTF-8'}
'OWNER_QUESTION_NOTICE_SCHEMAS_EXACT_IDS_AND_UTF8_PASS'
