# Measure only the launched controller, its watchdog and its WebView2 descendants.
param([string]$Exe="$PSScriptRoot\..\src-tauri\target\release\pointcat.exe",[int]$Seconds=8)
$ErrorActionPreference='Stop'
if (Get-Process pointcat -ErrorAction SilentlyContinue) {throw "Quit PointCat first."}
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class PointCatMeter {
    [DllImport("user32",CharSet=CharSet.Unicode)]
    static extern IntPtr FindWindowExW(IntPtr parent,IntPtr after,string name,string title);
    [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h,out int id);
    [DllImport("user32")] public static extern bool PostMessageW(IntPtr h,int m,int w,int l);
    [DllImport("user32")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("kernel32")] public static extern uint SetThreadExecutionState(uint flags);
    public static IntPtr Find(int pid,string title){
        IntPtr h=IntPtr.Zero;
        while((h=FindWindowExW(IntPtr.Zero,h,null,title))!=IntPtr.Zero){
            int id; GetWindowThreadProcessId(h,out id);
            if(id==pid)return h;
        }
        return IntPtr.Zero;
    }
}
'@
function Get-PointCatTree {
    $all=Get-CimInstance Win32_Process -Filter "Name='pointcat.exe' OR Name='msedgewebview2.exe'"
    $ids=@($proc.Id)
    do {
        $new=@($all | Where-Object { ($_.ParentProcessId -in $ids) -and ($_.ProcessId -notin $ids) } | Select-Object -ExpandProperty ProcessId)
        $ids+=$new
    } while ($new.Count -gt 0)
    $ids
}
function Measure-PointCatStage($label) {
    $ids=@(Get-PointCatTree)
    $start=@{}
    foreach($p in Get-Process -Id $ids){$start[$p.Id]=$p.TotalProcessorTime.TotalSeconds}
    $watch=[Diagnostics.Stopwatch]::StartNew()
    Start-Sleep -Seconds $Seconds
    $cpu=0
    foreach ($p in Get-Process -Id $ids -ErrorAction SilentlyContinue) {
        $cpu+=$p.TotalProcessorTime.TotalSeconds-$start[$p.Id]
    }
    $wall=$watch.Elapsed.TotalSeconds
    $mem=Get-CimInstance Win32_PerfRawData_PerfProc_Process | Where-Object {$_.IDProcess -in $ids}
    [pscustomobject]@{
        Stage=$label
        Processes=$mem.Count
        CPUPercent=[math]::Round(100*$cpu/$wall/[Environment]::ProcessorCount,3)
        PrivateWorkingSetMiB=[math]::Round(($mem | Measure-Object WorkingSetPrivate -Sum).Sum/1MB,2)
        CommittedMiB=[math]::Round(($mem | Measure-Object PrivateBytes -Sum).Sum/1MB,2)
    }
}
function Close-TestSettings {
    $w=[PointCatMeter]::Find($proc.Id,'PointCat Settings')
    if($w -ne [IntPtr]::Zero){$null=[PointCatMeter]::PostMessageW($w,16,0,0);Start-Sleep -Seconds 2}
    if([PointCatMeter]::Find($proc.Id,'PointCat Settings') -ne [IntPtr]::Zero){throw 'Settings window failed to close'}
}
$null=[PointCatMeter]::SetThreadExecutionState(2147483650)
$proc=Start-Process -FilePath $Exe -PassThru -WindowStyle Hidden
try {
    Start-Sleep -Seconds 4
    Close-TestSettings
    Start-Sleep -Seconds 5
    $cat=[PointCatMeter]::Find($proc.Id,'PointCat')
    if($proc.HasExited -or $cat -eq [IntPtr]::Zero){throw "Controller did not start"}
    "Logical processors $([Environment]::ProcessorCount), overlay visible $([PointCatMeter]::IsWindowVisible($cat)), sample length $Seconds s"
    $closed=Measure-PointCatStage 'Desktop idle'
    $closed
    $other=Start-Process -FilePath $Exe -PassThru -WindowStyle Hidden
    if(!$other.WaitForExit(4000) -or $other.ExitCode -ne 0) {throw 'Second launch failed'}
    Start-Sleep -Seconds 4
    $ui=[PointCatMeter]::Find($proc.Id,'PointCat Settings')
    if(![PointCatMeter]::IsWindowVisible($ui)){throw 'Second launch did not show settings'}
    $open=Measure-PointCatStage 'Settings with preview'
    $open
    Close-TestSettings
    Start-Sleep -Seconds 3
    $after=Measure-PointCatStage 'After close'
    $after
    "Settings delta $([math]::Round($open.PrivateWorkingSetMiB-$closed.PrivateWorkingSetMiB,2)) MiB private working set"
    "Commit delta $([math]::Round($open.CommittedMiB-$closed.CommittedMiB,2)) MiB"
    $other=Start-Process -FilePath $Exe -PassThru -WindowStyle Hidden
    if(!$other.WaitForExit(4000)){throw 'Reopen failed'}
    Start-Sleep -Seconds 2
    if(![PointCatMeter]::IsWindowVisible([PointCatMeter]::Find($proc.Id,'PointCat Settings'))){throw 'Recreate failed'}
    Close-TestSettings
    "Single instance, close, and settings recreation passed."
} finally {
    $null=[PointCatMeter]::SetThreadExecutionState(2147483648)
    $handle=[PointCatMeter]::Find($proc.Id,'PointCat')
    if ($handle -ne [IntPtr]::Zero) {$null=[PointCatMeter]::PostMessageW($handle,16,0,0)}
    if(!$proc.WaitForExit(4500)){throw 'Test copy still running'}
}
