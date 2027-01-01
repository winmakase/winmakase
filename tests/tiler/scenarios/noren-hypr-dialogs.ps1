# Windows that open boxes of their own, and windows that go about their place themselves.
#
# A window whose message box is open takes no key, so whoever goes to it has to come out at the box: the last one, when a box has a box of
# its own or a window has two. By a workspace, by the mouse and by Alt+Tab. Each time the box is answered
# with a letter and the program says what it heard; then the first box and at last the window itself have the keyboard again.
# And a window with a search box open is minimised and comes back. Windows takes the box off the screen with it and brings it back, and nobody has opened anything then:
# who had the keyboard has it again. A box that its program hides and shows by itself is opened again, and has the keyboard as any new one.
# When the box had it, both come up at once, each in its place, and that is the row. Who hears the next letter is a note: now and then it is the window, 1 letter of 48
# on 27 December 2026 (tmp-box-1227-110728). docs/limits.md says so, and a click sets it right.
#
# In the hand: a window that its own program moves along with the mouse, and one that a program makes for the mouse to carry, as when a tab is torn off. Windows
# knows of neither, only of the moving it does itself. While the button is down such a window is the user's, and when it goes up it gets its tile.
#
# By its title bar: Windows moves such a window, and when it says that this is over the tile goes where Super and the mouse would put it. Until 27 December 2026 it went back to its place, wherever it was let go.
#
# Always on top: some programs bring their window up by turning that on and off again at once. A look that falls between the two would take a hidden window off
# its workspace, and the next one would put it on the workspace that is shown. Noren waited 100 ms for the second half. Now it asks the window for an answer,
# which it gives when it is through with what it is doing. So a window here is as long about it as it likes, twice the old wait. One that really turns it on
# is left alone as soon as it answers, and one that opens like that is so from the start.
#
# Maximised: a program that puts back what it had shows its window, is busy for a while and maximises it then. Our place for it is carried out after that, and a window that gets a place
# while it is maximised stands there and stays 'maximised' for Windows. Both kinds of frame have been red on builds before fourteen (tmp-max-1226-165134, tmp-max-1226-172645).
#
# Popped out: Super+O lets a tile float in the middle and pins it, by Omarchy's own script. From then on it is on every workspace, over everything there, also over what fills the screen, and a
# window that has the keyboard as it is pinned keeps it on the way. Super+O once more makes it a tile again. Until ffbf7a4 only what Windows itself keeps on top was pinned, so these rows are red on
# every kit before it.
#
# Into the dock: Super+M puts a window away as on Omarchy, by its own script, and what the dock does brings it back. It stays there when one of us ends and the next one starts.
#
# Its own button puts it there too, and nobody sees it come up in between. Whatever else minimises a window, it is up again at once, in its place, and the keyboard is where it was: the user
# lost a window to a key of Windows' own, as nothing here shows a minimised one. On kits before sixteen it stays down.
# And what brings one up out of the dock without the dock, its program say, brings it to the workspace that is shown. Until 71cfe69e it stayed in the dock's own workspace.
#
# Again and again: a hidden window that brings itself up by a clock of its own or as its answer to being put under. It is put under every time and never let go,
# at once the first few times and then no more than about three times a second. One that came up every 400 ms was let go once, and lay over the workspace that
# was shown from then on (noren-hypr-rises-1224-232115). A thread looks every few ms at who is to be seen in the middle of the screen, as a person would.
# Behind ours, with all that it owns: a window that owns one which is always on top is put by Windows right under those, whatever was asked, and Windows says yes. The hidden tip of a
# button is enough for it. Until 57178b30 every folder lay over all workspaces for that (tmp-under-1227-134222).
# Must have run: winmakase-hypr
# Takes long: a window that keeps coming to the top is watched four times for five seconds, and after that one box after the other opens and is answered
. C:\t\tiler\behind.ps1
. C:\t\hypr\tools.ps1; . $asNoren
. C:\t\tiler\apps.ps1
$dir = 'C:\t\run\riser'; New-Item -ItemType Directory -Force $dir | Out-Null
Add-Type -OutputAssembly "$dir\riser.exe" -OutputType WindowsApplication -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition @'
using System; using System.Drawing; using System.IO; using System.Runtime.InteropServices; using System.Windows.Forms;
// riser <title> <color> <file it reads what to do from: "clock 400", "answer 30" or "rest">, or riser <title> <color> maximises <"usual", or "bare": it draws its whole frame itself, as a browser does>
class Riser : Form {
  [DllImport("user32")] static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int t, uint flags);
  string file, does = "rest"; int ms, ups; bool own, bare; Timer beat = new Timer(), late = new Timer();
  void Up() { own = true; SetWindowPos(Handle, new IntPtr(-1), 0, 0, 0, 0, 0x13); SetWindowPos(Handle, new IntPtr(-2), 0, 0, 0, 0, 0x13); own = false; File.WriteAllText(file + ".ups", (++ups).ToString()); }
  Riser(string[] a) {
    Text = a[0]; BackColor = Color.FromName(a[1]); Size = new Size(700, 500); if (a.Length != 3) return; file = a[2]; beat.Tick += delegate { Up(); }; late.Tick += delegate { late.Stop(); if (does == "answer") Up(); };
    var read = new Timer { Interval = 20 }; read.Tick += delegate { string s; try { using (var r = new StreamReader(new FileStream(file, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete))) s = r.ReadToEnd().Trim(); } catch (IOException) { return; } if (s == "" || s == does + " " + ms || s == "rest" && does == "rest") return; var p = s.Split(' '); does = p[0]; ms = p.Length > 1 ? int.Parse(p[1]) : 0; ups = 0; beat.Stop(); late.Stop(); if (does == "clock") { beat.Interval = ms; beat.Start(); } if (does != "rest") Up(); }; read.Start();
  }
  [StructLayout(LayoutKind.Sequential)] struct Pos { public IntPtr h, after; public int x, y, w, t; public uint flags; }
  // Somebody else has put it somewhere else in the order.
  protected override void WndProc(ref Message m) { if (bare && m.Msg == 0x83 && m.WParam != IntPtr.Zero) { m.Result = IntPtr.Zero; return; } base.WndProc(ref m); if (m.Msg == 0x47 && does == "answer" && !own && (((Pos)Marshal.PtrToStructure(m.LParam, typeof(Pos))).flags & 4) == 0) { if (ms == 0) BeginInvoke(new MethodInvoker(Up)); else { late.Stop(); late.Interval = ms; late.Start(); } } }
  // Its window is shown, and for a while it hears nothing: so do programs that put back what they had.
  [STAThread] static void Main(string[] a) {
    if (a[0] == "limited") { Application.Run(new Limited(a[1])); return; }
    var f = new Riser(a); if (a.Length == 4) { f.bare = a[3] == "bare"; f.Show(); System.Threading.Thread.Sleep(1500); f.WindowState = FormWindowState.Maximized; f.Text += " full"; } Application.Run(f);
  }
}
// A normal resizable window that accepts only a small size until maximised.
// React to the second actual placement, independently of the speed of the guest.
class Limited : Form {
  [DllImport("user32")] static extern bool IsZoomed(IntPtr h);
  int asks;
  bool own;
  public Limited(string receipt) {
    Text = "limited"; Size = new Size(400, 500);
    // Placement uses SWP_NOSENDCHANGING, so react to the actual resize.
    Resize += delegate {
      if (own || Width <= 400 || Height <= 500 || IsZoomed(Handle)) return;
      own = true;
      Size = new Size(400, 500);
      own = false;
      if (++asks == 2) BeginInvoke(new MethodInvoker(delegate {
        own = true;
        WindowState = FormWindowState.Maximized;
        own = false;
        File.WriteAllText(receipt, IsZoomed(Handle) ? "maximised" : "missed");
      }));
    };
  }
}
'@
Add-Type @'
using System; using System.Collections.Generic; using System.Diagnostics; using System.Runtime.InteropServices; using System.Threading;
public static class Seen {
  [StructLayout(LayoutKind.Sequential)] struct P { public int x, y; } [DllImport("user32")] static extern IntPtr WindowFromPoint(P p); [DllImport("user32")] static extern IntPtr GetAncestor(IntPtr h, uint what); [DllImport("user32")] public static extern bool IsZoomed(IntPtr h);
  static volatile bool on; static Thread t; static double up, all; static int times;
  public static void Begin(IntPtr who, int x, int y) { up = all = 0; times = 0; on = true; t = new Thread(delegate() { var c = Stopwatch.StartNew(); double last = 0; bool was = false; while (on) { Thread.Sleep(2); var now = c.Elapsed.TotalMilliseconds; bool it = GetAncestor(WindowFromPoint(new P { x = x, y = y }), 2) == who; if (it) up += now - last; if (it && !was) times++; was = it; all += now - last; last = now; } }); t.Priority = ThreadPriority.Highest; t.Start(); }
  public static double[] End() { on = false; t.Join(); return new double[] { up, all, times }; }
}
'@
function At([long]$Handle) { [Desk]::Describe([IntPtr]$Handle) }
# Presses in the middle of this window, takes the mouse 400 pixels to the right in 2 s and holds it still for 1.5 s. How far the window was from where the
# mouse had it at any moment, and what was said of it, all with the button down.
function Carry($App) {
  $w = At $App.Handle; $x = $w.X + [int]($w.W / 2); $y = $w.Y + [int]($w.H / 2); [Desk]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 300
  $said = (Lets-Go).Count; [Desk]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); $h = [long](Hear $App 'CARRIES').Split(' ')[1]; Start-Sleep -Milliseconds 100; $o = At $h; $off = 0; $moves = 0
  for ($n = 1; $n -le 40; $n++) { [Desk]::SetCursorPos($x + 10 * $n, $y + 2 * $n) | Out-Null; Start-Sleep -Milliseconds 45; $a = At $h; $d = [math]::Abs($a.X - $o.X - 10 * $n) + [math]::Abs($a.Y - $o.Y - 2 * $n); if ($d -gt 15) { $moves++; $off = [math]::Max($off, $d) } } # a step is 12: one behind is a busy PC (noren-hypr-dialogs-1226-091422), and whoever pulls it back to its tile has it further off
  Start-Sleep -Milliseconds 1500; $a = At $h; $end = [math]::Abs($a.X - $o.X - 400) + [math]::Abs($a.Y - $o.Y - 80); $odd = (Lets-Go).Count - $said; Shot "held-$($App.Name)"
  [Desk]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); $null = Hear $App 'LET GO'
  [pscustomobject]@{ Handle = $h; Off = $moves; Far = $off; End = $end; Odd = $odd; Size = "$($a.W)x$($a.H)" }
}
function Told($Carried) { "away from the mouse at $($Carried.Off) of 40 steps, by up to $($Carried.Far) pixels, and by $($Carried.End) when it was held still; $($Carried.Odd) odd lines meanwhile" }
# Every client is a tile, and no two lie over each other.
function All-Tiles([int]$Many) {
  $c = @(Hyprctl clients | ForEach-Object { $_ }); if ($c.Count -ne $Many -or @($c | Where-Object floating).Count) { return $false }
  for ($n = 0; $n -lt $Many; $n++) { for ($m = 0; $m -lt $n; $m++) { if ([math]::Min($c[$n].at[0] + $c[$n].size[0], $c[$m].at[0] + $c[$m].size[0]) -gt [math]::Max($c[$n].at[0], $c[$m].at[0]) -and [math]::Min($c[$n].at[1] + $c[$n].size[1], $c[$m].at[1] + $c[$m].size[1]) -gt [math]::Max($c[$n].at[1], $c[$m].at[1])) { return $false } } }
  $true
}
function Tiles { (Hyprctl clients | ForEach-Object { $_ } | ForEach-Object { "$($_.at -join ',') $($_.size -join 'x')$(if ($_.floating) { ' floating' })" }) -join '; ' }
function Client-Of([string]$Title) { Hyprctl clients | ForEach-Object { $_ } | Where-Object { $_.title -eq $Title } }
function Where-Is([string]$Title) { $c = Client-Of $Title; "workspace $($c.workspace.name), pinned $($c.pinned), floating $($c.floating), at $($c.at -join ',') $($c.size -join 'x'), for Windows $($p = Place $Title; "$($p.X),$($p.Y) $($p.W)x$($p.H)")" }
function Log-Lines { @(Get-ChildItem C:\t\home\.local\state\winmakase\logs\hypr-*.log | Sort-Object CreationTime | Get-Content) }
# What is said of a window that went wrong. A place that is given up has a line of its own kind.
function Odd-In($Lines) { $Lines | ForEach-Object { if ($_ -match ' what=(\S+)') { $Matches[1] } elseif ($_ -match ' noren-(gave-up) ') { $Matches[1] } } }
function Lets-Go { @(Odd-In (Log-Lines)) -match '^(let-go|gave-up|not-moved|moved-by-itself)$' }
# A new one for each arm: one that has been let go in an arm would make no more calls in the next.
function New-Riser {
  if ($script:one) { Stop-Process -Id $script:one.Id -Force; if ((Until 5 { -not (Client-Of 'riser') }) -lt 0) { throw 'NOT A RESULT: the last riser is still there' } }; [IO.File]::WriteAllText("$dir\do.txt", 'rest'); Settled { $script:one = Start-Process "$dir\riser.exe" -ArgumentList 'riser', 'DarkOrange', "$dir\do.txt" -PassThru } 1 'Admit' | Out-Null; if ((Until 15 { (Active) -eq 'riser' }) -lt 0) { throw 'NOT A RESULT: the riser did not open' }
  Settled { Hypr-Do "hl.dsp.window.move({ workspace = '2', follow = false, window = 'title:^riser$' })" } | Out-Null; if ((Until 5 { (Client-Of 'riser').workspace.name -eq '2' }) -lt 0) { throw "NOT A RESULT: the riser is not on workspace 2 but: $(Where-Is 'riser')" }
  $script:was = Where-Is 'riser'; $script:riser = [IntPtr][Convert]::ToInt64((Client-Of 'riser').address, 16)
}
$env:WINMAKASE_PROFILE = '1'; Start-Hypr

