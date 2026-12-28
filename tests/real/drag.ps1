<#
.SYNOPSIS
Super and the left button with a fast mouse, on the desktop of a real PC where the kit is installed and running.
.DESCRIPTION
Whoever looks after that PC starts it there, in Windows PowerShell on that desktop, without an administrator's rights, when nobody sits at it.
It opens one window of its own, takes it to an empty workspace, holds Super and the left button on it and moves the mouse round, a thousand steps a second. At each step it asks Windows where the mouse
is and where the window is: nobody but this may move the mouse, and the window has to come along and to stand where the mouse stops. Then it lets go, closes its window and goes back.
How far behind the window was is said and not judged. The first real key, click or movement ends it, and that is NO RESULT. Of somebody's own windows it keeps nothing.
#>
param([Parameter(Mandatory)][string]$Zip, [Parameter(Mandatory)][string]$Out, [Parameter(Mandatory)][string]$Place, [Parameter(Mandatory)][string]$By,
  [string]$Data = "$env:LOCALAPPDATA\Winmakase", [string]$Signature = 'winmakase',
  [double]$Seconds = 3, [double]$Turns = 2, [switch]$Up, [switch]$Alone) # rounds a second; -Up: the other way round; -Alone: without our own look at who touches the mouse, which costs time at each step
