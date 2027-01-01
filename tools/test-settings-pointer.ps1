# Exercise a release build on an unlocked interactive desktop. No clicks or keystrokes.
param([string]$Exe="$PSScriptRoot\..\src-tauri\target\release\pointcat.exe")
$ErrorActionPreference='Stop'
if (Get-Process pointcat -ErrorAction SilentlyContinue) { throw 'Quit PointCat before the pointer test.' }
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class PointCatPointer {
    [StructLayout(LayoutKind.Sequential)] public struct Point { public int x,y; }
    [StructLayout(LayoutKind.Sequential)] public struct Rect { public int left,top,right,bottom; }
    [DllImport("user32",CharSet=CharSet.Unicode)] static extern IntPtr FindWindowExW(IntPtr parent,IntPtr after,string name,string title);
    [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h,out int id);
    [DllImport("user32")] public static extern bool PostMessageW(IntPtr h,int m,int w,int l);
    [DllImport("user32")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32")] public static extern bool GetWindowRect(IntPtr h,out Rect r);
    [DllImport("user32")] public static extern IntPtr WindowFromPoint(Point p);
    [DllImport("user32")] public static extern IntPtr GetAncestor(IntPtr h,int kind);
    [DllImport("user32")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32")] public static extern bool SetForegroundWindow(IntPtr w);
    [DllImport("user32")] static extern IntPtr GetDC(IntPtr w);
    [DllImport("user32")] static extern int ReleaseDC(IntPtr w, IntPtr dc);
    [DllImport("gdi32")] static extern uint GetPixel(IntPtr dc, int x, int y);
    // The empty part of our own sidebar is a flat colour. Check for a
    // contrasting marker and transparent margins, without saving an image.
    public static bool Marker(IntPtr settings,Point p,int radius){
        if(GetForegroundWindow()!=settings)return false;
        IntPtr dc=GetDC(IntPtr.Zero);
        try{
            uint bg=GetPixel(dc,p.x,p.y+radius);
            if(bg==0xffffffff || bg==0 || bg!=GetPixel(dc,p.x,p.y+radius/2))return false;
            for(int i=0;i<radius/2;i++){
                if(GetPixel(dc,p.x,p.y+i)!=bg)return true;
            }
            return false;
        } finally {ReleaseDC(IntPtr.Zero,dc);}
    }
    [DllImport("user32")] public static extern bool SetCursorPos(int x,int y);
    [DllImport("user32")] public static extern bool GetCursorPos(out Point p);
    [DllImport("user32")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr dpi);
    [DllImport("user32")] public static extern int GetSystemMetrics(int i);
    [DllImport("kernel32")] public static extern uint SetThreadExecutionState(uint flags);
    public static IntPtr Find(int pid,string title,string cls=null){
        IntPtr h=IntPtr.Zero;
        while((h=FindWindowExW(IntPtr.Zero,h,cls,title))!=IntPtr.Zero){
            int id; GetWindowThreadProcessId(h,out id);
            if(id==pid)return h;
        }
        return IntPtr.Zero;
    }
}
'@
function Get-TestRect([IntPtr]$handle) {
    $r=New-Object PointCatPointer+Rect
    if(![PointCatPointer]::GetWindowRect($handle,[ref]$r)){throw 'Missing PointCat window'}
    $r
}
function Test-Tracking([string]$stage,[int]$x,[int]$y,[int]$delay=520) {
    if(![PointCatPointer]::SetCursorPos($x,$y)){throw 'Interactive desktop required'}
    Start-Sleep -Milliseconds $delay
    $actual=New-Object PointCatPointer+Point
    if(![PointCatPointer]::GetCursorPos([ref]$actual) -or $actual.x -ne $x -or $actual.y -ne $y){
        $script:interrupted=$true
        throw 'Pointer moved during test'
    }
    $r=Get-TestRect $cat
    $visible=[PointCatPointer]::IsWindowVisible($cat)
    $center=($r.left+$r.right -eq 2*$x) -and ($r.top+$r.bottom -eq 2*$y)
    $hit=[PointCatPointer]::GetAncestor([PointCatPointer]::WindowFromPoint($actual),2) -eq $win
    $expect=$stage -notin @('Outside','After close')
    "$stage visible=$visible centered=$center settingsHit=$hit"
    if(!$center){
        $ball=[PointCatPointer]::Find($proc.Id,$null,'STATIC')
        "Move-aside ball visible=$([PointCatPointer]::IsWindowVisible($ball))"
    }
    if(!$visible -or !$center -or $hit -ne $expect){$script:failures++}
    if($hit -and $stage -like '* inside'){
        $marker=[PointCatPointer]::Marker($win,$actual,[int](($r.right-$r.left)*.16))
        "Visible marker over Settings with transparent margins=$marker"
        if(!$marker){$script:failures++}
    }
}
$failures=0
$interrupted=$false
$original=New-Object PointCatPointer+Point
$oldDpi=[PointCatPointer]::SetThreadDpiAwarenessContext([IntPtr](-4))
$null=[PointCatPointer]::SetThreadExecutionState(2147483650)
try {
    if(![PointCatPointer]::GetCursorPos([ref]$original)){throw 'Cannot save pointer position'}
    $proc=Start-Process -FilePath $Exe -ArgumentList '--settings' -PassThru -WindowStyle Hidden
    Start-Sleep -Seconds 3
    $cat=[PointCatPointer]::Find($proc.Id,'PointCat')
    foreach($pass in 1..2){
        if($pass -eq 2){
            $second=Start-Process -FilePath $Exe -ArgumentList '--settings' -PassThru -WindowStyle Hidden
            if(!$second.WaitForExit(4000) -or $second.ExitCode -ne 0){throw 'Second launch failed'}
            Start-Sleep -Milliseconds 1200
        }
        $win=[PointCatPointer]::Find($proc.Id,'PointCat Settings')
        $null=[PointCatPointer]::SetForegroundWindow($win)
        Start-Sleep -Milliseconds 250
        "Settings foreground=$([PointCatPointer]::GetForegroundWindow() -eq $win) visible=$([PointCatPointer]::IsWindowVisible($win))"
        $r=Get-TestRect $win
        $x=($r.left+$r.right)/2
        $y=($r.top+$r.bottom)/2
        $outside=if($r.left -gt 25){$r.left-20}else{$r.right+20}
        if($outside -ge [PointCatPointer]::GetSystemMetrics(0)){throw 'Settings covers the display. Restore it to a smaller size first.'}
        Test-Tracking "Pass $pass inside" ($r.left+($r.right-$r.left)*.09) ($r.top+($r.bottom-$r.top)*.80) 2300
        Test-Tracking 'Inside movement' ($x+80) ($y+60)
        Test-Tracking 'Outside' $outside $y
        Test-Tracking 'Re-enter' ($x-80) ($y-60)
        $null=[PointCatPointer]::PostMessageW($win,16,0,0)
        Start-Sleep -Milliseconds 700
        if([PointCatPointer]::Find($proc.Id,'PointCat Settings') -ne [IntPtr]::Zero){throw 'Settings did not close'}
        Test-Tracking 'After close' ($x+15) ($y+35)
    }
    if($failures){throw "$failures tracking checks failed"}
} finally {
    if(!$interrupted -and $proc){$null=[PointCatPointer]::SetCursorPos($original.x,$original.y)}
    $null=[PointCatPointer]::SetThreadDpiAwarenessContext($oldDpi)
    $null=[PointCatPointer]::SetThreadExecutionState(2147483648)
    if($proc -and !$proc.HasExited){
        $ui=[PointCatPointer]::Find($proc.Id,'PointCat Settings')
        if($ui -ne [IntPtr]::Zero){$null=[PointCatPointer]::PostMessageW($ui,16,0,0)}
        $handle=[PointCatPointer]::Find($proc.Id,'PointCat')
        if($handle -ne [IntPtr]::Zero){$null=[PointCatPointer]::PostMessageW($handle,16,0,0)}
        if(!$proc.WaitForExit(4500)){throw 'Test copy still running'}
    }
}