# ---- In the hand ----

Settled { $script:apps = @(Open-App 'left' 'at=100,100,700,500 carries'; Open-App 'right' 'at=900,100,700,500 tears') } 2 'Admit' | Out-Null; Until 10 { All-Tiles 2 } | Out-Null; $home1 = Spot $apps[0]
$c = Carry $apps[0]; $ms = Until 5 { (Spot $apps[0]) -eq $home1 -and (All-Tiles 2) }; $spot = Spot $apps[0]; $t = Carry $apps[1]; $tiled = Until 5 { All-Tiles 3 }; Pause 1000 'what is odd may be said late'; $odd = @(Lets-Go); Shot 'after-the-hand'
Check 'a tile the mouse carries stays in the hand' ($c.Off -eq 0 -and $c.End -le 3 -and $c.Odd -eq 0) (Told $c); Check 'and is in its tile again when the button goes up' ($ms -ge 0) "$home1 before, $spot after $ms ms"
Check 'so does a window made for the mouse to carry' ($t.Off -eq 0 -and $t.End -le 3 -and $t.Odd -eq 0) "$(Told $t); $($t.Size) in the hand"; Check 'and it becomes a tile when the button goes up' ($tiled -ge 0) "after $tiled ms: $(Tiles)"
Check 'nothing odd is said of either' ($odd.Count -eq 0) ($odd -join '; '); Close-Apps $apps; Until 5 { -not @(Hyprctl clients | ForEach-Object { $_ }).Count } | Out-Null

# ---- By its title bar ----

