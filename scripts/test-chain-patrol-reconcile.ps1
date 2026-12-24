param([string]$FixtureDirectory='D:/desktop/临时处理/t-agbrio-patrol-breaker_01a26e79')
$ErrorActionPreference='Stop'
$dir=Join-Path $FixtureDirectory ('reconcile-'+[guid]::NewGuid());New-Item -ItemType Directory -Path $dir|Out-Null
$intent=Join-Path $dir intent.json;$receipt=Join-Path $dir receipt.json;$id=[guid]::NewGuid().ToString()
@{monitor=@{attempted=$true;requestId=$id};patrol=@{attempted=$false}}|ConvertTo-Json -Depth 4|Set-Content $intent
$hash=(Get-FileHash $intent).Hash;$helper=Join-Path $PSScriptRoot '../tools/agbrio-control/reconcile-chain-patrol-intent.ps1'
foreach($state in @('NOT_FOUND','UNCONFIRMED','RECORDED','REJECTED')){
 @{requestId=$id;command='PRODUCTION_MONITOR_CONFIGURE';state=$state;response=@{errorCode='APP_CONTROL_REQUEST_UNCONFIRMED'}}|ConvertTo-Json -Depth 4|Set-Content $receipt
 $null=& pwsh -NoProfile -File $helper -IntentFile $intent -ReceiptFile $receipt -Apply 2>&1
 if($LASTEXITCODE -eq 0 -or (Get-FileHash $intent).Hash -ne $hash){throw "Unsafe clearing for $state"}
}
@{requestId=$id;command='PRODUCTION_MONITOR_CONFIGURE';state='REJECTED';response=@{errorCode='PRODUCTION_MONITOR_CONFIG_INVALID'}}|ConvertTo-Json -Depth 4|Set-Content $receipt
$null=& pwsh -NoProfile -File $helper -IntentFile $intent -ReceiptFile $receipt
if($LASTEXITCODE -ne 0 -or !(Test-Path $intent)){throw 'Preview wrote intent'}
$raw=& pwsh -NoProfile -File $helper -IntentFile $intent -ReceiptFile $receipt -Apply
if($LASTEXITCODE -ne 0){throw 'Known rejection could not archive intent'}
$r=$raw|ConvertFrom-Json
if((Test-Path $intent) -or (Get-FileHash -LiteralPath $r.archivedTo).Hash -ne $hash -or $r.configurationWritten -ne $false){throw 'Exact original not archived or configuration written'}
'ORIGINAL_REJECTION_ONLY_EXACT_MOVE_PREVIEW_UNKNOWN_AND_MISSING_FENCES_PASS'
