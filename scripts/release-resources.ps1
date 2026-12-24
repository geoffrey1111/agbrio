# Shared resource limits for the fixed release pipeline. Only children started
# here are stopped; native conversations and production processes are untouched.
if(-not ('AgbrioReleaseMemory' -as [type])){
 Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class AgbrioReleaseMemory {
 [StructLayout(LayoutKind.Sequential)] struct Status {
  public uint length,load; public ulong total,available,pageTotal,pageAvailable,virtualTotal,virtualAvailable,extended;
 }
 [DllImport("kernel32.dll",SetLastError=true)] static extern bool GlobalMemoryStatusEx(ref Status value);
 public static ulong Available(){var s=new Status();s.length=(uint)Marshal.SizeOf<Status>();if(!GlobalMemoryStatusEx(ref s))throw new InvalidOperationException("MEMORY_READ_FAILED");return s.available;}
}
'@
}
# A busy computer can ask for more room: STARLING_BUILD_START_GB and STARLING_BUILD_STOP_GB raise the limits, never lower them.
# STARLING_BUILD_NO_WAIT=1 throws RESOURCE_PAUSE instead of waiting, for a caller that must give a shared lock back first.
$ReleaseStartBytes=[Math]::Max(4.5,[double]($env:STARLING_BUILD_START_GB ?? 0))*1GB
$ReleaseStopBytes=[Math]::Max(2.5,[double]($env:STARLING_BUILD_STOP_GB ?? 0))*1GB
function Wait-ReleaseResources {
 $last=[DateTime]::MinValue
 while($true){
  if(([IO.DriveInfo]::new('D:\')).AvailableFreeSpace -lt 20000000000){throw 'D_BELOW_20GB_STOP_BUILD'}
  $free=[AgbrioReleaseMemory]::Available()
  if($free -ge $ReleaseStartBytes){return};if($env:STARLING_BUILD_NO_WAIT -eq '1'){throw 'RESOURCE_PAUSE_BEFORE_START'}
  if(([DateTime]::UtcNow-$last).TotalSeconds -ge 30){Write-Host ('RESOURCE_WAIT freeBytes='+$free+' requiredBytes='+$ReleaseStartBytes);$last=[DateTime]::UtcNow}
  Start-Sleep -Seconds 1
 }
}
function Set-ReleaseChildPriorities([int]$RootProcessId){
 $queue=[Collections.Generic.Queue[int]]::new();$queue.Enqueue($RootProcessId)
 while($queue.Count){
  $parent=$queue.Dequeue()
  foreach($row in @(Get-CimInstance Win32_Process -Filter "ParentProcessId=$parent" -Property ProcessId,ParentProcessId -ErrorAction Stop)){
   try{$child=[Diagnostics.Process]::GetProcessById([int]$row.ProcessId)}catch{continue}
   try{if(!$child.HasExited){$child.PriorityClass=[Diagnostics.ProcessPriorityClass]::BelowNormal;$queue.Enqueue($child.Id)}}catch{if(!$child.HasExited){throw}}finally{$child.Dispose()}
  }
 }
}
function Invoke-ReleaseProcess {
 param([Parameter(Mandatory)][string]$FilePath,[Parameter(Mandatory)][string[]]$ProcessArguments,
  [string]$WorkingDirectory=(Resolve-Path (Join-Path $PSScriptRoot '..')).Path,[switch]$MemoryRestartSafe)
 $jobs=if($env:CARGO_BUILD_JOBS){[Math]::Max(1,[Math]::Min(6,[int]$env:CARGO_BUILD_JOBS))}else{2}
 while($true){
  Wait-ReleaseResources
  $start=[Diagnostics.ProcessStartInfo]::new((Get-Command $FilePath).Source)
  $start.WorkingDirectory=$WorkingDirectory;$start.UseShellExecute=$false;$start.CreateNoWindow=$true
  $start.RedirectStandardOutput=$true;$start.RedirectStandardError=$true
  $start.Environment['CARGO_BUILD_JOBS']=[string]$jobs
  $start.Environment['CMAKE_BUILD_PARALLEL_LEVEL']=[string]$jobs
  $start.Environment['NUM_JOBS']=[string]$jobs
  $start.Environment['RAYON_NUM_THREADS']=[string]$jobs
  foreach($arg in $ProcessArguments){$start.ArgumentList.Add($arg)}
  $child=[Diagnostics.Process]::Start($start)
  try{if(!$child.HasExited){$child.PriorityClass=[Diagnostics.ProcessPriorityClass]::BelowNormal}}catch{if(!$child.HasExited){throw}}
  Write-Host ('RELEASE_CHILD pid='+$child.Id+' priority=BelowNormal maxJobs='+$jobs)
  $output=$child.StandardOutput.ReadLineAsync();$errors=$child.StandardError.ReadLineAsync()
  $last=[DateTime]::UtcNow;$lastResource=[DateTime]::MinValue;$lastPriority=[DateTime]::MinValue;$lowMemory=$false
  try{
   while(!$child.HasExited -or $output -or $errors){
    $readProgress=$false
    foreach($channel in 'output','errors'){
     # Drain bounded ready batches; do not throttle verbose tests to ten lines/s.
     for($batch=0;$batch -lt 64;$batch++){
      $pending=Get-Variable -Name $channel -ValueOnly
      if(!$pending -or !$pending.IsCompleted){break}
      $readProgress=$true;$line=$pending.GetAwaiter().GetResult();if($null -ne $line){Write-Output $line;$reader=if($channel -eq 'output'){$child.StandardOutput}else{$child.StandardError};Set-Variable -Name $channel -Value $reader.ReadLineAsync()}else{Set-Variable -Name $channel -Value $null;break}
     }
    }
    if(!$child.HasExited -and ([DateTime]::UtcNow-$lastResource).TotalSeconds -ge 1){
     $lastResource=[DateTime]::UtcNow
     if(([IO.DriveInfo]::new('D:\')).AvailableFreeSpace -lt 20000000000){$child.Kill($true);$child.WaitForExit();throw 'D_BELOW_20GB_OWN_BUILD_STOPPED'}
     $free=[AgbrioReleaseMemory]::Available()
     if($free -lt $ReleaseStopBytes){Write-Host ('MEMORY_STOP_OWN_CHILD pid='+$child.Id+' freeBytes='+$free);$child.Kill($true);$child.WaitForExit();$lowMemory=$true}
    }
    if(!$child.HasExited -and ([DateTime]::UtcNow-$lastPriority).TotalSeconds -ge 5){$lastPriority=[DateTime]::UtcNow;Set-ReleaseChildPriorities $child.Id}
    if(!$child.HasExited -and ([DateTime]::UtcNow-$last).TotalSeconds -ge 30){Write-Host ('BUILD_PROCESS_STILL_RUNNING pid='+$child.Id);$last=[DateTime]::UtcNow}
    if(!$child.HasExited -and !$readProgress){Start-Sleep -Milliseconds 100}
   }
   if(!$lowMemory){if($child.ExitCode -ne 0){throw ('RELEASE_CHILD_EXIT_'+$child.ExitCode)};return}
  }finally{$child.Dispose()}
  if(!$MemoryRestartSafe -or $env:STARLING_BUILD_NO_WAIT -eq '1'){throw 'RESOURCE_PAUSE_RECONCILE_NO_AUTOMATIC_REPLAY'}
  $jobs=[Math]::Max(1,[int][Math]::Floor($jobs/2));$env:CARGO_BUILD_JOBS=[string]$jobs;Write-Host ('MEMORY_PAUSED_BUILD_ONLY resumeAtBytes='+$ReleaseStartBytes+' maxJobs='+$jobs)
 }
}