Settled { foreach ($n in 'one', 'two', 'three') { Open-Demo $n 'SteelBlue' } } 3 'Admit' | Out-Null; Until 5 { All-Tiles 3 } | Out-Null
function Lie { ('one', 'two', 'three' | ForEach-Object { $p = Place $_; "$_ $($p.X),$($p.Y) $($p.W)x$($p.H)" }) -join '; ' }
# From this spot of the window to there. How far the window came along, and where all of them are before the button is up.
function Drag([string]$Title, [int]$Right, [int]$Down, [int]$X, [int]$Y) {
  $p = Place $Title; $a = $p.X + $Right; $b = $p.Y + $Down; [Desk]::SetCursorPos($a, $b) | Out-Null; Pause 150 'a hand gets there before it presses'; [Desk]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero)
  foreach ($n in 1..20) { Start-Sleep -Milliseconds 10; [Desk]::SetCursorPos($a + [int](($X - $a) * $n / 20), $b + [int](($Y - $b) * $n / 20)) | Out-Null }
  Pause 200 'a hand rests before it lets go'; $q = Place $Title; $script:held = @{ said = Lie; floats = [bool](Client $Title).floating }; foreach ($n in 'one', 'two', 'three') { $script:held[$n] = Place $n }; [Desk]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); "in the hand it came $($q.X - $p.X),$($q.Y - $p.Y) and was $($q.W)x$($q.H), before $($p.W)x$($p.H)"
}
function Over-One { $one, $two, $three = 'one', 'two', 'three' | ForEach-Object { Place $_ }; $three.X -eq $one.X -and $three.Y -lt $one.Y -and $two.X -gt $one.X -and $two.H -gt 1.5 * $one.H }
$was = Lie; $p = Place 'one'; $c = Drag 'three' 200 14 ($p.X + [int]($p.W / 2)) ($p.Y + [int]($p.H / 4)); $room = [math]::Abs($held.two.H - $p.H) -le 2 -and $held.two.X -gt $p.X -and $held.one.H -eq $p.H; $ms = Until 3 { (Over-One) -and (All-Tiles 3) }; Shot 'by-its-title-bar' | Out-Null
Check 'the others have the room of a tile that is dragged by its title bar before it is let go' ($room -and $held.floats) "with the button down: $($held.said), and it floats: $($held.floats); before: $was"
Check 'and it goes where it is let go' ($ms -ge 0 -and (Foreground) -eq 'three') "after $ms ms; $c; it was: $was; now: $(Lie); in front: $(Foreground)"
$was = Lie; $p = Place 'three'; $c = Drag 'three' 200 14 ($p.X + 320) ($p.Y + 90); $ms = Until 3 { (Lie) -eq $was }; Check 'let go where it was it is there again' ($ms -ge 0) "after $ms ms; $c; it was: $was; now: $(Lie)"
$p = Place 'three'; $c = Drag 'three' ($p.W - 3) ([int]($p.H / 2)) ($p.X + $p.W + 300) ($p.Y + [int]($p.H / 2)); $ms = Until 3 { (Lie) -eq $was }; $still = ($held.one.X, $held.one.Y, $held.one.H, $held.two.X, $held.two.H -join ' ') -eq (($q = Place 'one').X, $q.Y, $q.H, ($q = Place 'two').X, $q.H -join ' '); Check 'and one that is sized by its border goes back, and the others have not moved for it' ($ms -ge 0 -and $still -and $c -match 'came 0,0') "with the button down: $($held.said); after $ms ms; $c; it was: $was; now: $(Lie)"
Close-Demos; Until 5 { -not @(Hyprctl clients | ForEach-Object { $_ }).Count } | Out-Null

# ---- Always on top ----

$a = Open-App 'shown'; $h = Open-App 'hidden'; $apps = @($a, $h); $its = 'noren-try hidden'; Until 5 { @(Hyprctl clients | ForEach-Object { $_ }).Count -eq 2 } | Out-Null
Settled { Sent $h '2' } | Out-Null; $there = Until 5 { (Client-Of $its).workspace.name -eq '2' }; $hid = At-Rest { Where-Is $its } 500; $was = At-Rest { Where-Is 'noren-try shown' } 500; Must 'one is shown and one is on workspace 2' ($there -ge 0) "$was; $hid"
# Twice what Noren waited for the second half, before it asked instead.
$long = 200
$wrong = @(); foreach ($i in 1..4) { Tell $h "flip $long"; Start-Sleep -Milliseconds 400; $now = Where-Is $its; if ($now -ne $hid) { $wrong += "time $($i): $now" }; $top = [Desk]::Describe([IntPtr]$h.Handle); if ($top.Topmost) { $wrong += "time $($i): still on top" } }
Check "a hidden window that is on top for $long ms stays on its workspace" (-not $wrong) "$hid; $($wrong -join '; ')"
$p = [Desk]::Visible() | Where-Object { $_.Handle -in $a.Handle, $h.Handle } | Select-Object -First 1; Check "and is under the shown one again after $long ms" ($p.Handle -eq $a.Handle) "first from the top: $($p.Title)"
Check 'the shown one has not moved for it' ((Where-Is 'noren-try shown') -eq $was) (Where-Is 'noren-try shown')
Tell $h 'topmost on'; $ms = Until 5 { (Client-Of $its).pinned }; Check 'a hidden one that turns it on for good is on every workspace, and soon' ($ms -ge 0 -and $ms -lt 100) "after $ms ms; $(Where-Is $its)"
Tell $h 'topmost off'; $ms = Until 5 { -not (Client-Of $its).pinned }; Check 'and a tile again when it turns it off' ($ms -ge 0) "after $ms ms; $(Where-Is $its)"
$t = Open-App 'opens' 'topmost at=300,300,400,300'; $apps += $t; $ms = Until 5 { (Client-Of 'noren-try opens').pinned }; Check 'one that opens on top is so from the start' ($ms -ge 0) "after $ms ms; $(Where-Is 'noren-try opens')"
Close-Apps $apps; Until 5 { -not @(Hyprctl clients | ForEach-Object { $_ }).Count } | Out-Null

# ---- Maximises itself, late ----

$kinds = 'usual', 'bare'; $late = foreach ($kind in $kinds) { Start-Process "$dir\riser.exe" -ArgumentList $kind, 'SeaGreen', 'maximises', $kind -PassThru }
function Zoomed { @($kinds | Where-Object { $p = Place "$_ full"; -not $p -or [Seen]::IsZoomed($p.Handle) }) }
if ((Until 15 { (Client-Of 'usual full') -and (Client-Of 'bare full') }) -lt 0) { throw 'NOT A RESULT: the two that maximise themselves are not there' }
$ms = Until 5 { -not (Zoomed) -and (All-Tiles 2) }; $where = At-Rest { "$(Where-Is 'usual full'); $(Where-Is 'bare full')" } 500; $still = @(Zoomed); Shot 'maximised-itself' | Out-Null
Check 'one that maximises itself late is a tile, and Windows calls it maximised no longer' ($ms -ge 0 -and -not $still -and (All-Tiles 2)) "after $ms ms; still maximised: $($still -join ', '); $where"
$late | Stop-Process -Force; Until 5 { -not @(Hyprctl clients | ForEach-Object { $_ }).Count } | Out-Null

# Unlike the pair above this one has already refused the whole space twice.
$receipt = "$dir\limited.txt"
$limited = Start-Process "$dir\riser.exe" -ArgumentList 'limited', $receipt -PassThru
try {
  Must 'set-up: the size-limited window maximised itself after two offers' ((Until 12 { (Get-Content -LiteralPath $receipt -ErrorAction SilentlyContinue) -eq 'maximised' }) -ge 0)
  function Small-Tile {
    $w = Place 'limited'
    $w -and $w.W -gt 0 -and $w.H -gt 0 -and $w.W -le 400 -and $w.H -le 500 -and -not [Seen]::IsZoomed($w.Handle) -and (Client-Of 'limited') -and (All-Tiles 1)
  }
  $ms = Until 5 { Small-Tile }
  $where = At-Rest { Where-Is 'limited' } 500
  Shot 'limited-maximised-itself' | Out-Null
  Check 'a size-limited tile that maximises itself after two offers comes back to its small size' ($ms -ge 0 -and $script:rested -and (Small-Tile)) "after $ms ms; $where"
} finally {
  if (-not $limited.HasExited) { $limited.Kill() }
  Until 5 { -not @(Hyprctl clients | ForEach-Object { $_ }).Count } | Out-Null
}

# ---- Popped out, and a tile again ----

