# WHAT DID WE LEAVE BEHIND? One look before our session comes and one after it has gone: Desk-Now, and Left-Behind says what is not as it was. It needs Desk.cs and nothing else, and presses, moves and changes nothing.
# It looks at the keys that are down and Caps Lock, at programs of ours, at each monitor and its space for windows, and at every window that can be seen, Windows' own taskbars among them: whether it is there, where, how opaque, and with which styles.
# A window whose size can be changed is laid out by our window manager and stays where that put it. So only one of fixed size has to lie where it lay, and any other on some monitor. Of a window it keeps the class, never the title.
if (-not ('Behind' -as [type])) { Add-Type -ReferencedAssemblies System.Drawing @'
using System; using System.Collections.Generic; using System.Drawing; using System.Runtime.InteropServices;
public static class Behind {
  [StructLayout(LayoutKind.Sequential)] struct RECT { public int L, T, R, B; } [StructLayout(LayoutKind.Sequential)] struct MI { public int Size; public RECT All, Work; public uint Flags; } delegate bool Each(IntPtr m, IntPtr dc, IntPtr r, IntPtr x);
  [DllImport("user32")] static extern bool EnumDisplayMonitors(IntPtr dc, IntPtr r, Each f, IntPtr x); [DllImport("user32")] static extern bool GetMonitorInfoW(IntPtr m, ref MI i);
  [DllImport("user32", EntryPoint = "GetWindowLongW")] static extern int Long(IntPtr h, int i); [DllImport("user32")] static extern bool GetLayeredWindowAttributes(IntPtr h, out uint key, out byte alpha, out uint flags); [DllImport("dwmapi")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int n);
  [DllImport("user32")] static extern bool GetWindowRect(IntPtr h, out RECT r); [DllImport("user32")] static extern IntPtr MonitorFromRect(ref RECT r, uint how);
  static Rectangle As(RECT r) { return Rectangle.FromLTRB(r.L, r.T, r.R, r.B); }
  // Each monitor as Windows has it now, and the space for windows on it, from the left to the right. .NET's own list can be an old one.
  public static Rectangle[][] Monitors() {
    var all = new List<Rectangle[]>(); EnumDisplayMonitors(IntPtr.Zero, IntPtr.Zero, delegate(IntPtr m, IntPtr dc, IntPtr r, IntPtr x) { var i = new MI(); i.Size = Marshal.SizeOf(i); GetMonitorInfoW(m, ref i); all.Add(new[] { As(i.All), As(i.Work) }); return true; }, IntPtr.Zero);
    all.Sort(delegate(Rectangle[] a, Rectangle[] b) { return a[0].X != b[0].X ? a[0].X.CompareTo(b[0].X) : a[0].Y.CompareTo(b[0].Y); }); return all.ToArray();
  }
  public static bool Cloaked(long h) { int v; DwmGetWindowAttribute(new IntPtr(h), 14, out v, 4); return v != 0; }
  public static bool Fixed(long h) { return (Long(new IntPtr(h), -16) & 0x40000) == 0; }
  public static bool OnSome(long h) { RECT r; return GetWindowRect(new IntPtr(h), out r) && MonitorFromRect(ref r, 0) != IntPtr.Zero; }
  // Without what says that it is minimised, maximised or can be seen.
  public static string Styles(long h) { return string.Format("0x{0:X8} 0x{1:X8}", Long(new IntPtr(h), -16) & ~0x31000000, Long(new IntPtr(h), -20)); }
  public static int Alpha(long h) { uint k, f; byte a; return (Long(new IntPtr(h), -20) & 0x80000) != 0 && GetLayeredWindowAttributes(new IntPtr(h), out k, out a, out f) && (f & 2) != 0 ? a : 255; }
}
'@ }
# $Not: programs that don't count, such as whoever asks, and ours while they run. A key that a hand holds is up again within 2 s.
function Desk-Now([int[]]$Not = @()) {
  $all = @{}; foreach ($w in [Desk]::Visible()) {
    if ([int]$w.Process -in $Not -or $w.W -le 1 -or $w.H -le 1 -or [Behind]::Cloaked($w.Handle)) { continue }; $h = $w.Handle
    $all[$h] = [pscustomobject]@{ Class = $w.Class; At = "$($w.W)x$($w.H) at $($w.X),$($w.Y)"; Fixed = [Behind]::Fixed($h); OnSome = [Behind]::OnSome($h); Alpha = [Behind]::Alpha($h); Styles = [Behind]::Styles($h) }
  }
  $down = @([Desk]::Held()); $w = [Diagnostics.Stopwatch]::StartNew(); while ($down.Count -and $w.Elapsed.TotalSeconds -lt 2) { Start-Sleep -Milliseconds 20; $held = @([Desk]::Held()); $down = @($down | Where-Object { $_ -in $held }) }
  $ours = @{}; Get-Process | Where-Object { $_.Id -notin $Not -and ($_.Name -match '^(winmakase|noren)' -or $_.Name -in 'quickshell', 'qs', 'hyprctl' -or [Desk]::PathOf($_.Id) -match '\\Winmakase\\') } | ForEach-Object { $ours[$_.Id] = $_.Name }
  [pscustomobject]@{
    Keys = @($down | ForEach-Object { '0x{0:X2}' -f $_ }) -join ' '; Caps = [Desk]::Light(0x14); Windows = $all; Ours = $ours
    Monitors = @([Behind]::Monitors() | ForEach-Object { "$($_[0].Width)x$($_[0].Height) at $($_[0].X),$($_[0].Y), for windows $($_[1].Width)x$($_[1].Height) at $($_[1].X),$($_[1].Y)" }) -join ' ; '
  }
}
# Explorer destroys the secondary taskbars when the keeper disables them. Compare
# the full set of visible bars after restoration, including repeats, without their old handles.
function Secondary-Bars($Desk) {
  @($Desk.Windows.Values | Where-Object { $_.Class -eq 'Shell_SecondaryTrayWnd' } | ForEach-Object {
    "$($_.At), on screen $($_.OnSome), fixed $($_.Fixed), opacity $($_.Alpha), styles $($_.Styles)"
  } | Sort-Object) -join ' ; '
}
# What is another than it was, a line for each: "keys", "programs", "monitors" or "windows" in front, and what. Nothing when all is as it was.
function Left-Behind($Was, $Now) {
  if ($Now.Keys) { "keys: $($Now.Keys) down" }; if ($Now.Caps -ne $Was.Caps) { "keys: Caps Lock is $($Now.Caps), was $($Was.Caps)" }; if ($Now.Monitors -ne $Was.Monitors) { "monitors: $($Now.Monitors), were $($Was.Monitors)" }
  $still = @($Now.Ours.Keys | Where-Object { -not $Was.Ours[$_] } | ForEach-Object { $Now.Ours[$_] } | Sort-Object); if ($still.Count) { "programs: $($still -join ', ') of ours still run" }
  $oldBars = Secondary-Bars $Was; $newBars = Secondary-Bars $Now
  if ($oldBars -ne $newBars) { "windows: Shell_SecondaryTrayWnd now [$newBars], before [$oldBars]" }
  foreach ($h in $Was.Windows.Keys) {
    if ($Was.Windows[$h].Class -eq 'Shell_SecondaryTrayWnd') { continue }
    $a = $Was.Windows[$h]; $b = $Now.Windows[$h]; $who = "windows: $($a.Class) $($a.At)"; if (-not $b) { "$who is gone"; continue }
    if ($a.OnSome -and -not $b.OnSome) { "$who is on no monitor, at $($b.At)" } elseif ($a.Fixed -and $b.At -ne $a.At) { "$who is $($b.At) now" }
    if ($b.Alpha -ne $a.Alpha) { "$who has the opacity $($b.Alpha), had $($a.Alpha)" }; if ($b.Styles -ne $a.Styles) { "$who has the styles $($b.Styles), had $($a.Styles)" }
  }
}
