# Real PowerShell named-pipe exchange against a private fictional endpoint.
# Never opens the production endpoint or starts a Host/provider.
$ErrorActionPreference='Stop'
$tree=[Management.Automation.Language.Parser]::ParseFile((Join-Path $PSScriptRoot '../tools/agbrio-control/control.ps1'),[ref]$null,[ref]$null)
foreach($name in 'Invoke-ControlOnce','Invoke-Control'){
 $fn=$tree.Find({param($n)$n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq $name},$true)
 . ([scriptblock]::Create($fn.Extent.Text))
}
$pipeName='agbrio-read-fixture-'+[guid]::NewGuid().ToString('N')
$identity=[guid]::NewGuid()
$server=[powershell]::Create()
[void]$server.AddScript({param($name)
 Start-Sleep -Milliseconds 2300
 $pipe=[IO.Pipes.NamedPipeServerStream]::new($name,[IO.Pipes.PipeDirection]::InOut,1)
 try{
  $pipe.WaitForConnection()
  $reader=[IO.StreamReader]::new($pipe,[Text.UTF8Encoding]::new($false),$false,1024,$true)
  $request=$reader.ReadLine()|ConvertFrom-Json
  $reply=@{apiVersion=1;requestId=$request.requestId;data=@{fixture=$true;originalRequestId=$request.requestId;expectedInstance=$request.expectedInstance}}|ConvertTo-Json -Compress
  $bytes=[Text.Encoding]::UTF8.GetBytes($reply+"`n");$pipe.Write($bytes,0,$bytes.Length);$pipe.Flush()
  if($reader.ReadLine() -ne 'ACK'){throw 'Original client did not acknowledge fixture reply'}
 }finally{$pipe.Dispose()}
}).AddArgument($pipeName)
$job=$server.BeginInvoke()
try{
 $reply=Invoke-Control 'STATUS' 'same-host' $identity
 if(!$reply.fixture -or $reply.originalRequestId -ne "$identity" -or $reply.expectedInstance -ne 'same-host'){throw 'Fixture identity or Host changed'}
 $null=$server.EndInvoke($job)
 if($server.HadErrors){throw 'Isolated server failed'}
 'READ_CONTROL_REAL_PIPE_CONNECT_TIMEOUT_RECOVERS_ONCE_PASS'
}finally{$server.Dispose()}