Settled { Open-Demo 'stays' 'SteelBlue'; Open-Demo 'pops' 'DarkOrange' } 2 'Admit' | Out-Null; $tiles = "$(Where-Is 'stays'); $(Where-Is 'pops')"
# Who can be seen in the middle of the screen, where the popped one is.
function Middle { [Desk]::At([int]((Width) / 2), [int]((Height) / 2)).Title }
Must 'two tiles, and the second has the keyboard' ((Active) -eq 'pops' -and (Foreground) -eq 'pops' -and -not (Client 'pops').floating) $tiles
Press 'Super+O'; $ms = Until 5 { $c = Client 'pops'; $c.floating -and $c.pinned }; $c = Client 'pops'; Check 'Super+O: for hyprctl it floats and is pinned' ($ms -ge 0) "after $ms ms; $(Where-Is 'pops')"
# The middle of what the taskbar leaves: no shell runs here, so it is there.
$free = [Windows.Forms.Screen]::PrimaryScreen.WorkingArea; $ms = Until 2 { $c = Client 'pops'; ($c.size -join 'x') -eq '1300x900' -and [math]::Abs($c.at[0] + 650 - $free.X - $free.Width / 2) -le 2 -and [math]::Abs($c.at[1] + 450 - $free.Y - $free.Height / 2) -le 2 -and (Middle) -eq 'pops' }
Check 'and it is 1300 by 900, in the middle and over the other tile' ($ms -ge 0) "after $ms ms; $(Where-Is 'pops'); in the middle there is '$(Middle)'; the other: $(Where-Is 'stays')"; Shot 'popped' | Out-Null
Settled { Press 'Super+2' } | Out-Null; $ms = Until 2 { (Workspace) -eq 2 -and (Middle) -eq 'pops' }; Check 'Super+2: it is in sight there too' ($ms -ge 0) "after $ms ms; workspace $(Workspace), in the middle there is '$(Middle)'"
$had = [Hyp]::Text((Place 'pops').Handle); Press 'Q'; $ms = Until 2 { [Hyp]::Text((Place 'pops').Handle) -eq "$($had)q" }; Check 'and has the keyboard, and a letter arrives' ($ms -ge 0 -and (Foreground) -eq 'pops' -and (Active) -eq 'pops') "after $ms ms; '$(Foreground)' is in front and '$(Active)' is active, its text is '$([Hyp]::Text((Place 'pops').Handle))'"
Settled { Open-Demo 'fills' 'SeaGreen' } 1 'Admit' | Out-Null; $had = Active; Press 'Super+F'; $ms = Until 3 { (Client 'fills').fullscreen -and [Desk]::At(4, 4).Title -eq 'fills' }; Pause 300 'the one that fills the screen may come over the other a moment later'
Check 'it lies over a window that fills the screen' ($ms -ge 0 -and (Middle) -eq 'pops') "full screen after $ms ms, asked of '$had'; in the middle there is '$(Middle)', in the corner, where no tile reaches, '$([Desk]::At(4, 4).Title)'"; Shot 'over-the-full-screen' | Out-Null
# The key is for the window that has the keyboard, and one that has only come along does not have it.
Settled { Press 'Super+1' } | Out-Null; Settled { Hypr-Do "hl.dsp.focus({ window = 'title:^pops$' })" } | Out-Null; Press 'Super+O'; $ms = Until 5 { "$(Where-Is 'stays'); $(Where-Is 'pops')" -eq $tiles }; Check 'Super+O once more: a tile as before' ($ms -ge 0) "after $ms ms; before: $tiles; now: $(Where-Is 'stays'); $(Where-Is 'pops')"
Settled { Press 'Super+2' } | Out-Null; Check 'and the other workspace shows it no longer' ((Workspace) -eq 2 -and (Hidden 'pops') -and (Middle) -eq 'fills') "workspace $(Workspace), in the middle there is '$(Middle)'"
Settled { Press 'Super+1' } | Out-Null; Close-Demos; Until 5 { -not @(Hyprctl clients | ForEach-Object { $_ }).Count } | Out-Null

# ---- Into the dock, and back ----

Settled { Open-Demo 'stays' 'SteelBlue'; Open-Demo 'goes' 'DarkOrange' } 2 'Admit' | Out-Null
function Both { "$(Where-Is 'stays'); $(Where-Is 'goes'); in front: $(Foreground)" }
# Where the dock looks, and the mark that the command leaves, are Omarchy's words and stand in our code: one that a newer Omarchy says otherwise is red here.
$dock = [regex]::Match([IO.File]::ReadAllText('C:\t\omarchy\shell\plugins\dock\DockModel.js'), 'MINIMIZED_WORKSPACE = "([^"]+)"').Groups[1].Value; $mark = [regex]::Match([IO.File]::ReadAllText('C:\t\omarchy\bin\omarchy-hyprland-window-minimize'), 'tag = \\"\+([\w-]+-)\$workspace').Groups[1].Value
Must 'set-up: Omarchy says where its dock looks, and with what mark' ($dock -and $mark) "'$dock', '$mark'"
function In-Dock { (Client 'goes').workspace.name -eq $dock -and (Client 'stays').size[0] -gt $half }
Must 'two tiles again, and the second has the keyboard' ((Until 5 { (Foreground) -eq 'goes' }) -ge 0) (Both); $tiles = "$(Where-Is 'stays'); $(Where-Is 'goes')"; $half = (Client 'stays').size[0]
Press 'Super+M'; $ms = Until 5 { In-Dock }; Check 'Super+M: it is where the dock looks for it, and the other tile has its room' ($ms -ge 0 -and (Hidden 'goes')) "after $ms ms; $(Both)"
$ms = Until 2 { (Foreground) -eq 'stays' }; Check 'and the keyboard' ($ms -ge 0) "after $ms ms; $(Both)"
Hypr-Do 'hl.dsp.exit()'; if ((Until 8 { -not (Get-Process winmakase-hypr -ErrorAction SilentlyContinue) }) -lt 0) { throw 'NOT A RESULT: the stand-in does not end' }
Settled { Start-Hypr } 2 'Admit' | Out-Null; $ms = Until 5 { In-Dock }; Check 'the next one of us leaves it there' ($ms -ge 0 -and (Hidden 'goes')) "after $ms ms; $(Both)"
# As a click in Omarchy's dock does it (bringForward in its Dock.qml): to the workspace that is shown, with the keyboard.
$to = "window = ""address:$((Client 'goes').address)"""; Hypr-Do "hl.dsp.window.move({ workspace = ""$(Workspace)"", $to })"; Hypr-Do "hl.dsp.focus({ $to })"
$ms = Until 5 { "$(Where-Is 'stays'); $(Where-Is 'goes')" -eq $tiles -and (Foreground) -eq 'goes' }; Check 'the dock brings it back to its tile, with the keyboard' ($ms -ge 0) "after $ms ms; $(Both); it was: $tiles"
Close-Demos; Until 5 { -not @(Hyprctl clients | ForEach-Object { $_ }).Count } | Out-Null

