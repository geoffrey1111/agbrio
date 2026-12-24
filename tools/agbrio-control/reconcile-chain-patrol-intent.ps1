[CmdletBinding()]
param([Parameter(Mandatory)][string]$IntentFile,[Parameter(Mandatory)][string]$ReceiptFile,[switch]$Apply)
$ErrorActionPreference='Stop'
$intentPath=[IO.Path]::GetFullPath($IntentFile)
if([IO.Path]::GetFileName($intentPath) -cne 'intent.json'){throw 'CHAIN_PATROL_INTENT_PATH_INVALID'}
$intent=Get-Content -LiteralPath $intentPath -Raw|ConvertFrom-Json
$receipt=Get-Content -LiteralPath $ReceiptFile -Raw|ConvertFrom-Json
if(!$intent.monitor.attempted -or $intent.patrol.attempted){throw 'CHAIN_PATROL_RECONCILE_EACH_ATTEMPTED_STEP_FIRST'}
if($receipt.requestId -cne $intent.monitor.requestId -or $receipt.command -cne 'PRODUCTION_MONITOR_CONFIGURE'){throw 'CHAIN_PATROL_ORIGINAL_RECEIPT_REQUIRED'}
# Only explicit validation/CAS refusals are proof of no configuration effect.
# Missing, reserved, uncertain, successful or generic errors never unlock intent.
if($receipt.state -cne 'REJECTED' -or $receipt.response.errorCode -notin @('PRODUCTION_MONITOR_CONFIG_INVALID','PRODUCTION_MONITOR_CHANGED_REFRESH','PRODUCTION_MONITOR_MANAGER_NOT_APPOINTED','PRODUCTION_MONITOR_ZONE_NOT_FOUND')){throw 'CHAIN_PATROL_ORIGINAL_OUTCOME_NOT_PROVEN_REJECTED_NO_CLEAR'}
$trashRoot=[IO.Path]::GetFullPath(('D:/desktop/临时处理/_trash/'+(Get-Date -Format yyyyMMdd)+'/01a26e79/patrol-config-intents'))
$destination=Join-Path $trashRoot (([guid]::NewGuid().ToString())+'-intent.json')
if(!$trashRoot.StartsWith('D:\desktop\临时处理\_trash\',[StringComparison]::OrdinalIgnoreCase) -or [IO.Path]::GetDirectoryName([IO.Path]::GetFullPath($destination)) -ine $trashRoot){throw 'CHAIN_PATROL_TRASH_BOUNDARY_INVALID'}
if((Get-Item -LiteralPath $intentPath).Attributes -band [IO.FileAttributes]::ReparsePoint){throw 'CHAIN_PATROL_INTENT_LINK_DENIED'}
$hash=(Get-FileHash -LiteralPath $intentPath).Hash
if($Apply){
 New-Item -ItemType Directory -Path $trashRoot -Force|Out-Null
 if((Get-FileHash -LiteralPath $intentPath).Hash -cne $hash){throw 'CHAIN_PATROL_INTENT_CHANGED'}
 Move-Item -LiteralPath $intentPath -Destination $destination
}
@{state=$(if($Apply){'REJECTED_INTENT_ARCHIVED'}else{'PREVIEW_ONLY'});requestId=$receipt.requestId;errorCode=$receipt.response.errorCode;originalSha256=$hash;archivedTo=$(if($Apply){$destination}else{$null});configurationWritten=$false;messageSent=$false}|ConvertTo-Json
