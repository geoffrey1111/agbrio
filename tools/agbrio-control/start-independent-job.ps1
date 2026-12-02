#Requires -Version 7.2
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Script,[Parameter(Mandatory)][string]$ScriptSha256,
 [Parameter(Mandatory)][string]$ArgumentsFile,[Parameter(Mandatory)][string]$ArgumentsSha256,
 [Parameter(Mandatory)][string]$BootstrapReceipt)
$ErrorActionPreference='Stop'
$scriptPath=(Resolve-Path -LiteralPath $Script).Path
$argumentsPath=(Resolve-Path -LiteralPath $ArgumentsFile).Path
if((Get-FileHash -LiteralPath $scriptPath).Hash -ine $ScriptSha256 -or (Get-FileHash -LiteralPath $argumentsPath).Hash -ine $ArgumentsSha256){throw 'Independent job bytes changed'}
if(Test-Path -LiteralPath $BootstrapReceipt){throw 'Preserve the original bootstrap receipt; do not launch twice'}
$ownerSid=[Security.Principal.WindowsIdentity]::GetCurrent().User.Value
$session=([Diagnostics.Process]::GetCurrentProcess()).SessionId
$explorers=@(Get-CimInstance Win32_Process -Filter "Name='explorer.exe'"|Where-Object {$_.SessionId -eq $session})
if(!$explorers.Count){throw 'Desktop owner is unavailable'}
foreach($explorer in $explorers){if((Invoke-CimMethod -InputObject $explorer -MethodName GetOwnerSid).Sid -ne $ownerSid){throw 'Desktop owner differs from the current user'}}
$payload=@{script=$scriptPath;scriptHash=$ScriptSha256;arguments=$argumentsPath;argumentsHash=$ArgumentsSha256;receipt=[IO.Path]::GetFullPath($BootstrapReceipt);storageRoot="D:/apps/AgbrioData/$ownerSid"}|ConvertTo-Json -Compress
$encodedPayload=[Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($payload))
$bootstrap=@'
$ErrorActionPreference='Stop'
$job=[Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('@@PAYLOAD@@'))|ConvertFrom-Json
$env:AGBRIO_STORAGE_ROOT=$job.storageRoot
$env:TEMP=Join-Path $job.storageRoot 'temp';$env:TMP=$env:TEMP
try{
 $process=Get-CimInstance Win32_Process -Filter "ProcessId=$PID"
 @{state='STARTED';pid=$PID;parentPid=$process.ParentProcessId;observedAt=[datetime]::UtcNow.ToString('o')}|ConvertTo-Json|Set-Content -LiteralPath $job.receipt -Encoding utf8
 if((Get-FileHash -LiteralPath $job.script).Hash -ine $job.scriptHash -or (Get-FileHash -LiteralPath $job.arguments).Hash -ine $job.argumentsHash){throw 'Independent job bytes changed'}
 $parameters=Get-Content -LiteralPath $job.arguments -Raw|ConvertFrom-Json -AsHashtable
 $global:LASTEXITCODE=0
 & $job.script @parameters
 if($LASTEXITCODE -ne 0){throw "Independent job exited with code $LASTEXITCODE"}
 @{state='COMPLETED';pid=$PID;parentPid=$process.ParentProcessId;temp=$env:TEMP;observedAt=[datetime]::UtcNow.ToString('o')}|ConvertTo-Json|Set-Content -LiteralPath $job.receipt -Encoding utf8
}catch{
 @{state='FAILED_UNCONFIRMED_NO_REPLAY';pid=$PID;error=$_.Exception.Message;observedAt=[datetime]::UtcNow.ToString('o')}|ConvertTo-Json|Set-Content -LiteralPath $job.receipt -Encoding utf8
}
'@
$bootstrap=$bootstrap.Replace('@@PAYLOAD@@',$encodedPayload)
$encoded=[Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($bootstrap))
$pwsh=(Get-Command pwsh).Source
$shellWindows=(New-Object -ComObject Shell.Application).Windows()
try{
 $location=[object]0;$desktopRoot=[object]0;$windowHandle=[int]0
 $desktop=$shellWindows.FindWindowSW([ref]$location,[ref]$desktopRoot,8,[ref]$windowHandle,1)
 if(!$desktop -or !$desktop.Document.Application){throw 'Independent desktop launch is unavailable'}
 $desktop.Document.Application.ShellExecute($pwsh,('-NoProfile -NonInteractive -WindowStyle Hidden -EncodedCommand '+$encoded),(Split-Path -Parent $scriptPath),'open',0)
}finally{if($shellWindows){[void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($shellWindows)}}
@{state='LAUNCH_REQUESTED_NOT_COMPLETION';bootstrapReceipt=$BootstrapReceipt;automaticRetry=$false}|ConvertTo-Json
