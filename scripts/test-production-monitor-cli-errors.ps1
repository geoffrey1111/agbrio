param([string]$FixtureDirectory='D:/desktop/临时处理/t-agbrio-patrol-breaker_01a26e79')
$ErrorActionPreference='Stop'
$source=Join-Path $PSScriptRoot '../tools/agbrio-control/control.ps1'
$tree=[Management.Automation.Language.Parser]::ParseFile($source,[ref]$null,[ref]$null)
$catch=$tree.EndBlock.Statements[-1].CatchClauses[0].Body.Extent.Text
$dir=Join-Path $FixtureDirectory ('cli-errors-'+[guid]::NewGuid());New-Item -ItemType Directory -Path $dir|Out-Null
$id=[guid]::NewGuid().ToString();$driver=Join-Path $dir driver.ps1
('param($Code,$Identity)'+"`n"+'$Command="ProductionMonitorConfigure";$RequestId=[guid]$Identity'+"`n"+'try{throw $Code}catch '+$catch)|Set-Content $driver -Encoding utf8
foreach($code in @('PRODUCTION_MONITOR_CONFIG_INVALID','PRODUCTION_MONITOR_CHANGED_REFRESH','PRODUCTION_MONITOR_MANAGER_NOT_APPOINTED','APP_CONTROL_UNREACHABLE')){
 $raw=& pwsh -NoProfile -File $driver -Code $code -Identity $id
 if($LASTEXITCODE -ne 1){throw 'Explicit native refusal exit status changed'}
 $reply=$raw|ConvertFrom-Json
 if($reply.errorCode -cne $code){throw "Native first refusal was masked: $code -> $($reply.errorCode)"}
 if($reply.state -cne 'UNCONFIRMED' -or $reply.automaticWriteRetry -ne $false -or $reply.requestId -cne $id){throw 'Original request or no-resend fence changed'}
}
'PRODUCTION_MONITOR_FIRST_REFUSAL_CODE_PRESERVED_PASS'