# ---- Its own button, and whatever else minimises it ----

Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices; using System.Threading;
public static class Low {
  public struct R { public int L, T, Right, B; } delegate void Heard(IntPtr hook, uint what, IntPtr h, int kind, int child, uint thread, uint at); struct Msg { public IntPtr h; public uint m; public IntPtr w, l; public uint t; public int x, y; }
  [DllImport("user32")] public static extern bool IsIconic(IntPtr h); [DllImport("user32")] static extern bool ShowWindowAsync(IntPtr h, int how); [DllImport("user32")] static extern bool GetWindowRect(IntPtr h, out R r); [DllImport("dwmapi")] static extern int DwmGetWindowAttribute(IntPtr h, int what, out R r, int size);
  [DllImport("user32")] static extern IntPtr SetWinEventHook(uint from, uint to, IntPtr m, Heard f, uint process, uint thread, uint flags); [DllImport("user32")] static extern int GetMessageW(out Msg m, IntPtr h, uint from, uint to);
  static Heard ear; static IntPtr who; static readonly System.Diagnostics.Stopwatch clock = System.Diagnostics.Stopwatch.StartNew(); static double down, from; public static volatile int Downs, Ups; public static double First; static readonly System.Text.StringBuilder said = new System.Text.StringBuilder(); [DllImport("user32")] static extern IntPtr GetForegroundWindow();
  public static void Down(IntPtr h) { ShowWindowAsync(h, 6); } public static void Up(IntPtr h, int how) { ShowWindowAsync(h, how); }
  // The middle of the button that minimises it: the first of the three that Windows draws. The window itself, asked what is there, goes by an older and smaller size of them.
  public static int[] Button(IntPtr h) { R all, w; if (DwmGetWindowAttribute(h, 5, out all, 16) != 0 || all.Right <= all.L || !GetWindowRect(h, out w)) return null; return new int[] { w.L + all.L + (all.Right - all.L) / 6, w.T + (all.T + all.B) / 2 }; }
  // How often Windows says that it goes down and that it comes up, how long it was down the first time, and in which order it says that and who is in front.
  public static void Begin() { new Thread(delegate() {
    ear = delegate(IntPtr hook, uint what, IntPtr h, int kind, int child, uint thread, uint at) {
      if (kind != 0) return; var it = h == who ? "it" : "0x" + h.ToInt64().ToString("x"); lock (said) said.AppendFormat("{0:0.0} {1} {2} (in front {3:x}, it is {4}); ", clock.Elapsed.TotalMilliseconds - from, what == 3 ? "in front:" : what == 0x16 ? "down:" : "up:", it, GetForegroundWindow().ToInt64(), IsIconic(who) ? "down" : "up");
      if (h != who || what == 3) return; if (what == 0x16) { Downs++; down = clock.Elapsed.TotalMilliseconds; } else { if (Ups == 0) First = clock.Elapsed.TotalMilliseconds - down; Ups++; } };
    SetWinEventHook(0x16, 0x17, IntPtr.Zero, ear, 0, 0, 0); SetWinEventHook(3, 3, IntPtr.Zero, ear, 0, 0, 0); Msg m; while (GetMessageW(out m, IntPtr.Zero, 0, 0) > 0) { }
  }) { IsBackground = true }.Start(); }
  public static void Watch(IntPtr h) { who = h; Downs = 0; Ups = 0; First = -1; from = clock.Elapsed.TotalMilliseconds; lock (said) said.Length = 0; }
  public static string Said() { lock (said) return said.ToString(); }
}
'@
[Low]::Begin(); Pause 500 'nothing tells when it listens'
function Click([int]$X, [int]$Y) { [Desk]::SetCursorPos($X, $Y) | Out-Null; Pause 100 'a hand gets there before it presses'; [Desk]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [Desk]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero) }
Settled { Open-Demo 'stays' 'SteelBlue'; Open-Demo 'goes' 'DarkOrange' } 2 'Admit' | Out-Null; $tiles = "$(Where-Is 'stays'); $(Where-Is 'goes')"; $half = (Client 'stays').size[0]
$p = Place 'goes'; $goes = [IntPtr]$p.Handle; $stays = [IntPtr](Place 'stays').Handle; $at = [Low]::Button($goes)
Must 'its title bar has a button that minimises it, and it has the keyboard' ($at -and (Foreground) -eq 'goes') "at $($at -join ','); $tiles"
[Low]::Watch($goes); Click $at[0] $at[1]; $ms = Until 5 { (In-Dock) -and (Foreground) -eq 'stays' }; Pause 1000 'it may come up later than the dock has it'; $tags = (Client 'goes').tags -join ', '
Check 'its own button puts it where Super+M does, and the other tile has its room and the keyboard' ($ms -ge 0 -and [Low]::Downs -eq 1 -and $tags -eq "$mark$(Workspace)") "after $ms ms, down $([Low]::Downs) times; tags: $tags; $(Both)"
Check 'and it does not come up in between' ([Low]::Ups -eq 0) "up $([Low]::Ups) times, the first after $([Low]::First) ms"; Shot 'by-its-button' | Out-Null
$to = "window = ""address:$((Client 'goes').address)"""; Hypr-Do "hl.dsp.window.move({ workspace = ""$(Workspace)"", $to })"; Hypr-Do "hl.dsp.focus({ $to })"
$ms = Until 5 { "$(Where-Is 'stays'); $(Where-Is 'goes')" -eq $tiles -and (Foreground) -eq 'goes' -and -not [Low]::IsIconic($goes) }; Check 'the dock brings that one back as well' ($ms -ge 0) "after $ms ms; $(Both); it was: $tiles"
# Something else than the dock brings it up, as an icon in the tray does: 9 asks for the keyboard as well, 4 does not. It is on the workspace that is shown then. In the dock's own it lay over that, and no key put it away (lane1, 27 December).
$first = Workspace
foreach ($how in @{ Code = 9; Says = 'and asks for the keyboard' }, @{ Code = 4; Says = 'and asks for nothing' }) {
  $at = [Low]::Button($goes); Click $at[0] $at[1]; Must "set-up: it is in the dock again, before its program brings it up $($how.Says)" ((Until 5 { (In-Dock) -and [Low]::IsIconic($goes) }) -ge 0) (Both)
  Settled { Hypr-Do 'hl.dsp.focus({ workspace = "7" })' } | Out-Null; [Low]::Up($goes, $how.Code)
  $ms = Until 5 { (Client 'goes').workspace.name -eq '7' -and -not [Low]::IsIconic($goes) -and -not (Hidden 'goes') }; Pause 500 'it could go back later'; $c = Client 'goes'; $over = @(Hyprctl monitors | ForEach-Object { $_.specialWorkspace.name } | Where-Object { $_ })
  Check "its program brings it up $($how.Says): it is a tile on the workspace that is shown" ($ms -ge 0 -and $c.workspace.name -eq '7' -and (Workspace) -eq '7' -and -not $c.floating -and -not $over) "after $ms ms; on $($c.workspace.name), shown is $(Workspace), over it: $($over -join ','); $(Both)"
  Hypr-Do "hl.dsp.window.move({ workspace = ""$first"", $to })"; Hypr-Do "hl.dsp.focus({ $to })"; Must 'set-up: it is back in its tile' ((Until 5 { "$(Where-Is 'stays'); $(Where-Is 'goes')" -eq $tiles -and (Foreground) -eq 'goes' }) -ge 0) "$(Both); it was: $tiles"
}
foreach ($which in @{ Name = 'goes'; Handle = $goes; Has = 'the one with the keyboard' }, @{ Name = 'stays'; Handle = $stays; Has = 'the other one' }) {
  # The last click is into the middle of the window itself. That is not its button, and until 7d0a81c2 it was taken for it: the window went into the dock.
  $p = Place $which.Name; Click ($p.X + [int]($p.W / 2)) ($p.Y + [int]($p.H / 2)); Until 2 { (Foreground) -eq $which.Name } | Out-Null; Settled { Hypr-Do "hl.dsp.focus({ $to })" } | Out-Null
  Must "$($which.Has) is up and '$('goes')' has the keyboard" (-not [Low]::IsIconic($which.Handle) -and (Foreground) -eq 'goes') (Both); [Low]::Watch($which.Handle); [Low]::Down($which.Handle)
  $null = Until 2 { [Low]::Downs }; $ms = Until 3 { "$(Where-Is 'stays'); $(Where-Is 'goes')" -eq $tiles -and (Foreground) -eq 'goes' -and -not [Low]::IsIconic($which.Handle) }; Pause 500 'what Windows does with the keyboard comes later'
  Check "$($which.Has) is minimised by something else: it comes up in its place, and the keyboard is where it was" ($ms -ge 0 -and [Low]::Downs -eq 1 -and [Low]::Ups -eq 1 -and (Foreground) -eq 'goes') "after $ms ms, down $([Low]::Downs) times and for $([math]::Round([Low]::First, 1)) ms; $(Both); it was: $tiles; it is 0x$('{0:x}' -f [long]$which.Handle); $([Low]::Said())"
  if ([Low]::IsIconic($which.Handle)) { Hypr-Do "hl.dsp.window.move({ workspace = ""$(Workspace)"", window = ""address:$((Client $which.Name).address)"" })"; Settled { Hypr-Do "hl.dsp.focus({ $to })" } | Out-Null }
}
Close-Demos; Until 5 { -not @(Hyprctl clients | ForEach-Object { $_ }).Count } | Out-Null

# ---- Again and again ----

