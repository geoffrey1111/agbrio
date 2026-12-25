#Requires -Version 7.2
[CmdletBinding()]
param([ValidateSet('Prepare','Authorize','Activate','Status')][string]$Phase='Status',
 [Parameter(Mandatory)][string]$Executable,[Parameter(Mandatory)][ValidatePattern('^[a-fA-F0-9]{64}$')][string]$ExpectedSha256,
 [string]$Upstream='http://127.0.0.1:47114')
$ErrorActionPreference='Stop'
$sid=[Security.Principal.WindowsIdentity]::GetCurrent().User.Value
$root=[IO.Path]::GetFullPath("D:/apps/AgbrioData/$sid/mcp-proxy")
$source=[IO.Path]::GetFullPath($Executable)
if((Get-FileHash -LiteralPath $source).Hash -ine $ExpectedSha256){throw 'Proxy executable checksum mismatch'}
$version=Join-Path $root ('versions/'+$ExpectedSha256.ToLowerInvariant())
$installed=Join-Path $version 'agy-mcp-proxy.exe'
function Invoke-Proxy([string]$Operation){
 $text=(& $installed $Operation|Out-String)
 if($LASTEXITCODE -ne 0){throw "Proxy operation failed: $Operation"}
 $result=$text|ConvertFrom-Json
 if(!$result.ok){throw "Proxy operation failed: $($result.error)"}
 $result.value
}
if($Phase -eq 'Prepare'){
 if([uri]$Upstream -and $Upstream -notmatch '^http://127\.0\.0\.1:[0-9]+$'){throw 'Only the local Starling endpoint is supported'}
 New-Item -ItemType Directory -Path $root -Force|Out-Null
 # Protected directory: no inherited users/Everyone permissions. DPAPI also
 # encrypts this proxy's independently-authorized tokens for the current user.
 $acl=[Security.AccessControl.DirectorySecurity]::new();$acl.SetAccessRuleProtection($true,$false)
 $identity=[Security.Principal.SecurityIdentifier]::new($sid)
 $acl.AddAccessRule([Security.AccessControl.FileSystemAccessRule]::new($identity,'FullControl','ContainerInherit,ObjectInherit','None','Allow'))
 # Persist the DACL only. Set-Acl may also request audit-policy privileges on
 # an already-protected directory; standard-user setup does not need those.
 [IO.FileSystemAclExtensions]::SetAccessControl([IO.DirectoryInfo]::new($root),$acl)
 New-Item -ItemType Directory -Path $version -Force|Out-Null
 if(Test-Path -LiteralPath $installed){if((Get-FileHash -LiteralPath $installed).Hash -ine $ExpectedSha256){throw 'Preserve changed proxy version'}}else{Copy-Item -LiteralPath $source -Destination $installed}
 $config=Join-Path $root 'upstream.json'
 if(Test-Path -LiteralPath $config){if((Get-Content -LiteralPath $config -Raw|ConvertFrom-Json).upstream -cne $Upstream){throw 'Existing proxy upstream differs; preserve it'}}else{@{upstream=$Upstream}|ConvertTo-Json|Set-Content -LiteralPath $config -Encoding utf8}
 $launcher=Join-Path $root 'Start-Proxy.ps1'
 $text=@'
$ErrorActionPreference='Stop'
$exe='@@EXE@@'
if((Get-FileHash -LiteralPath $exe).Hash -ine '@@HASH@@'){throw 'Proxy binary changed'}
$status=& $exe status 2>$null|Out-String
if($LASTEXITCODE -eq 0 -and ($status|ConvertFrom-Json).ok){return}
$folder=Split-Path -Parent $PSCommandPath
$stamp=[datetime]::Now.ToString('yyyyMMdd-HHmmss-ffff')
Start-Process -FilePath $exe -ArgumentList 'serve' -WorkingDirectory $folder -WindowStyle Hidden -RedirectStandardOutput (Join-Path $folder ("broker-$stamp.out.log")) -RedirectStandardError (Join-Path $folder ("broker-$stamp.err.log"))
'@
 $text=$text.Replace('@@EXE@@',$installed.Replace("'","''")).Replace('@@HASH@@',$ExpectedSha256)
 [IO.File]::WriteAllText($launcher,$text,[Text.UTF8Encoding]::new($false))
 @{state='PREPARED_NOT_AUTHORIZED';executable=$installed;root=$root}|ConvertTo-Json
 exit 0
}
if(!(Test-Path -LiteralPath $installed) -or (Get-FileHash -LiteralPath $installed).Hash -ine $ExpectedSha256){throw 'Run Prepare first'}
if($Phase -eq 'Status'){Invoke-Proxy 'status'|ConvertTo-Json;exit 0}
if($Phase -eq 'Authorize'){
 & (Join-Path $root 'Start-Proxy.ps1')
 for($i=0;$i -lt 15;$i++){try{$status=Invoke-Proxy 'status';break}catch{if($i -eq 14){throw};Start-Sleep -Seconds 1}}
 if($status.state -ne 'AUTHORIZED'){
  $authorization=Invoke-Proxy 'authorize'
  Write-Host 'Complete OAuth consent in your browser. This script cannot approve it for you.'
  Write-Host $authorization.authorizationUrl
  Start-Process -FilePath $authorization.authorizationUrl
  $ready=$false
  for($i=0;$i -lt 150;$i++){Start-Sleep -Seconds 2;$status=Invoke-Proxy 'status';if($status.state -eq 'AUTHORIZED'){$ready=$true;break}}
  if(!$ready){throw 'Owner authorization was not confirmed; no native MCP configuration changed'}
 }
 Invoke-Proxy 'check'|ConvertTo-Json
 exit 0
}
if($Phase -eq 'Activate'){
 $status=Invoke-Proxy 'status';if($status.state -ne 'AUTHORIZED'){throw 'First complete actual owner OAuth consent'}
 Invoke-Proxy 'check'|ConvertTo-Json
 $native=Join-Path $env:USERPROFILE '.gemini/config/mcp_config.json'
 $original=[IO.File]::ReadAllBytes($native);$before=[Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($original))
 $config=[Text.Encoding]::UTF8.GetString($original)|ConvertFrom-Json -AsHashtable
 # The entry was called agbrio before 0.1.35-rc.285; activation gives an existing one the current name.
 $entry=@('starling','agbrio')|Where-Object {$config.mcpServers.$_}|Select-Object -First 1
 if(!$entry -or $config.mcpServers.$entry.disabled -eq $true){throw 'Native Starling MCP entry is absent or explicitly disabled'}
 $stamp=[datetime]::Now.ToString('yyyyMMdd-HHmmss-ffff')
 # Backup remains protected on D; no token store is read or copied.
 $backup=Join-Path $root ("native-config-before-$stamp.json")
 [IO.File]::WriteAllBytes($backup,$original)
 if($config.mcpServers.agbrio){[void]$config.mcpServers.Remove('agbrio')}
 $config.mcpServers.starling=@{command=$installed;args=@('stdio');env=@{};disabled=$false}
 $manifest=@{enabled=$true;executable=$installed;sha256=$ExpectedSha256.ToLowerInvariant();upstream=$Upstream;activatedAt=[datetime]::UtcNow.ToString('o');automaticWriteRetry=$false}
 $manifest|ConvertTo-Json|Set-Content -LiteralPath (Join-Path $root 'bridge.json') -Encoding utf8
 if((Get-FileHash -LiteralPath $native).Hash -ine $before){throw 'Native config changed during activation; preserve both versions'}
 $pending=Join-Path (Split-Path -Parent $native) ('mcp_config.proxy-'+[guid]::NewGuid().ToString('N')+'.pending')
 [IO.File]::WriteAllText($pending,($config|ConvertTo-Json -Depth 40),[Text.UTF8Encoding]::new($false))
 [IO.File]::Move($pending,$native,$true)
 # OS-owned autostart registration only; all Starling files remain on D.
 $run='HKCU:/Software/Microsoft/Windows/CurrentVersion/Run'
 $pwsh=(Get-Command pwsh).Source;$launcher=Join-Path $root 'Start-Proxy.ps1'
 if(!(Test-Path -LiteralPath $run)){New-Item -Path $run|Out-Null}
 New-ItemProperty -Path $run -Name 'AgbrioAgyMcpProxy' -Value ('"'+$pwsh+'" -NoProfile -WindowStyle Hidden -File "'+$launcher+'"') -PropertyType String -Force|Out-Null
 @{state='ACTIVATED_FOR_NEXT_NATIVE_CONNECTION';nativeConfigBackup=$backup;restartActiveAgents=$false;automaticWriteRetry=$false}|ConvertTo-Json
}