$ErrorActionPreference = 'Stop'; . "$PSScriptRoot/result.ps1"; if (Test-Path "$Out/result.json") { throw "$Out has a result already: every run gets a new folder" }
$began = [Diagnostics.Stopwatch]::StartNew(); $checks = New-Object Collections.ArrayList; $none = ''; $at = 0; $was = 0; $own = $false
Add-Type -Path $(if (Test-Path "$PSScriptRoot/Desk.cs") { "$PSScriptRoot/Desk.cs" } else { "$PSScriptRoot/../sandbox/guest/Desk.cs" })
Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing -Path "$PSScriptRoot/Somebody.cs", "$PSScriptRoot/Mine.cs"
Add-Type @'
using System; using System.Runtime.InteropServices; using System.Threading;
// The hand. It moves the mouse to exact places, so that the settings for its speed change nothing, and looks at every step where Windows has the mouse and the window.
public static class Hand {
  [StructLayout(LayoutKind.Sequential)] struct P { public int X, Y; } [StructLayout(LayoutKind.Sequential)] struct R { public int L, T, Ri, B; }
  [DllImport("user32")] static extern bool GetCursorPos(out P p); [DllImport("user32")] static extern bool GetWindowRect(IntPtr h, out R r); [DllImport("user32")] static extern int GetSystemMetrics(int i);
  [DllImport("user32")] static extern void mouse_event(uint f, int x, int y, uint d, UIntPtr e); [DllImport("user32")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr c); [DllImport("winmm")] static extern uint timeBeginPeriod(uint ms);
  static void To(int x, int y) { mouse_event(0xC001, (int)Math.Ceiling((x - GetSystemMetrics(76)) * 65536.0 / GetSystemMetrics(78)), (int)Math.Ceiling((y - GetSystemMetrics(77)) * 65536.0 / GetSystemMetrics(79)), 0, UIntPtr.Zero); }
  public static int Steps, Pushed, Behind, Places, End = -1, OffX, OffY, Left; public static double Speed, Most; public static string Push = "", Was = "", Jump = ""; public static double[] Late = new double[0];
  public static void Lift() { mouse_event(4, 0, 0, 0, UIntPtr.Zero); }
  public static int Stuck0, Stuck; public static double Took0, Took; public static double Bare, Slow; // steps a second without Super and the button, and the longest that Windows took for one step then, in ms
  public static void Free(long window, double seconds, double turns, int rx, int ry) {
    var t = new Thread(delegate() { SetThreadDpiAwarenessContext(new IntPtr(-4)); R w; GetWindowRect(new IntPtr(window), out w); int gx = (w.L + w.Ri) / 2, gy = (w.T + w.B) / 2, n = 0; double next = 0, f = 2 * Math.PI * turns / 1000; var c = System.Diagnostics.Stopwatch.StartNew();
      while (c.Elapsed.TotalSeconds < seconds) { while (c.Elapsed.TotalMilliseconds < next) Thread.SpinWait(50); double at = c.Elapsed.TotalMilliseconds; next = at + 1; To(gx - rx + (int)Math.Round(rx * Math.Cos(f * at)), gy + (int)Math.Round(ry * Math.Sin(f * at))); double k = c.Elapsed.TotalMilliseconds - at; Took0 += k; if (k > 8) Stuck0++; Slow = Math.Max(Slow, k); n++; } Bare = n / seconds; Took0 /= n; });
    t.IsBackground = true; t.Priority = ThreadPriority.Highest; timeBeginPeriod(1); t.Start(); t.Join();
  }
  // Round and round for so many seconds, with the button down. It stays down at the end.
  public static void Round(long window, double seconds, double turns, int rx, int ry) {
    var t = new Thread(delegate() { SetThreadDpiAwarenessContext(new IntPtr(-4)); var h = new IntPtr(window); R w; GetWindowRect(h, out w); int gx = (w.L + w.Ri) / 2, gy = (w.T + w.B) / 2, wx = w.L, wy = w.T; To(gx, gy); Thread.Sleep(300);
      mouse_event(2, 0, 0, 0, UIntPtr.Zero); Thread.Sleep(150); GetWindowRect(h, out w); Jump = (w.L - wx) + "," + (w.T - wy); wx = w.L; wy = w.T; // a tile is taken up by its middle, as in Hyprland
      var late = new System.Collections.Generic.List<double>(); int x = gx, y = gy, lx = wx, ly = wy; double sum = 0; var c = System.Diagnostics.Stopwatch.StartNew(); double next = 0, f = 2 * Math.PI * turns / 1000; P p; var xs = new System.Collections.Generic.List<int>(); var ys = new System.Collections.Generic.List<int>(); xs.Add(x); ys.Add(y); int seen = 0;
      while (c.Elapsed.TotalSeconds < seconds) {
        while (c.Elapsed.TotalMilliseconds < next) Thread.SpinWait(50); double at = c.Elapsed.TotalMilliseconds; next = at + 1;
        GetCursorPos(out p); int i = xs.Count - 1, to = Math.Max(0, i - 100); while (i >= to && (Math.Abs(p.X - xs[i]) > 1 || Math.Abs(p.Y - ys[i]) > 1)) i--;
        // It may be some steps behind, but never go back and never be where the hand has not been.
        if (i < to || i < seen) { Pushed++; if (Pushed <= 5) Push += " by " + (p.X - x) + "," + (p.Y - y) + " after " + (int)at + " ms" + (i < to ? "" : ", " + (seen - i) + " steps back") + ";"; } else { seen = i; Behind = Math.Max(Behind, xs.Count - 1 - i); }
        GetWindowRect(h, out w); if (w.L != lx || w.T != ly) { Places++; lx = w.L; ly = w.T; }
        double v = f * Math.Sqrt(Math.Pow(rx * Math.Sin(f * at), 2) + Math.Pow(ry * Math.Cos(f * at), 2)), ox = (w.L - wx) - (x - gx), oy = (w.T - wy) - (y - gy); if (at > 200) late.Add(Math.Sqrt(ox * ox + oy * oy) / v); sum += v; Steps++;
        x = gx - rx + (int)Math.Round(rx * Math.Cos(f * at)); y = gy + (int)Math.Round(ry * Math.Sin(f * at)); xs.Add(x); ys.Add(y); double b4 = c.Elapsed.TotalMilliseconds; To(x, y); b4 = c.Elapsed.TotalMilliseconds - b4; Took += b4; if (b4 > 8) Stuck++; Most = Math.Max(Most, b4);
      }
      Took /= Steps; Speed = sum / Steps * 1000; Late = late.ToArray(); Array.Sort(Late); var e = System.Diagnostics.Stopwatch.StartNew();
      while (e.ElapsedMilliseconds < 1000) { GetWindowRect(h, out w); OffX = (w.L - wx) - (x - gx); OffY = (w.T - wy) - (y - gy); if (Math.Abs(OffX) <= 1 && Math.Abs(OffY) <= 1) { End = (int)e.ElapsedMilliseconds; break; } Thread.Sleep(1); }
      GetWindowRect(h, out w); Was = (w.Ri - w.L) + "x" + (w.B - w.T) + " at " + w.L + "," + w.T + ", the mouse at " + x + "," + y + ", pressed at " + gx + "," + gy; Thread.Sleep(400); GetCursorPos(out p); Left = Math.Abs(p.X - x) + Math.Abs(p.Y - y); GetWindowRect(h, out w); OffX = (w.L - wx) - (x - gx); OffY = (w.T - wy) - (y - gy); });
    t.IsBackground = true; t.Priority = ThreadPriority.Highest; timeBeginPeriod(1); t.Start(); t.Join();
  }
}
'@
function Check([string]$Name, $Pass, $Value = '') { [void]$checks.Add([ordered]@{ name = $Name; pass = [bool]$Pass; value = "$Value" }); "$(if ($Pass) { 'PASS' } else { 'FAIL' }) $($Name): $Value" | Out-Host }
function Untouched { if ([Somebody]::Did) { throw "STOPPED: somebody $([Somebody]::Did)" }; if ([Desk]::InputDesktop() -ne 'Default') { throw 'STOPPED: the PC is locked or has no screen' } }
function Until([double]$Seconds, [scriptblock]$Do) { $w = [Diagnostics.Stopwatch]::StartNew(); while ($w.Elapsed.TotalSeconds -lt $Seconds) { if (& $Do) { return [int]$w.ElapsedMilliseconds }; Untouched; Start-Sleep -Milliseconds 5 }; -1 }
function Shown { try { [int]([Desk]::Request($pipe, 'j/activeworkspace') | ConvertFrom-Json).id } catch { 0 } }
# Whose the window in front is. Of somebody else's nothing is said but that it is not ours.
function In-Front { $w = [Desk]::Describe([Desk]::GetForegroundWindow()); if ($w.Process -eq $PID) { 'mine' } elseif ($w.Process -in $shell -and $w.H -gt 60) { 'the menu' } elseif ($w.Process -in $shell -or $w.Process -eq $p[0].Id -or $w.Class -in 'Progman', 'WorkerW', 'Shell_TrayWnd', '') { 'nobody' } else { 'another' } }
function Key-Of([int]$Space) { 0x30 + $Space % 10 }
# On an empty workspace nobody's window is in front, and there only the way back is pressed.
function Press([int[]]$Codes, [scriptblock]$Then, [string[]]$Fine = @('mine', 'the menu')) {
  Untouched; $f = In-Front; if ($f -notin $Fine) { throw "STOPPED: $(if ($f -eq 'another') { 'a window that is not ours' } else { 'nothing' }) was in front, so nothing was pressed" }; if ((Shown) -lt 1) { throw 'STOPPED: our window manager did not answer, so nothing was pressed' }
  [Desk]::Chord($Codes); Until 5 $Then
}
$down = $false; $shiftKey = 0xA0; $alt = 0xA4; $space = 0x20
try {
  # ---- The ground ----
  Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem; $z = [IO.Compression.ZipFile]::OpenRead((Resolve-Path $Zip).Path)
  try { $e = @($z.Entries | Where-Object { $_.FullName.Replace('\', '/') -match '(^|/)hypr/winmakase-hypr\.exe$' })[0]; $sum = if ($e) { $s = $e.Open(); $h = [Security.Cryptography.SHA256]::Create(); try { [BitConverter]::ToString($h.ComputeHash($s)).Replace('-', '') } finally { $s.Dispose(); $h.Dispose() } } } finally { $z.Dispose() }
  $p = @(Get-Process winmakase-hypr -ErrorAction SilentlyContinue); $runs = if ($p.Count -eq 1 -and ($exe = [Desk]::PathOf($p[0].Id))) { (Get-FileHash $exe).Hash }
  if (-not $sum) { throw 'STOPPED: there is no hypr/winmakase-hypr.exe in this zip' }; if ($runs -ne $sum) { throw "STOPPED: the winmakase-hypr.exe that runs on $Place is not this zip's: $(if ($runs) { $runs } else { 'none' }) there, $sum here" }
  $pipe = '\\.\pipe' + $Data.Substring(2) + "\run\hypr\$Signature\.socket.sock"; $shell = @(Get-Process quickshell -ErrorAction SilentlyContinue | ForEach-Object Id); if (-not $shell) { throw 'STOPPED: the bar and menu do not run' }
  $super = 0x5B # the Windows key, and no other
  # Each monitor has ten workspaces of its own, as in Omarchy (monitor-workspaces.lua). Super+9 on the one that has 21 to 30 goes to 29, so all is counted from the ten that is shown.
  $was = Shown; $ten = 10 * [int][math]::Floor(($was - 1) / 10)
  $used = @([Desk]::Request($pipe, 'j/workspaces') | ConvertFrom-Json | ForEach-Object { $_ } | ForEach-Object { [int]$_.id }); $free = @(9..1 | ForEach-Object { $ten + $_ } | Where-Object { $_ -notin $used -and $_ -ne $was })
  if ($was -lt 1 -or $free.Count -lt 2) { throw 'STOPPED: there are no two empty workspaces on this monitor' }; $a, $b = $free[0, 1]
  if (-not [Somebody]::Watch()) { throw "STOPPED: it can't see whether somebody touches the PC" }; Start-Sleep 2; Untouched
  "shown is workspace $was; $a and $b are empty and used for this" | Out-Host; $caps = [Desk]::Light(0x14)

  # ---- The hand ----
  [Mine]::Open(); $own = $true; $at = $was; if ((Until 5 { (In-Front) -eq 'mine' }) -lt 0) { throw 'STOPPED: its own window is not in front' }
  $ms = Press $super, $shiftKey, (Key-Of $a) { (Shown) -eq $a -and (In-Front) -eq 'mine' }; $at = Shown; Check 'Super+Shift and a number takes the window along to an empty workspace' ($ms -ge 0) "$ms ms"; if ($ms -lt 0) { throw 'it ends here' }
  Start-Sleep -Milliseconds 900; Untouched; $w = [Desk]::Describe([IntPtr][Mine]::Handle); if ([Desk]::At([int]($w.X + $w.W / 2), [int]($w.Y + $w.H / 2)).Process -ne $PID) { throw 'STOPPED: something lies over the middle of its window' }
  $n = [Mine]::Clicks; $rx = [int][Math]::Min(300, $w.W / 6); $ry = [int][Math]::Min(200, $w.H / 6)
  if ($Alone) { [Somebody]::NoMouse() }; $busy = [int](Get-CimInstance Win32_PerfFormattedData_PerfOS_Processor -Filter "Name='_Total'").PercentProcessorTime; [Hand]::Free([Mine]::Handle, 1, $Turns, $rx, $ry); Start-Sleep -Milliseconds 300; Untouched
  $down = $true; [Desk]::Hold($super); Start-Sleep -Milliseconds 80; [Hand]::Round([Mine]::Handle, $Seconds, $Turns, $rx, $(if ($Up) { -$ry } else { $ry })); [Hand]::Lift(); Start-Sleep -Milliseconds 60; [Desk]::LetGo($super); $down = $false; Untouched
  $l = [Hand]::Late; $of = { param($q) if ($l.Count) { [math]::Round($l[[int][math]::Floor(($l.Count - 1) * $q)], 1) } }; "NOTE $([Hand]::Steps) steps in $Seconds s, $([int][Hand]::Speed) pixels a second; the window had $([int]([Hand]::Places / $Seconds)) places a second and was behind by $(& $of 0.5) ms in the middle, $(& $of 0.95) ms at 95 of 100, $(& $of 1) ms at most. The mouse alone: $([int][Hand]::Bare) steps a second, a step took $([math]::Round([Hand]::Took0, 2)) ms, $([math]::Round([Hand]::Slow, 1)) at most, $([Hand]::Stuck0) over 8 ms; with Super and the button $([int]([Hand]::Steps / $Seconds)) steps, $([math]::Round([Hand]::Took, 2)) ms, $([math]::Round([Hand]::Most, 1)) at most, $([Hand]::Stuck) over 8 ms. The processors were $busy % busy before" | Tee-Object -Variable said | Out-Host
  Check 'the window comes along' ([Hand]::Places -gt 10 * $Seconds) $said
  Check 'nobody but the hand moves the mouse' ([Hand]::Pushed -eq 0 -and [Hand]::Left -le 1) "$([Hand]::Pushed) times of $([Hand]::Steps)$([Hand]::Push); its place was never more than $([Hand]::Behind) steps old; $([Hand]::Left) pixels off 400 ms after the last step"
  Check 'the window stands where the mouse stops' ([Hand]::End -ge 0 -and [Math]::Abs([Hand]::OffX) -le 1 -and [Math]::Abs([Hand]::OffY) -le 1) "after $([Hand]::End) ms; $([Hand]::OffX),$([Hand]::OffY) pixels off 400 ms later"
  Check 'its program hears nothing of that click' ([Mine]::Clicks -eq $n) "$([Mine]::Clicks - $n) click(s)"
  $tile = $w; $ms = Until 3 { $v = [Desk]::Describe([IntPtr][Mine]::Handle); $v.X -eq $tile.X -and $v.Y -eq $tile.Y -and $v.W -eq $tile.W -and $v.H -eq $tile.H }; $v = [Desk]::Describe([IntPtr][Mine]::Handle); Check 'let go, the only tile is in its place again, and in front' ($ms -ge 0 -and (In-Front) -eq 'mine') "$ms ms, in front: $(In-Front); it is $($v.W)x$($v.H) at $($v.X),$($v.Y) and was $($w.W)x$($w.H) at $($w.X),$($w.Y); while carried $([Hand]::Was); taken up it went by $([Hand]::Jump), to have its middle under the mouse"
  $ms = Press $super, (Key-Of $was) { (Shown) -eq $was }; $at = Shown; Check 'the workspace that was shown is shown again' ($ms -ge 0) "$ms ms"
  $null = Until 2 { -not @([Desk]::Held()).Count }; $held = @([Desk]::Held() | ForEach-Object { '0x{0:X2}' -f $_ }); Check 'no key stays down, and Caps Lock is as it was' (-not $held -and [Desk]::Light(0x14) -eq $caps) "held: $($held -join ' '); Caps Lock $([Desk]::Light(0x14)), was $caps"
} catch {
  if ("$_" -match '^STOPPED') { $none = "$_$(if ($at -and $at -ne $was) { ". The workspace that was shown is $was, and $at is shown now" })" } elseif ("$_" -ne 'it ends here') { $none = "the script itself stopped: $_, line $($_.InvocationInfo.ScriptLineNumber)" }
  # After a red key the window manager is asked for what was shown, as a key can't be trusted with it.
  elseif (-not [Somebody]::Did) { $null = [Desk]::Request($pipe, "dispatch hl.dsp.focus({ workspace = $was })") }
} finally { if ($down) { [Hand]::Lift(); [Desk]::LetGo($super) }; if ($own) { try { [Mine]::Close() } catch { } } }
$code = Write-Real $Out $Zip $Place $checks '' $none ([int]$began.Elapsed.TotalSeconds) $PSCommandPath $By; "$(@('green', 'RED', '', "NOT A RESULT: $none")[$code]), $Out"; exit $code