Start-Process "$dir\riser.exe" -ArgumentList 'shown', 'SteelBlue' | Out-Null; Come-Up 'shown'
New-Riser; $stood = Where-Is 'shown'; $p = Place 'shown'; $x = $p.X + [int]($p.W / 2); $y = $p.Y + [int]($p.H / 2)
Must 'the one is shown and the riser is hidden behind it' ([Desk]::At($x, $y).Title -eq 'shown') "$stood; $was"
# One that takes no notice of us, and one that comes back at the very moment we put it down.
foreach ($does in 'clock 90', 'answer 0') {
  if ($does -ne 'clock 90') { New-Riser }; if ((Until 3 { [Desk]::At($x, $y).Title -eq 'shown' }) -lt 0) { throw "NOT A RESULT: before '$does' there is $([Desk]::At($x, $y).Title)" }
  $seconds = 5; $skip = (Log-Lines).Count; [Seen]::Begin($riser, $x, $y); [IO.File]::WriteAllText("$dir\do.txt", $does); Start-Sleep $seconds; $ups = "$(Get-Content "$dir\do.txt.ups" -ErrorAction SilentlyContinue)"; [IO.File]::WriteAllText("$dir\do.txt", 'rest'); $s = [Seen]::End()
  # Whatever it did last, it has to be under again when it is through, and soon.
  $under = Until 3 { [Desk]::At($x, $y).Title -eq 'shown' }; Start-Sleep 1; $still = [Desk]::At($x, $y).Title; $lines = @(Log-Lines | Select-Object -Skip $skip)
  $calls = @($lines | Where-Object { $_ -match ' noren-place ' } | ForEach-Object { [datetime]::ParseExact($_.Substring(0, 23), 'yyyy-MM-ddTHH:mm:ss.fff', $null) }); $most = 0; foreach ($c in $calls) { $n = @($calls | Where-Object { $_ -ge $c -and $_ -lt $c.AddSeconds(1) }).Count; if ($n -gt $most) { $most = $n } }
  $odd = @(Odd-In $lines); $now = Where-Is 'riser'
  $told = "$ups times up in $seconds s, seen $([int]$s[2]) times, for $([int](100 * $s[0] / $s[1])) of 100 parts of the time; $($calls.Count) calls, $most at most in one second; the log says: $(if ($odd) { $odd -join ', ' } else { 'nothing odd' })"
  Check "$($does): it is under again when it is through, and stays so" ($under -ge 0 -and $still -eq 'shown') "after $under ms; '$still' is to be seen a second later; $told"
  Check "$($does): it is where it was, and nobody lets it go" ($now -eq $was -and -not ($odd -match 'let-go|gave-up|refused')) "$now; the log says: $($odd -join ', ')"
  Check "$($does): no more than three calls a second, but for the first few" ($calls.Count -ge 1 -and $calls.Count -le 5 + 3 * ($seconds + 1)) "$($calls.Count) calls, $most at most in one second"
  Shot "after-$($does -replace ' ', '-')" | Out-Null
}
$skip = (Log-Lines).Count; Start-Sleep 5; $after = @(Log-Lines | Select-Object -Skip $skip | Where-Object { $_ -match ' noren-(place|focus) ' }); Check 'and when it rests, Noren asks nothing of any window: 5 s' (-not $after) "$($after.Count) calls; $($after | Select-Object -First 2)"
Check 'the one that is shown has not moved for it' ((Where-Is 'shown') -eq $stood) (Where-Is 'shown'); Must-Find { (Lets-Go) -match 'let-go' }
Stop-Process -Name riser -Force -ErrorAction SilentlyContinue; Until 5 { -not @(Hyprctl clients | ForEach-Object { $_ }).Count } | Out-Null

# ---- A box that has to be answered ----

