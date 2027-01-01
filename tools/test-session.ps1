# Simulate Windows notifications on this test instance only. No real lock or sleep.
param([string]$Exe = "$PSScriptRoot\..\src-tauri\target\debug\pointcat.exe",[switch]$WithSettings)
$ErrorActionPreference = 'Stop'
if (Get-Process pointcat -ErrorAction SilentlyContinue) { throw 'Quit PointCat before testing.' }
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class SessionProbe {
    [DllImport("user32", CharSet=CharSet.Unicode)]
    static extern IntPtr FindWindowExW(IntPtr parent, IntPtr after, string name, string title);
    [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h, out int id);
    [DllImport("user32")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32")] public static extern bool PostMessageW(IntPtr h, int m, int w, int l);
    public static IntPtr Find(int pid, string name, string title) {
        IntPtr h=IntPtr.Zero;
        while ((h=FindWindowExW(IntPtr.Zero,h,name,title))!=IntPtr.Zero) {
            int owner; GetWindowThreadProcessId(h,out owner);
            if (owner==pid) return h;
        }
        throw new Exception("Missing window for test PID "+pid);
    }
    public static IntPtr Session(int pid) { return Find(pid,"PointCat.Session",null); }
    public static IntPtr Overlay(int pid) { return Find(pid,null,"PointCat"); }
    public static IntPtr Settings(int pid) { return Find(pid,null,"PointCat Settings"); }
}
"@
function Get-TestGuard {
    $children = @(Get-CimInstance Win32_Process -Filter "ParentProcessId=$($proc.Id) AND Name='pointcat.exe'" |
        Where-Object { $_.CommandLine -match '--watchdog' })
    if ($children.Count -ne 1) {throw "Expected one watchdog. Found $($children.Count)"}
    Get-Process -Id $children[0].ProcessId
}
function Send-TestNotification($message, $kind) {
    foreach ($processId in $proc.Id,$guard.Id) {
        if (![SessionProbe]::PostMessageW([SessionProbe]::Session($processId),$message,$kind,0)) {
            throw 'Could not notify the test process'
        }
    }
}
function Confirm-TestState($visible) {
    $child = Get-TestGuard
    if ($proc.HasExited -or $guard.Id -ne $child.Id -or [SessionProbe]::IsWindowVisible($overlay) -ne $visible) {
        throw "Unexpected overlay state, expected visible=$visible with watchdog $($guard.Id)"
    }
}
$options=@{}
if ($WithSettings) { $options.ArgumentList='--settings' }
$proc=Start-Process -FilePath $Exe -WindowStyle Hidden -PassThru @options
try {
    Start-Sleep -Seconds 4
    $guard=Get-TestGuard
    $overlay=[SessionProbe]::Overlay($proc.Id)
    if ($WithSettings) {
        $settings=[SessionProbe]::Settings($proc.Id)
        if (![SessionProbe]::IsWindowVisible($settings)){throw 'Settings did not open'}
    }
    Confirm-TestState $true
    Send-TestNotification 0x2b1 7 # lock
    Start-Sleep -Milliseconds 1600
    Confirm-TestState $false
    Send-TestNotification 0x218 4 # suspend
    Start-Sleep -Milliseconds 1600
    Send-TestNotification 0x218 18 # resume while still locked
    Start-Sleep -Milliseconds 1500
    Confirm-TestState $false
    Send-TestNotification 0x2b1 8 # unlock
    Start-Sleep -Milliseconds 1800
    Confirm-TestState $true
    "Lock, suspend, resume and unlock survived with watchdog $($guard.Id)"
    $original=$guard.Id
    $guard.Kill()
    $guard.WaitForExit()
    Start-Sleep -Seconds 2
    $guard=Get-TestGuard
    if ($guard.Id -eq $original) { throw "No new watchdog" }
    Confirm-TestState $true
    "Restarted once with watchdog $($guard.Id)"
} finally {
    if ($overlay) { $null=[SessionProbe]::PostMessageW($overlay,16,0,0) }
    if (!$proc.WaitForExit(4500)) {
        $proc.Kill()
        $proc.WaitForExit()
        throw 'Controller did not exit cleanly'
    }
    Start-Sleep -Milliseconds 900
    Get-ChildItem "$env:LOCALAPPDATA\PointCat\logs" -Filter '*.log' | ForEach-Object {Get-Content $_.FullName -Tail 18}
}
