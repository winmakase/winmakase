# The shell's wallpaper on Noren's backdrop: on an empty workspace, through a change of the theme and its transition, after the shell is
# started again, and after the stand-in is. After a hard kill the shell's own window is what is seen. The shell has to mark that window.
. C:\t\tiler\behind.ps1
. C:\t\hypr\tools.ps1; . $asNoren
. C:\t\tiler\apps.ps1
# The port's newest build when there is one beside the published one, as the mark is newer than that.
$qs = 'C:\t\qs\bin\quickshell.exe'; if (Test-Path C:\t\published.exe) { Copy-Item C:\t\published.exe $qs -Force } else { Copy-Item $qs C:\t\published.exe }
if (Test-Path C:\t\port\latest.exe) { Copy-Item C:\t\port\latest.exe $qs -Force }; Note 'the shell' "$((Get-FileHash $qs).Hash), $(if ((Get-FileHash $qs).Hash -eq (Get-FileHash C:\t\published.exe).Hash) { 'as published' } else { 'not published yet' })"
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Mark { [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr GetPropW(IntPtr h, string s); public static bool Has(long h) { return GetPropW(new IntPtr(h), "winmakase-wallpaper") != IntPtr.Zero; } }
'@
Add-Type @'
using System; using System.Collections.Generic; using System.Diagnostics; using System.Runtime.InteropServices; using System.Threading;
// Looks at 40 by 20 points of the screen again and again, without the bar and the taskbar, and writes down how many of them have each colour.
public static class Shares {
  [DllImport("user32")] static extern IntPtr GetDC(IntPtr h);
  [DllImport("user32")] static extern int ReleaseDC(IntPtr h, IntPtr d);
  [DllImport("gdi32")] static extern IntPtr CreateCompatibleDC(IntPtr d);
  [DllImport("gdi32")] static extern bool DeleteDC(IntPtr d);
  [DllImport("gdi32")] static extern bool DeleteObject(IntPtr o);
  [DllImport("gdi32")] static extern IntPtr SelectObject(IntPtr d, IntPtr o);
  [DllImport("gdi32")] static extern int SetStretchBltMode(IntPtr d, int m);
  [DllImport("gdi32")] static extern bool StretchBlt(IntPtr d, int x, int y, int w, int h, IntPtr s, int sx, int sy, int sw, int sh, uint op);
  [StructLayout(LayoutKind.Sequential)] struct HEAD { public int size, w, h; public short planes, bits; public int comp, image, xp, yp, used, important; }
  [DllImport("gdi32")] static extern IntPtr CreateDIBSection(IntPtr d, ref HEAD b, uint use, out IntPtr bits, IntPtr s, uint o);
  const int W = 40, H = 20; static Thread thread; static volatile bool go; static List<string> rows; static readonly object gate = new object();
  // In percent, for each of the colours.
  static int[] Look(IntPtr memory, IntPtr bits, int width, int height, int[][] colours) {
    var screen = GetDC(IntPtr.Zero); StretchBlt(memory, 0, 0, W, H, screen, 0, 60, width, height - 160, 0xCC0020); ReleaseDC(IntPtr.Zero, screen);
    var p = new int[W * H]; Marshal.Copy(bits, p, 0, p.Length); var n = new int[colours.Length];
    foreach (var c in p) for (var i = 0; i < n.Length; i++) if (Math.Abs((c >> 16 & 255) - colours[i][0]) < 14 && Math.Abs((c >> 8 & 255) - colours[i][1]) < 14 && Math.Abs((c & 255) - colours[i][2]) < 14) n[i]++;
    for (var i = 0; i < n.Length; i++) n[i] = n[i] * 100 / p.Length; return n;
  }
  static void With(Action<IntPtr, IntPtr> what) {
    var b = new HEAD { size = 40, w = W, h = -H, planes = 1, bits = 32 }; IntPtr bits; var d = CreateCompatibleDC(IntPtr.Zero); var i = CreateDIBSection(d, ref b, 0, out bits, IntPtr.Zero, 0); var old = SelectObject(d, i); SetStretchBltMode(d, 3);
    try { what(d, bits); } finally { SelectObject(d, old); DeleteObject(i); DeleteDC(d); }
  }
  public static int[] Now(int width, int height, int[][] colours) { int[] n = null; With((d, bits) => { n = Look(d, bits, width, height, colours); }); return n; }
  public static void Start(int width, int height, int[][] colours) {
    rows = new List<string>(); go = true;
    thread = new Thread(() => With((d, bits) => { var w = Stopwatch.StartNew(); var last = ""; while (go) { var s = string.Join(" ", Look(d, bits, width, height, colours)); if (s != last) { rows.Add(w.ElapsedMilliseconds + " " + s); last = s; } Thread.Sleep(5); } })) { IsBackground = true }; thread.Start();
  }
  // Each line has the milliseconds and the percents, only where something was new.
  public static string[] Stop() { go = false; thread.Join(5000); return rows.ToArray(); }
}
'@
$colours = [ordered]@{ flat = @(36, 40, 59); red = @(200, 60, 40); blue = @(60, 80, 220) }; $names = @($colours.Keys); $rgb = [int[][]]@($colours.Values | ForEach-Object { , [int[]]$_ })
New-Item -ItemType Directory -Force C:\t\run\pictures, C:\t\home\.config\omarchy\backgrounds\nord, C:\t\home\.config\omarchy\backgrounds\gruvbox | Out-Null
foreach ($n in 'red', 'blue') { $i = New-Object Drawing.Bitmap 1920, 1080; $g = [Drawing.Graphics]::FromImage($i); $c = $colours[$n]; $g.Clear([Drawing.Color]::FromArgb($c[0], $c[1], $c[2])); $g.Dispose(); $i.Save($(if ($n -eq 'blue') { 'C:\t\home\.config\omarchy\backgrounds\nord\blue.png' } else { "C:\t\run\pictures\$n.png" }), [Drawing.Imaging.ImageFormat]::Png); $i.Dispose() }
Copy-Item C:\t\home\.config\omarchy\backgrounds\nord\blue.png C:\t\home\.config\omarchy\backgrounds\gruvbox
function Share([string]$Colour) { [Shares]::Now((Width), (Height), $rgb)[$names.IndexOf($Colour)] }
function Marked { @([Desk]::Visible() | Where-Object { [Mark]::Has($_.Handle) }) }
# What the middle of the screen belongs to, and how much of the screen has that colour. Right when it is all of it.
function Seen([string]$Colour, [string]$Class) {
  $ms = Until 10 { (Share $Colour) -ge 98 }; $top = [Desk]::At([int]((Width) / 2), [int]((Height) / 2))
  [pscustomobject]@{ Ok = $ms -ge 0 -and ($top.Class -eq 'noren-backdrop') -eq ($Class -eq 'noren-backdrop'); Text = "$Colour $(Share $Colour) % after $ms ms, the plain colour $(Share 'flat') %; there: $($top.Class)" }
}
# Films a change of the theme, from the red picture to the blue one. "Bare" is for how many ms a tenth of the
# screen or more had neither: the shell's window is see-through where it draws nothing.
function Film([string]$Theme, [string]$Class) {
  [Shares]::Start((Width), (Height), $rgb); & C:\t\cmds\omarchy-theme-set.exe $Theme | Out-Null; $s = Seen 'blue' $Class; Start-Sleep 1; $rows = [Shares]::Stop(); $rows | Set-Content "$Out\theme-$Theme.txt"
  $from = -1; $bare = 0; foreach ($row in $rows) { $r = [int[]]$row.Split(' '); if ($r[2] + $r[3] -lt 90) { if ($from -lt 0) { $from = $r[0] } } elseif ($from -ge 0) { $bare += $r[0] - $from; $from = -1 } }
  [pscustomobject]@{ Seen = $s; Both = @($rows | Where-Object { $r = $_.Split(' '); [int]$r[3] -gt 2 -and [int]$r[3] -lt 98 }).Count; Bare = $bare }
}
Start-Shell | Out-Host; Start-Sleep 3
$marked = Marked; $about = ($marked | ForEach-Object { "$($_.Class) $($_.W)x$($_.H) at $($_.X),$($_.Y)" }) -join '; '
if (-not $marked) { Check 'set-up: the shell marks its wallpaper window' $false 'none is marked, so this shell is older than that'; Stop-Process -Id $shell.Id -Force; Copy-Item C:\t\published.exe $qs -Force; return }
Check 'set-up: the shell marks one window, as large as the screen' ($marked.Count -eq 1 -and $marked[0].W -eq (Width) -and $marked[0].H -eq (Height)) $about
& C:\t\cmds\omarchy-theme-bg-set.exe /t/run/pictures/red.png | Out-Null
$s = Seen 'red' 'noren-backdrop'; Shot 'red'; Check 'on an empty workspace the backdrop shows the wallpaper' $s.Ok $s.Text
$with = Film 'nord' 'noren-backdrop'; $s = $with.Seen
Check 'and so it does when the theme changes' $s.Ok $s.Text; Check 'with the change to be seen' ($with.Both -ge 2) "$($with.Both) pictures with some of both"
# A window, and the workspace empty again.
$app = Open-App 'w1' 'at=300,200,800,600'; Until 10 { (Hyprctl clients | Measure-Object).Count -eq 1 } | Out-Null; Start-Sleep 1; Hypr-Do 'hl.dsp.focus({ workspace = 2 })'
$s = Seen 'blue' 'noren-backdrop'; Check 'a window that is hidden is not to be seen for it' $s.Ok $s.Text; Close-Apps @($app); Hypr-Do 'hl.dsp.focus({ workspace = 1 })'; Start-Sleep 1
# The shell goes and comes back, with a window of another number.
$id = $shell.Id; Stop-Process -Id $id -Force; $s = Seen 'flat' 'noren-backdrop'; Shot 'no-shell'; Check 'without the shell the plain colour is back' $s.Ok "process $id was meant to end; $($s.Text)"
$was = $marked[0].Handle; Start-Shell | Out-Host; $s = Seen 'blue' 'noren-backdrop'; $now = @(Marked | ForEach-Object Handle) -join ' '
Check 'and with it back so is the wallpaper' ($s.Ok -and $now -ne "$was") "$($s.Text); window $was before and $now now"
# The stand-in is killed outright. What is seen then is the shell's own window.
$id = (Get-Process winmakase-hypr).Id; Stop-Process -Id $id -Force; Until 5 { -not (Get-Process -Id $id -ErrorAction SilentlyContinue) } | Out-Null; Start-Sleep 1
$s = Seen 'blue' 'the shell'; $left = @([Desk]::Visible() | Where-Object { $_.Class -like 'noren-*' }).Count; Shot 'killed'; Check 'killed outright, nothing of ours is left and the wallpaper is seen' ($s.Ok -and $left -eq 0) "process $id was meant to end; $left windows of ours; $($s.Text)"
# The same change with nothing of ours in the way. What the shell leaves bare is bare on the backdrop too, and no more than that.
& C:\t\cmds\omarchy-theme-bg-set.exe /t/run/pictures/red.png | Out-Null; $null = Seen 'red' 'the shell'; Start-Sleep 1; $without = Film 'gruvbox' 'the shell'
Check 'a change of the theme leaves the backdrop bare no longer than the shell leaves its own window' ($without.Seen.Ok -and $with.Bare -le $without.Bare + 200) "bare for $($with.Bare) ms on the backdrop, $($without.Bare) without us (a look takes up to 200); without us $($without.Seen.Text)"
Start-Hypr; Until 10 { [Desk]::At([int]((Width) / 2), [int]((Height) / 2)).Class -eq 'noren-backdrop' } | Out-Null; $s = Seen 'blue' 'noren-backdrop'; Check 'and started again it is on the backdrop again' $s.Ok $s.Text
Copy-Item C:\t\run\hypr\rig\hyprland.log $Out; $odd = @(Select-String -Path "$Out\hyprland.log" -Pattern 'no-wallpaper' | ForEach-Object Line); Check 'Windows never refused it' ($odd.Count -eq 0) ($odd -join '; ')
Stop-Process -Id $shell.Id -Force; Start-Sleep 1; Copy-Item C:\t\published.exe $qs -Force
