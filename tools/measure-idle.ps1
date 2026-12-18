<#
Run from a local checkout on an interactive Windows desktop after a release build.
Input is posted to this test's showcase window only. Do not cover or resize it.
#>
param(
    [string]$Exe = "target/release/showcase.exe",
    [ValidateRange(1, 60)][int]$Seconds = 3,
    [switch]$Check
)
$ErrorActionPreference = 'Stop'
if (-not ('GlassProbe' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class GlassProbe {
    [StructLayout(LayoutKind.Sequential)] public struct Point { public int x, y; }
    [StructLayout(LayoutKind.Sequential)] public struct Bounds { public int x0, y0, x1, y1; }
    [DllImport("user32.dll")] static extern bool GetCursorPos(out Point point);
    static Point anchor;
    public static bool Still() {
        return GetCursorPos(out var p) && anchor.x == p.x && anchor.y == p.y;
    }
    public static void Mark() { GetCursorPos(out anchor); }
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr window, out Bounds rect);
    [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(Point point);
    [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr window, IntPtr after, int x, int y, int w, int h, uint flags);
    public static bool UnderCursor(IntPtr window) {
        return GetCursorPos(out var p) && WindowFromPoint(p) == window;
    }
    public static void Position(IntPtr window) {
        // Windows sends WM_MOUSELEAVE after each simulated move if the real
        // cursor is elsewhere. Position only this window, never move the cursor.
        if (GetCursorPos(out var p) && GetWindowRect(window, out var b)) {
            SetWindowPos(window, new IntPtr(-1), p.x - (b.x1-b.x0)/2, p.y - (b.y1-b.y0)/2, 0, 0, 0x11);
        }
    }
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr window);
    [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr window, uint msg, IntPtr w, IntPtr l);
}
'@
}
[GlassProbe]::Mark()
Start-Sleep -Seconds 2
if (![GlassProbe]::Still()) { throw 'Mouse in use. Retry with a stationary cursor.' }
$trace = Join-Path ([IO.Path]::GetTempPath()) ("rust-glass-" + [guid]::NewGuid() + ".log")
$start = [Diagnostics.ProcessStartInfo]::new((Resolve-Path $Exe).Path)
$start.UseShellExecute = $false
$start.WorkingDirectory = [IO.Path]::GetTempPath()
$start.Environment['RUST_GLASS_TRACE'] = $trace
$start.Environment['RUST_GLASS_SHOWCASE_DIR'] = $trace + '.settings'
$proc = [Diagnostics.Process]::Start($start)
$counters = @()
try {
    for ($i=0; $i -lt 150 -and $proc.MainWindowTitle -ne 'rust-glass showcase' -and !$proc.HasExited; $i++) {
        Start-Sleep -Milliseconds 100
        $proc.Refresh()
    }
    $window = $proc.MainWindowHandle
    if ($window -eq [IntPtr]::Zero -or $proc.MainWindowTitle -ne 'rust-glass showcase') { throw "Showcase window unavailable" }
    Start-Sleep -Milliseconds 1200
    if (![GlassProbe]::Still()) { throw 'Mouse in use. Skipping the probe.' }
    [GlassProbe]::Position($window)
    Start-Sleep -Milliseconds 400
    if (![GlassProbe]::UnderCursor($window)) { throw 'Showcase must be under cursor' }
    $scale = [GlassProbe]::GetDpiForWindow($window) / 96.0
    if ($scale -le 0) { throw "Invalid showcase DPI" }
    function Send-GlassMove([int]$x, [int]$y) {
        $point = ([int]($y * $scale) -shl 16) -bor [int]($x * $scale)
        if (![GlassProbe]::PostMessageW($window, 0x0200, 0, $point)) { throw 'Pointer post failed' }
    }
    function Get-GlassFrames {
        return @(Select-String -Path $trace -Pattern '^t=.* frame ui ').Count
    }
    Start-Sleep -Seconds 2
    if ((Get-GlassFrames) -eq 0) { throw 'No present trace' }
    try {
        $category = [Diagnostics.PerformanceCounterCategory]::new('GPU Engine')
        foreach ($instance in $category.GetInstanceNames()) {
            if ($instance -like "pid_$($proc.Id)_*engtype_3D") {
                $counters += [Diagnostics.PerformanceCounter]::new('GPU Engine','Utilization Percentage',$instance)
            }
        }
    } catch { Write-Warning "GPU counters unavailable. $_" }
    $failed = @()
    foreach ($case in 'stationary','background','one row','cross rows') {
        $row = $case -in 'one row','cross rows'
        $y = if ($row) { 116 } else { 5 }
        $x = if ($row) { 60 } else { 320 }
        Send-GlassMove $x $y
        Start-Sleep -Milliseconds 1300
        $frames = Get-GlassFrames
        $proc.Refresh()
        $cpu = $proc.TotalProcessorTime
        foreach ($counter in $counters) { $null = $counter.NextValue() }
        $clock = [Diagnostics.Stopwatch]::StartNew()
        $moves = 0
        while ($clock.Elapsed.TotalSeconds -lt $Seconds) {
            if (![GlassProbe]::Still()) { throw 'Physical pointer moved. Discarding this run.' }
            if ($case -ne 'stationary') {
                $dy = if ($case -eq 'cross rows') { 40 * ([int]($moves / 30) % 2) } else { 0 }
                Send-GlassMove ($x + ($moves % 90)) ($y + $dy)
                $moves++
            }
            Start-Sleep -Milliseconds 8
        }
        $proc.Refresh()
        if ($proc.HasExited) { throw 'Showcase closed early' }
        if (![GlassProbe]::UnderCursor($window)) { throw 'Cursor left showcase' }
        $count = (Get-GlassFrames) - $frames
        $gpu = if ($counters.Count) {
            [math]::Round((($counters | ForEach-Object { $_.NextValue() }) | Measure-Object -Sum).Sum, 3)
        }
        [pscustomobject]@{
            Case = $case
            Scale = $scale
            Moves = $moves
            Presents = $count
            CPUms = [math]::Round(($proc.TotalProcessorTime - $cpu).TotalMilliseconds, 1)
            WS_MiB = [math]::Round($proc.WorkingSet64 / 1MB, 1)
            GPU3D_pct = $gpu
        }
        if (($case -eq 'cross rows') -ne ($count -gt 0)) { $failed += $case }
    }
    if (Select-String -Path $trace -Pattern '(press|release|scroll|key) to present' -Quiet) { throw 'Additional input detected. Discarding this run.' }
    if ($Check -and $failed.Count) { throw "Unexpected frame activity in $failed" }
} finally {
    foreach ($counter in $counters) { $counter.Dispose() }
    if (!$proc.HasExited) { $null = $proc.CloseMainWindow(); $null = $proc.WaitForExit(5000) }
    $proc.Dispose()
    Write-Host "Trace $trace"
}