$dir = 'C:\t\run\boxes'; New-Item -ItemType Directory -Force $dir | Out-Null
# "nested": the question belongs to the first box. "both": both belong to the window, and the first still takes keys. "off": the same, with
# the first box switched off as well while the question is there, as Windows Forms has it. "at once": the question comes with the window.
Add-Type -OutputAssembly "$dir\boxes.exe" -OutputType WindowsApplication -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition @'
using System; using System.Drawing; using System.IO; using System.Runtime.InteropServices; using System.Threading; using System.Windows.Forms;
class Boxes : Form {
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int MessageBoxW(IntPtr h, string s, string t, uint f);
  [DllImport("user32")] static extern bool EnableWindow(IntPtr h, bool on);
  static string title, kind, file; static int gap;
  static void Say(string s) { File.AppendAllText(file, s + "\r\n"); }
  static void Hears(Form f, string who) { var t = new TextBox { Dock = DockStyle.Bottom }; t.KeyPress += (s, e) => Say(who + " " + e.KeyChar); f.Controls.Add(t); }
  static void Question(IntPtr of) { Say("2 " + (MessageBoxW(of, "Really?", title + " 2", 4) == 7 ? "No" : "Yes")); }
  protected override void OnShown(EventArgs e) { if (kind == "atonce") { Update(); Thread.Sleep(gap); Question(Handle); Say("end"); Close(); } else BeginInvoke(new Action(Ask)); }
  void Ask() {
    var first = new Form { Text = title + " 1", Width = 460, Height = 260, FormBorderStyle = FormBorderStyle.FixedDialog, MinimizeBox = false, MaximizeBox = false, StartPosition = FormStartPosition.CenterScreen, KeyPreview = true, BackColor = Color.Khaki };
    Hears(first, "1"); first.KeyDown += (s, e) => { if (e.KeyCode == Keys.Enter) first.Close(); };
    if (kind == "nested") { first.Shown += (s, e) => first.BeginInvoke(new Action(() => Question(first.Handle))); first.ShowDialog(this); return; }
    var me = Handle; first.FormClosing += (s, e) => EnableWindow(me, true); EnableWindow(me, false); first.Show(this);
    if (kind == "both") Question(me); else Say("2 " + (MessageBox.Show(this, "Really?", title + " 2", MessageBoxButtons.YesNo)));
  }
  [STAThread] static void Main(string[] a) {
    title = a[0]; kind = a[1]; gap = int.Parse(a[2]); file = a[3]; Application.EnableVisualStyles(); var f = new Boxes { Text = title, Width = 700, Height = 500, BackColor = Color.SteelBlue }; Hears(f, "0"); Application.Run(f);
  }
}
'@
Add-Type @'
using System; using System.Runtime.InteropServices; using System.Text;
public static class Ear {
  [StructLayout(LayoutKind.Sequential)] struct G { public int n, f; public IntPtr active, focus, capture, menu, move, caret; public int l, t, r, b; }
  [DllImport("user32")] static extern bool GetGUIThreadInfo(uint t, ref G g);
  [DllImport("user32")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32")] static extern IntPtr GetAncestor(IntPtr h, uint f);
  [DllImport("user32")] static extern bool IsWindowEnabled(IntPtr h);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
  static string Text(IntPtr h) { var s = new StringBuilder(200); GetWindowTextW(h, s, 200); return s.ToString(); }
  static string Class(IntPtr h) { var s = new StringBuilder(200); GetClassNameW(h, s, 200); var c = s.ToString(); return c.Contains(".EDIT.") ? "text box" : c; }
  [DllImport("user32")] static extern IntPtr GetWindow(IntPtr h, uint c);
  [DllImport("user32")] static extern IntPtr GetLastActivePopup(IntPtr h);
  // What Windows' own two calls name as the box of a window.
  public static string Named(long w) { var h = new IntPtr(w); var p = GetWindow(h, 6); return "enabled popup '" + (p == IntPtr.Zero ? "" : Text(p)) + "', last active '" + Text(GetLastActivePopup(h)) + "'"; }
  // The window in front, and which control in it gets the keys.
  public static string Say() {
    var g = new G(); g.n = Marshal.SizeOf(g); var f = GetForegroundWindow(); var front = "'" + Text(f) + "'" + (IsWindowEnabled(f) ? "" : " (disabled)"); if (!GetGUIThreadInfo(0, ref g)) return front + ", not known";
    return front + ", keys to " + (g.focus == IntPtr.Zero ? "nothing" : Class(g.focus) + (Class(g.focus) == "Button" ? " " + Text(g.focus) : "") + " in '" + Text(GetAncestor(g.focus, 2)) + "'");
  }
}
'@
function Heard([string]$What) { (Until 2 { @(Get-Content $file -ErrorAction SilentlyContinue) -ccontains $What }) -ge 0 }
# Windows tells of a real movement only, and the first place it is seen at counts for nothing.
function Move-To([int]$X, [int]$Y) { foreach ($d in 2, -2) { [Desk]::SetCursorPos($X, $Y) | Out-Null; [Desk]::mouse_event(1, $d, $d, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 30 } }
# Whether this is what is in front and gets the keys, within 2 s.
function Is([string]$Want) { if ((Until 2 { [Ear]::Say() -eq $Want }) -ge 0) { '' } else { "is $([Ear]::Say()) and not $Want" } }
function Go([string]$Title) { Hypr-Do "hl.dsp.focus({ window = 'title:^$Title$' })" }
$ways = [ordered]@{
  'by Alt+Tab'               = { Press 'Alt+Tab' }
  'with its workspace'       = { Go $title; Start-Sleep -Milliseconds 300; Press 'Super+3'; Until 3 { (Workspace) -eq 3 } | Out-Null; Start-Sleep -Milliseconds 300; Press 'Super+1' }
  'by the mouse'             = { $m = Place $title; Move-To ($m.X + $m.W - 40) ($m.Y + $m.H - 60) }
}
# One window with its boxes: away from it, back to it, and the answers. What went wrong, or ''.
function Try-Way([string]$Kind, [string]$Way) {
  $script:n++; $script:title = "box$n"; $script:file = "$dir\$title.txt"; $p = Start-Process "$dir\boxes.exe" -ArgumentList $title, $Kind, 0, $file -PassThru
  try {
    if ((Until 6 { [Ear]::Say() -eq "'$title 2', keys to Button &Yes in '$title 2'" }) -lt 0) { return "the question did not come up in front: $([Ear]::Say())" }
    $own = (Place $title).Handle; if (-not $named[$Kind]) { $named[$Kind] = "with both, $([Ear]::Named($own))" }; Start-Sleep -Milliseconds 300; Move-To 5 ((Height) - 5); Go 'tile'; if ($w = Is "'tile', keys to text box in 'tile'") { return "gone away: $w" }
    Start-Sleep -Milliseconds 200
    & $ways[$Way]; if ($w = Is "'$title 2', keys to Button &Yes in '$title 2'") { if (-not $script:shown) { $script:shown = $true; Shot "deaf-$title" }; return "come back: $w" }
    Press 'N'; if (-not (Heard '2 No')) { return "the question did not hear its answer: $([Ear]::Say())" }
    if ($w = Is "'$title 1', keys to text box in '$title 1'") { return "answered: $w" }; Press 'X'; if (-not (Heard '1 x')) { return 'the first box did not hear its letter' }
    if ($named[$Kind] -notlike '*with the first*') { $named[$Kind] += "; with the first alone, $([Ear]::Named($own))" }
    Go 'tile'; if ($w = Is "'tile', keys to text box in 'tile'") { return "gone away from the first box: $w" }; Go $title; if ($w = Is "'$title 1', keys to text box in '$title 1'") { return "and back to it: $w" }
    Press 'Enter'; if ($w = Is "'$title', keys to text box in '$title'") { return "both closed: $w" }; Press 'Y'; if (-not (Heard '0 y')) { return 'the window did not hear its letter' }
    if ((Active) -ne $title) { return "the stand-in says '$(Active)' is active" }
    Go 'tile'; if ($w = Is "'tile', keys to text box in 'tile'") { return "gone away again: $w" }; Go $title; if ($w = Is "'$title', keys to text box in '$title'") { return "and back with no box open: $w" }; ''
  } finally { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue; $p.WaitForExit(2000) | Out-Null; Until 3 { -not (Client $title) } | Out-Null }
}
Open-Demo 'tile' 'DarkOrange'; Come-Up 'tile'; $script:n = 0; $script:shown = $false; $named = @{}
# Two ways back for each kind. "both" by Alt+Tab and "off" with its workspace were each red twice while nearly all others were green.
Follow-Windows
$tried = [ordered]@{ nested = 'with its workspace', 'by the mouse'; both = 'by Alt+Tab', 'with its workspace'; off = 'with its workspace', 'by the mouse' }
foreach ($kind in $tried.Keys) { foreach ($way in $tried[$kind]) { $said = Try-Way $kind $way; Check "$($kind): back $way, the last question is in front and hears its answer, then the first box, then the window" (-not $said) $said } }
foreach ($kind in $named.Keys) { Note "what Windows' own calls name as the box of the window, $kind" $named[$kind] }
$heard = 0; $bad = @(); $i = 0; $gaps = 0, 0, 0, 20, 60, 300
foreach ($gap in $gaps) {
  $i++; $title = "once$gap-$i"; $file = "$dir\$title.txt"; $p = Start-Process "$dir\boxes.exe" -ArgumentList $title, 'atonce', $gap, $file -PassThru
  if ((Until 5 { Place "$title 2" }) -lt 0) { $bad += "$gap ms: no question" } else { Start-Sleep -Milliseconds 400; $who = [Ear]::Say(); Press 'N'; if (Heard '2 No') { $heard++ } else { $bad += "$gap ms: deaf, $who" } }
  if (-not $p.WaitForExit(2000)) { Stop-Process -Id $p.Id -Force; $p.WaitForExit(2000) | Out-Null }
}
Check 'a window that asks as it opens hears its answer' ($heard -eq $gaps.Count) "$heard of $($gaps.Count)$(if ($bad) { '. ' + (($bad | Group-Object | ForEach-Object { "$($_.Count) times $($_.Name)" }) -join '; ') })"
# One letter is for it, and that has to be found there.
Go 'tile'; $null = Is "'tile', keys to text box in 'tile'"; Press 'Q'; $q = Until 3 { [Hyp]::Text((Place 'tile').Handle) -match 'q' }; Must 'set-up: a letter typed into the other window is found there' ($q -ge 0) ([Ear]::Say())
$text = [Hyp]::Text((Place 'tile').Handle); Check 'no letter went to the other window' ($text -notmatch '[nxy]') "'$text'"
Close-Demos; Until 3 { -not (Client 'tile') } | Out-Null

# ---- Minimised with a box open, and back ----

# The program does it all on a key, so that it may, as one the user has just typed into. It is alone here, so nobody else is given the keyboard meanwhile.
# F2 opens the box, F5 minimises the window for 700 ms, F6 hides the box for 500, Escape closes it.
Add-Type -OutputAssembly "$dir\one.exe" -OutputType WindowsApplication -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition @'
using System; using System.Drawing; using System.IO; using System.Windows.Forms;
class One : Form {
  static string file; Form box;
  static void Say(string s) { File.AppendAllText(file, s + "\r\n"); }
  void Hears(Form f) { f.KeyPreview = true; f.KeyPress += (s, e) => { if (char.IsLetter(e.KeyChar)) Say(f.Text + ": " + e.KeyChar); }; f.KeyDown += (s, e) => Do(e.KeyCode); }
  static void Later(int ms, Action what) { var t = new Timer { Interval = ms }; t.Tick += (s, e) => { t.Stop(); what(); }; t.Start(); }
  void Do(Keys k) {
    if (k == Keys.F2 && box == null) {
      box = new Form { Text = "one search", Width = 320, Height = 160, FormBorderStyle = FormBorderStyle.FixedDialog, MinimizeBox = false, MaximizeBox = false, ShowInTaskbar = false, StartPosition = FormStartPosition.Manual, Location = new Point(Left + 60, Top + 90), BackColor = Color.Khaki };
      box.Controls.Add(new TextBox { Dock = DockStyle.Bottom }); Hears(box); box.FormClosed += (s, e) => { box = null; Say("box closes"); }; box.Show(this); Say("box opens");
    }
    if (k == Keys.F5) { WindowState = FormWindowState.Minimized; Say("down"); Later(700, () => { WindowState = FormWindowState.Normal; Say("up"); }); }
    if (k == Keys.F6 && box != null) { box.Hide(); Say("box hidden"); Later(500, () => { box.Show(this); box.Activate(); Say("box shown"); }); }
    if (k == Keys.Escape && box != null) box.Close();
  }
  One() { Text = "one"; BackColor = Color.SteelBlue; Width = 700; Height = 500; Controls.Add(new TextBox { Dock = DockStyle.Bottom }); Hears(this); }
  [STAThread] static void Main(string[] a) { file = a[0]; Application.EnableVisualStyles(); Application.Run(new One()); }
}
'@
function Key([int]$Code) { [Hyp]::Key($Code, $true); [Hyp]::Key($Code, $false) }
function Said { @(Get-Content "$dir\one.txt" -ErrorAction SilentlyContinue) }
function In-Front([string]$Title, [double]$Seconds = 2) { (Until $Seconds { (Foreground) -eq $Title }) -ge 0 }
function Press-On([string]$Title, [int]$Right, [int]$Up) { $p = Place $Title; [Desk]::SetCursorPos($p.X + $p.W - $Right, $p.Y + $p.H - $Up) | Out-Null; [Desk]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [Desk]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero) }
function Both-At { (@('one', 'one search' | ForEach-Object { $p = Place $_; if ($p) { "$_ at $($p.X),$($p.Y) $($p.W)x$($p.H)" } else { "$_ out of sight" } }) -join ', ') }
# Who hears a letter a second after it is all there again. Bad says what went wrong before that, and then the round says nothing about it.
# Back says after how many ms both were where they had been, if that was before the program brought its window up by itself, and -1 if not.
function Try-Round([int]$Code, [bool]$BoxHasIt) {
  Key 0x1B; Start-Sleep -Milliseconds 300; if (-not (In-Front 'one')) { Press-On 'one' 80 80 }; if (-not (In-Front 'one')) { return [pscustomobject]@{ Bad = "'$(Foreground)' is in front at the start"; To = '' } }
  Key 0x71; if (-not (In-Front 'one search')) { return [pscustomobject]@{ Bad = "the box did not come: '$(Foreground)'"; To = '' } }; Start-Sleep -Milliseconds 300
  if (-not $BoxHasIt) { Press-On 'one' 80 80; if (-not (In-Front 'one')) { return [pscustomobject]@{ Bad = 'the click on the window did not take'; To = '' } }; Start-Sleep -Milliseconds 300 }
  $n = (Said).Count; $was = Both-At; Key $Code; $last = if ($Code -eq 0x74) { 'up' } else { 'box shown' }; $back = -1
  if ($Code -eq 0x74 -and (Until 2 { @(Said | Select-Object -Skip $n) -contains 'down' }) -ge 0) { $back = Until 0.65 { (Both-At) -eq $was }; if (@(Said | Select-Object -Skip $n) -contains 'up') { $back = -1 } }
  if ((Until 4 { @(Said | Select-Object -Skip $n) -contains $last }) -lt 0) { return [pscustomobject]@{ Bad = "it did not get to '$last'"; To = '' } }
  Start-Sleep 1; if (-not (Place 'one search')) { return [pscustomobject]@{ Bad = 'the box did not come back'; To = '' } }
  Key 0x58; Start-Sleep -Milliseconds 200; $heard = @(Said | Select-Object -Skip $n) -like '*: x'
  [pscustomobject]@{ Bad = ''; Back = $back; To = "$(if ($heard) { ($heard -join ', ').Replace(': x', '') } else { 'nobody' })" }
}
$kinds = @(@{ Name = 'the window had the keyboard, and is minimised and back'; Code = 0x74; Box = $false; Goal = 'one' }, @{ Name = 'the box had it, and the window is minimised and back'; Code = 0x74; Box = $true; Goal = 'one search' }, @{ Name = 'the window had it, and the program hides the box and shows it again'; Code = 0x75; Box = $false; Goal = 'one search' })
$times = 2; Start-Process "$dir\one.exe" -ArgumentList "$dir\one.txt" | Out-Null; Come-Up 'one'; Start-Sleep 1
foreach ($kind in $kinds) {
  $rounds = @(foreach ($i in 1..$times) { Try-Round $kind.Code $kind.Box }); Shot "tucked-$($kinds.IndexOf($kind) + 1)" | Out-Null
  $to = ($rounds | Group-Object { if ($_.Bad) { "NO ROUND: $($_.Bad)" } else { $_.To } } | ForEach-Object { "$($_.Count) times $($_.Name)" }) -join '; '
  if ($kind.Box) {
    Check "$($kind.Name): both come up at once, each in its place" (@($rounds | Where-Object { -not $_.Bad -and $_.Back -ge 0 }).Count -eq $times) "after $(($rounds | ForEach-Object { if ($_.Bad) { $_.Bad } else { $_.Back } }) -join ' and ') ms, of 700 until the program does it"
    Note "$($kind.Name), who heard the letter" $to; continue
  }
  Check "$($kind.Name): the $(if ($kind.Goal -eq 'one') { 'window' } else { 'box' }) has the keyboard" (@($rounds | Where-Object { -not $_.Bad -and $_.To -eq $kind.Goal }).Count -eq $times) "the letter went to: $to"
}
Stop-Process -Name one -Force -ErrorAction SilentlyContinue

# ---- Behind ours, with all that it owns ----

# Nobody sees the first one, and the second is a tool window of the program's own.
Add-Type -OutputAssembly "$dir\owns.exe" -OutputType WindowsApplication -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition @'
using System; using System.Drawing; using System.Runtime.InteropServices; using System.Windows.Forms;
class Owns : Form {
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr CreateWindowExW(uint ex, string kind, string name, uint style, int x, int y, int w, int h, IntPtr owner, IntPtr menu, IntPtr module, IntPtr more);
  Owns() { Text = "owns"; BackColor = Color.SteelBlue; Size = new Size(700, 500); Shown += delegate { Make(0x88, "tip", 0x84000000, 0); Make(0x80, "palette", 0x90C00000, 300); }; }
  void Make(uint ex, string name, uint style, int at) { CreateWindowExW(ex, "Static", name, style, at, at, 260, 180, Handle, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero); }
  [STAThread] static void Main() { Application.Run(new Owns()); }
}
'@
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Kin {
  delegate bool Each(IntPtr h, IntPtr x);
  [DllImport("user32")] static extern bool EnumWindows(Each e, IntPtr x); [DllImport("user32")] static extern IntPtr GetWindow(IntPtr h, uint which); [DllImport("user32")] static extern int GetWindowLongW(IntPtr h, int what);
  // How many windows that are always on top belong to it, hidden ones too.
  public static int Tips(long owner) { int n = 0; EnumWindows(delegate(IntPtr h, IntPtr x) { if ((long)GetWindow(h, 4) == owner && (GetWindowLongW(h, -20) & 8) != 0) n++; return true; }, IntPtr.Zero); return n; }
}
'@
function To-Space([int]$To) { Hypr-Do "hl.dsp.focus({ workspace = $To })"; $null = Until 5 { (Workspace) -eq $To } }
# Every one of these lies under our backdrop.
function Behind([long[]]$Handles) { $all = @([Desk]::Visible()); $order = @($all | ForEach-Object { [long]$_.Handle }); $ours = [array]::IndexOf($order, [long]@($all | Where-Object { $_.Class -eq 'noren-backdrop' })[0].Handle); -not @($Handles | Where-Object { [array]::IndexOf($order, $_) -lt $ours }) }
function Stays-Behind([long[]]$Handles) { $ms = Until 2 { Behind $Handles }; Pause 500 'it could come up again'; [pscustomobject]@{ Is = ($ms -ge 0 -and (Behind $Handles)); Text = "after $ms ms; always on top and its own: $([Kin]::Tips($Handles[0]))" } }
To-Space 8
foreach ($touched in $false, $true) {
  [Desk]::SetCursorPos((Width) - 1, 0) | Out-Null; $what = "a folder $(if ($touched) { 'on which the mouse has rested' } else { 'that nobody has touched' })"
  $had = @([Desk]::Visible() | Where-Object { $_.Class -eq 'CabinetWClass' } | ForEach-Object { [long]$_.Handle }); Start-Process explorer.exe 'C:\Windows'
  $new = { @([Desk]::Visible() | Where-Object { $_.Class -eq 'CabinetWClass' -and [long]$_.Handle -notin $had })[0] }; $ms = Until 20 { & $new }; Must "set-up: $what is open" ($ms -ge 0) "after $ms ms"; $folder = [long](& $new).Handle; Pause 1000 'it gets its place'
  if ($touched) { $p = At $folder; Move-To ($p.X + [int]($p.W / 2)) ($p.Y + [int]($p.H / 2)); Pause 1500 'a tip takes its time' }
  To-Space 9; $is = Stays-Behind $folder; Shot "behind-$touched" | Out-Null; Check "$what is behind ours when its workspace is left" $is.Is $is.Text
  To-Space 8; @((New-Object -ComObject Shell.Application).Windows() | Where-Object { [long]$_.HWND -eq $folder }) | ForEach-Object { $_.Quit() }; $null = Until 5 { -not (At $folder).Class }
}
Start-Process "$dir\owns.exe"; $ms = Until 10 { (Place 'owns') -and (Place 'palette') }; Must 'set-up: a window with a hidden tip and a palette is there' ($ms -ge 0) "after $ms ms"; Pause 1000 'it gets its place'
$both = [long](Place 'owns').Handle, [long](Place 'palette').Handle; To-Space 9; $is = Stays-Behind $both; Shot 'behind-owns' | Out-Null; Check 'a window with a hidden tip is behind ours, and its palette with it' $is.Is $is.Text
To-Space 8; Pause 500 'they are shown again'; $p = Place 'palette'; $on = [Desk]::At($p.X + 100, $p.Y + 100); Check 'and shown again, the palette lies over its window' ([long]$on.Handle -eq $both[1]) "there: $($on.Class) $($on.Title)"
Stop-Process -Name owns -Force -ErrorAction SilentlyContinue
Copy-Item "$dir\*.txt" $Out; Copy-Item C:\t\run\hypr\rig\hyprland.log $Out -ErrorAction SilentlyContinue; Copy-Item C:\t\home\.local\state\winmakase\logs\hypr-*.log $Out -ErrorAction SilentlyContinue
Hypr-Do 'hl.dsp.exit()'; Until 8 { -not (Get-Process winmakase-hypr -ErrorAction SilentlyContinue) } | Out-Null; Close-Demos
