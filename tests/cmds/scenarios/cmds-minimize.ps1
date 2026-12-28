# Super+M puts the window in the dock. It is a program of ours, as bash alone took Omarchy's script a fifth of a second, and it has to leave the desktop as the script does.
# Red means: from the press of Super+M somebody still sees the window after a fifth of a second (fifteen and before: 0.23 to 1.25 s), or it is left otherwise than Omarchy's script leaves it.
# Runs once: the first press is timed by itself, as it was the slowest, and then eight more.
# Must have run: winmakase-hypr
. C:\t\hypr\tools.ps1
$name = 'omarchy-hyprland-window-minimize'; $ours = "C:\t\cmds\$name.exe"; $script = "/t/omarchy/bin/$name"; $own = 'C:\t\home\.config\omarchy\shell.json'
# From the press until another window is on the screen where it was, looked at by a thread of its own, as sending the keys takes its time too. Noren puts a hidden window under the others and does not have Windows hide it.
Add-Type @'
using System; using System.Diagnostics; using System.Runtime.InteropServices; using System.Threading;
public static class Sight {
  [StructLayout(LayoutKind.Sequential)] struct Point { public int X, Y; }
  [DllImport("user32")] static extern IntPtr WindowFromPoint(Point p); [DllImport("user32")] static extern IntPtr GetAncestor(IntPtr h, uint what);
  static Thread looks; static double ms;
  public static void Watch(long h, int x, int y) { ms = -1; var at = new Point { X = x, Y = y }; var ready = new ManualResetEvent(false); looks = new Thread(() => { var c = Stopwatch.StartNew(); ready.Set(); while (c.ElapsedMilliseconds < 5000) { if (GetAncestor(WindowFromPoint(at), 2) != new IntPtr(h)) { ms = c.Elapsed.TotalMilliseconds; return; } Thread.Sleep(1); } }); looks.Start(); ready.WaitOne(); }
  public static double Gone() { looks.Join(); return Math.Round(ms); }
}
'@
function All { @(Hyprctl clients | ForEach-Object { $_ }) }
function State { $m = @(Hyprctl monitors | ForEach-Object { $_ })[0]; $p = [Windows.Forms.Cursor]::Position; "$(@(All | Sort-Object title | ForEach-Object { "$($_.title) on $($_.workspace.name) at $($_.at -join ',') $($_.size -join 'x') [$(@($_.tags | Sort-Object) -join ' ')]" }) -join '; '); in front: $((Hyprctl activewindow).title); shown: $($m.activeWorkspace.name) and '$($m.specialWorkspace.name)'; the pointer at $($p.X),$($p.Y)" }
function Rests { At-Rest { State } 300 }
# As the dock does it (Dock.qml, bringForward), and then the mark that it leaves is taken off, so that each round begins with the same.
function Back([string]$To = '1') {
  $it = "window = ""address:$((Client 'goes').address)"""; if ((Hyprctl monitors | ForEach-Object { $_ }).specialWorkspace.name) { Hypr-Do 'hl.dsp.workspace.toggle_special("scratchpad")' }
  Hypr-Do "hl.dsp.window.move({ workspace = ""$To"", $it })"; Hypr-Do 'hl.dsp.focus({ workspace = "1" })'; if ($To -eq '1') { Hypr-Do "hl.dsp.focus({ $it })" }
  foreach ($t in @((Client 'goes').tags | Where-Object { $_ -like 'omarchy-minimized*' })) { Hypr-Do "hl.dsp.window.tag({ tag = ""-$t"", $it })" }; $null = Rests
}
function Run-It([string]$Which, [string]$Address) {
  $exe, $words = if ($Which -eq 'ours') { $ours, $Address } else { 'C:\git\usr\bin\bash.exe', "$script $Address" }
  $i = New-Object Diagnostics.ProcessStartInfo $exe, $words.Trim(); $i.UseShellExecute = $false; $i.CreateNoWindow = $true; $p = [Diagnostics.Process]::Start($i); if (-not $p.WaitForExit(20000)) { $p.Kill(); throw "NOT A RESULT: $Which did not end within 20 s" }; $p.ExitCode
}
Plain-Wallpaper; Start-Hypr | Out-Host; Open-Demo 'stays' 'SteelBlue'; Open-Demo 'goes' 'DarkOrange'
Must 'set-up: two tiles, and the second has the keyboard' ((Until 5 { @(All).Count -eq 2 -and (Foreground) -eq 'goes' }) -ge 0) (State); $h = [long](Place 'goes').Handle
$x = [int]((Width) * 0.75); [Desk]::SetCursorPos($x, 500) | Out-Null; $null = Rests

# ---- How long somebody sees it ----
$times = @(foreach ($n in 0..8) { if ([Desk]::At($x, 600).Title -ne 'goes') { throw "NOT A RESULT: before press $n it is not in sight: $(State)" }; [Sight]::Watch($h, $x, 600); Press 'Super+M'; [Sight]::Gone(); $null = Until 5 { (Client 'goes').workspace.name -eq 'special:minimized' }; if ($n -eq 0) { Shot 'put-away' | Out-Null }; Back }); $rest = @($times[1..8] | Sort-Object)
Check 'nobody sees the window a fifth of a second after the first Super+M' ($times[0] -ge 0 -and $times[0] -lt 200) "$($times[0]) ms"
Check 'nor after the next eight' ($rest[0] -ge 0 -and $rest[-1] -lt 200) "$($rest -join ', ') ms"

# ---- The same as Omarchy's script ----
$there = Test-Path $ours; Check 'it is a program of the kit' $there $ours
$one = 'hl.dsp.window.tag({ tag = "+omarchy-minimized-from-7", window = "address:' + (Client 'goes').address + '" })'
$cases = [ordered]@{
  'the window in front' = @{ before = { }; address = $false; to = '1' }
  'one with an old mark' = @{ before = { Hypr-Do $one }; address = $false; to = '1' }
  'one that is named, on a workspace nobody looks at' = @{ before = { }; address = $true; to = '2' }
  'one on the scratchpad' = @{ before = { Hypr-Do 'hl.dsp.window.move({ workspace = "special:scratchpad" })' }; address = $false; to = '1' }
  'with the dock turned off' = @{ before = { $null = New-Item -ItemType Directory -Force (Split-Path $own); [IO.File]::WriteAllText($own, '{ "version": 1, "dock": { "visibility": "off" } }') }; address = $false; to = '1' }
}
if ($there) { foreach ($c in $cases.Keys) {
  $k = $cases[$c]; $end = @{}; $first = @{}
  foreach ($who in 'the script', 'ours') { Back $k.to; & $k.before; $first[$who] = Rests; $code = Run-It $who $(if ($k.address) { (Client 'goes').address }); $end[$who] = "exit $code; $(Rests)"; Remove-Item $own -ErrorAction SilentlyContinue }
  $moves = $c -notmatch 'scratchpad|turned off'; $moved = $end['ours'] -match 'goes on special:minimized'
  Check "$($c): ours leaves it as Omarchy's script does" ($first['ours'] -eq $first['the script'] -and $end['ours'] -eq $end['the script'] -and $moved -eq $moves) "$($end['ours'])$(if ($end['ours'] -ne $end['the script']) { " | the script: $($end['the script'])" })$(if ($first['ours'] -ne $first['the script']) { " | they began with another: $($first['the script']) | $($first['ours'])" })"
} }
Close-Demos
