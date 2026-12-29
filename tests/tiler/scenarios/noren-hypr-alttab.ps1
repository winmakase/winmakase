# Omarchy's menu and the mouse, whose Alt+Tab it is, and what a coding agent opens.
#
# Omarchy has focus follow the mouse (input.follow_mouse = 1), but on Hyprland an open menu keeps the keyboard wherever the mouse goes. Its surface covers one
# monitor, so on a desk with more of them the mouse gets to other windows. The Sandbox has one: here two windows are lifted above the menu's surface instead, which
# gives the mouse the same thing to hit.
#
# Whose Alt+Tab it is, by Winmakase's config, and what a coding agent opens. With no word in config.toml it is Omarchy's, which steps through this workspace's windows and
# shows nothing. With alt_tab = "windows" it is Windows' own, which lists every window, whatever workspace it is on, as Noren leaves Windows' lists alone. An agent's
# windows go to Omarchy's special:agent without being seen or taking the keyboard.
# An agent is known by its program's name, as nothing is read of another program. Here that is cmd.exe under the names claude.exe and codex.exe, which starts the window
# and stays. Whether a window is in sight is read from the stacking order: a hidden one lies under Noren's backdrop.
# Red means: an open menu loses the keyboard to a window that the mouse only passes over, Alt+Tab is not whose config.toml says it is, or a window that an agent opens is seen,
# takes the keyboard or loses somebody's letters.
# Must have run: quickshell, winmakase-hypr
. C:\t\tiler\behind.ps1
. C:\t\hypr-tools\trial.ps1
. C:\t\hypr\tools.ps1; . $asNoren
. C:\t\hypr\alttab.ps1

# ---- An open menu and the mouse ----

Add-Type @'
using System; using System.Runtime.InteropServices; using System.Threading;
public static class Lift {
  [DllImport("user32")] static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int hh, uint f);
  [DllImport("user32")] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32")] static extern void mouse_event(uint f, int x, int y, uint d, UIntPtr e);
  // Above everything, and not a word about focus: not moved, not sized, not activated.
  public static void Up(long h) { SetWindowPos(new IntPtr(h), new IntPtr(-1), 0, 0, 0, 0, 0x13); }
  static volatile bool stop; static Thread t;
  // A hand that never leaves the mouse alone: from one window to the other and back, both kept on top.
  public static void Fidget(long a, int ax, int ay, long b, int bx, int by) {
    stop = false; t = new Thread(delegate() { for (int n = 0; !stop; n++) { Up(a); Up(b); if (n % 8 == 0) { if (n / 8 % 2 == 0) SetCursorPos(ax, ay); else SetCursorPos(bx, by); } mouse_event(1, n % 2 == 0 ? 3 : -3, 2 * (n % 2 == 0 ? 1 : -1), 0, UIntPtr.Zero); Thread.Sleep(10); } });
    t.IsBackground = true; t.Start();
  }
  public static void Still() { stop = true; t.Join(); }
}
'@
function Hover($Spot) { [Desk]::SetCursorPos($Spot.X, $Spot.Y) | Out-Null; foreach ($i in 1..8) { [Desk]::mouse_event(1, 3, 3, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 40 }; Start-Sleep -Milliseconds 200 }
function Front-Is-Shell { $f = [Desk]::Describe([Desk]::GetForegroundWindow()); (Get-Process -Id $f.Process -ErrorAction SilentlyContinue).ProcessName -eq 'quickshell' }
# The shell stays for all that follows: it puts a window of its own before Windows' taskbar, and that is before Windows' Alt+Tab as well.
$env:WINMAKASE_HOME = 'C:\t\run\winmakase'; New-Item -ItemType Directory -Force $env:WINMAKASE_HOME, C:\t\agents | Out-Null; $config = "$env:WINMAKASE_HOME\config.toml"
Limit 'shell answers' (Start-Shell) 30000
Follow-Windows
foreach ($w in @('one', 'SteelBlue'), @('two', 'DarkOrange')) { Open-Demo $w[0] $w[1] }
# Both float, small and in a corner each, where the menu is not.
$y = [int]((Height) - 420); $left = @{ one = 30; two = (Width) - 350 }
foreach ($t in 'one', 'two') {
  foreach ($d in "hl.dsp.focus({ window = 'title:^$t$' })", 'togglefloating', 'hl.dsp.window.resize({ x = 320, y = 320 })', "hl.dsp.window.move({ x = $($left[$t]), y = $y })") { Hypr-Do $d; if ($d -like '*focus*') { Until 3 { (Active) -eq $t } | Out-Null } }
  $ms = Until 5 { $p = Place $t; [math]::Abs($p.X - $left[$t]) -le 12 -and [math]::Abs($p.Y - $y) -le 12 -and [math]::Abs($p.W - 320) -le 24 }; $p = Place $t; Must "set-up: $t floats in its corner" ($ms -ge 0) "$($p.W)x$($p.H) at $($p.X),$($p.Y)"
}
$one = Place 'one'; $two = Place 'two'; $onOne = @{ X = $one.X + 100; Y = $one.Y + 220 }; $onTwo = @{ X = $two.X + 100; Y = $two.Y + 220 }
function Lift-Both { [Lift]::Up($one.Handle); [Lift]::Up($two.Handle); Start-Sleep -Milliseconds 100 }
function Crosses { @(foreach ($s in $onOne, $onTwo, $onOne, $onTwo) { Hover $s; "$([Desk]::At($s.X, $s.Y).Title) under the mouse, $(if (Front-Is-Shell) { 'the menu' } else { Foreground }) in front" }) }

Lift-Both; $saw = Crosses
Check 'no menu: the mouse brings focus along' (($saw -join '|') -eq 'one under the mouse, one in front|two under the mouse, two in front|one under the mouse, one in front|two under the mouse, two in front') ($saw -join '; ')

$x = (Width) / 2 - 143; $mid = (Height) / 2
$ms = Appears $x $mid 10 { Press 'Super+Space' }; $its = Until 1 { Front-Is-Shell }; Check 'the menu opens' ($ms -ge 0 -and $its -ge 0) "$ms ms, in front: $([Desk]::Describe([Desk]::GetForegroundWindow()).Class)"
Lift-Both; $saw = Crosses; Shot 'menu-under-the-mouse'
Check 'menu open: the mouse crosses two windows and the menu keeps the keyboard' (($saw -join '|') -eq 'one under the mouse, the menu in front|two under the mouse, the menu in front|one under the mouse, the menu in front|two under the mouse, the menu in front') ($saw -join '; ')
Check 'and is still open' (Dark $x $mid)
Keys '{ESC}'; $ms = Until 3 { -not (Dark $x $mid) }; Check 'and hears Escape, which closes it' ($ms -ge 0) "$ms ms"
Start-Sleep -Milliseconds 500; Lift-Both; $saw = Crosses
Check 'closed again: the mouse brings focus along' (($saw[-1]) -eq 'two under the mouse, two in front') ($saw -join '; ')

# The mouse in motion all the while, also in the moment the menu opens.
$times = 5; $kept = 0; $odd = @()
foreach ($i in 1..$times) {
  [Lift]::Fidget($one.Handle, $onOne.X, $onOne.Y, $two.Handle, $onTwo.X, $onTwo.Y); Start-Sleep -Milliseconds 300
  $ms = Appears $x $mid 5 { Press 'Super+Space' }; Start-Sleep -Milliseconds 700; $front = Front-Is-Shell; $open = Dark $x $mid; [Lift]::Still()
  if ($ms -ge 0 -and $front -and $open) { $kept++ } else { $odd += "go $($i): opened after $ms ms, open $open, in front $(Foreground)" }
  if ($open) { Keys '{ESC}'; Until 3 { -not (Dark $x $mid) } | Out-Null }; Start-Sleep -Milliseconds 300
}
Check "opened $times times with the mouse in motion, it keeps the keyboard" ($kept -eq $times) "$kept of $times $($odd -join '; ')"
Close-Demos; Until 5 { -not @(Hyprctl clients | ForEach-Object { $_ }).Count } | Out-Null

# ---- Whose Alt+Tab it is ----

Add-Type @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text; using System.Threading;
public static class Eye {
  delegate bool Each(IntPtr h, IntPtr l);
  [DllImport("user32")] static extern bool EnumWindows(Each e, IntPtr l);
  [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  static string Title(IntPtr h) { var s = new StringBuilder(200); GetWindowTextW(h, s, 200); return s.ToString(); }
  static bool Backdrop(IntPtr h) { var s = new StringBuilder(64); GetClassNameW(h, s, 64); return s.ToString() == "noren-backdrop"; }
  static volatile bool stop; static Thread t; static string wanted; static double seen; static List<string> front;
  // From here on: how long a window of this title can be seen, and every window that comes to the front.
  public static void Watch(string title) {
    wanted = title; stop = false; seen = 0; front = new List<string>();
    t = new Thread(delegate() {
      var w = System.Diagnostics.Stopwatch.StartNew(); double before = 0; var last = IntPtr.Zero;
      while (!stop) {
        var f = GetForegroundWindow(); if (f != last) { last = f; front.Add(w.ElapsedMilliseconds + " ms " + (f == IntPtr.Zero ? "nobody" : Title(f))); }
        bool now = false, under = false; EnumWindows(delegate(IntPtr h, IntPtr l) { if (!IsWindowVisible(h)) return true; if (Title(h) == wanted) { if (!under) now = true; } else if (!under && Backdrop(h)) under = true; return true; }, IntPtr.Zero);
        var at = w.Elapsed.TotalMilliseconds; if (now) seen += at - before; before = at; Thread.Sleep(0);
      }
    });
    t.IsBackground = true; t.Start();
  }
  [StructLayout(LayoutKind.Sequential)] struct FLASH { public int Size; public IntPtr Window; public uint Flags, Count, Every; }
  [DllImport("user32")] static extern bool FlashWindowEx(ref FLASH f);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern bool SetWindowTextW(IntPtr h, string s);
  // What a program does to be noticed: another title, and a button that lights up.
  public static void Call(long h, string title) { SetWindowTextW(new IntPtr(h), title + "!"); SetWindowTextW(new IntPtr(h), title); var f = new FLASH { Window = new IntPtr(h), Flags = 14 }; f.Size = Marshal.SizeOf(f); FlashWindowEx(ref f); }
  public static string[] Stop() { stop = true; t.Join(); front.Insert(0, seen.ToString("0")); return front.ToArray(); }
}
'@
foreach ($n in 'claude', 'codex') { Copy-Item C:\Windows\System32\cmd.exe "C:\t\agents\$n.exe" -Force }
function Loads { @(Select-String -Path C:\t\run\hypr\rig\hyprland.log -Pattern 'config loaded in').Count }
function Say-Alt-Tab([string]$To) { Set-Content $config "[keys]`nalt_tab = `"$To`"" -Encoding ascii }
function Give-Alt-Tab([string]$To) { $n = Loads; Say-Alt-Tab $To; $ms = Until 15 { (Loads) -gt $n }; Start-Sleep -Milliseconds 300; Check "a config that says $To is read by itself" ($ms -ge 0) "after $ms ms" }
function Steps([string]$When) {
  $from = Active; [Hyp]::Key(0xA4, $true); Start-Sleep -Milliseconds 40; [Hyp]::Key(9, $true); [Hyp]::Key(9, $false); Start-Sleep -Milliseconds 700; $class = [Desk]::Describe([Desk]::GetForegroundWindow()).Class; [Hyp]::Key(0xA4, $false); Start-Sleep -Milliseconds 400
  Check "$($When): Alt+Tab steps to this workspace's next window and shows nothing" ($class -like 'WindowsForms*' -and (Active) -ne $from -and (Active) -in 'one', 'two' -and (Foreground) -eq (Active)) "$from to $(Active), in front with Alt held: $class"
}
function Start-Agent([string]$Name, [string]$Title, [string]$Colour) { $i = New-Object Diagnostics.ProcessStartInfo "C:\t\agents\$Name.exe", "/d /c C:\t\demo.exe $Title $Colour"; $i.UseShellExecute = $false; $i.CreateNoWindow = $true; [Diagnostics.Process]::Start($i) | Out-Null }
function Home-Of([string]$Title) { (Client $Title).workspace.name }
function Go([int]$To) { Press "Super+$To"; if ((Until 3 { (Workspace) -eq $To }) -lt 0) { throw "NOT A RESULT: Super+$To did not get there" }; Start-Sleep -Milliseconds 300 }

foreach ($w in @('one', 'SteelBlue'), @('two', 'DarkOrange')) { Open-Demo $w[0] $w[1] }
Go 2; Open-Demo 'three' 'SeaGreen'; Go 1; Steps 'with no word in config.toml'
Give-Alt-Tab 'windows'; Lists 'on workspace 1' @('one', 'two', 'three') 'workspace-1'
[Eye]::Call((Place 'three').Handle, 'three'); Start-Sleep 1; Check 'a hidden window that calls for attention stays where it is' ((Hidden 'three') -and (Workspace) -eq 1 -and (Home-Of 'three') -eq '2') "on $(Home-Of 'three'), showing $(Workspace)"
Give-Alt-Tab 'omarchy'; Steps 'given to Omarchy'

# ---- What an agent opens ----

$to = Active; $before = [Hyp]::Text((Place $to).Handle); [Eye]::Watch('agents'); Start-Agent 'claude' 'agents' 'Crimson'
$typed = -join (0..59 | ForEach-Object { [char](97 + $_ % 26) }); foreach ($c in $typed.ToCharArray()) { [Hyp]::Key([int][char]"$c".ToUpper(), $true); [Hyp]::Key([int][char]"$c".ToUpper(), $false); Start-Sleep -Milliseconds 40 }
$null = Until 10 { Home-Of 'agents' }; Start-Sleep 1; $saw = [Eye]::Stop(); Shot 'agent-opened'
Check "an agent's window goes to special:agent" ((Home-Of 'agents') -eq 'special:agent' -and (Hidden 'agents')) "$(Home-Of 'agents')"
Check 'it is not seen on the way' ([int]$saw[0] -le 50) "in sight for $($saw[0]) ms"
Check 'the window in front stays there' ((Foreground) -eq $to -and $saw.Count -eq 2) "$($saw[1..9] -join ', ')"
$now = [Hyp]::Text((Place $to).Handle); Check 'and gets every letter typed meanwhile' ($now -eq $before + $typed) "$($now.Length - $before.Length) of $($typed.Length)"
Check 'the workspace stays' ((Workspace) -eq 1)
Start-Agent 'codex' 'codex' 'Gold'; $null = Until 10 { Home-Of 'codex' }; Check 'so does that of the other agent' ((Home-Of 'codex') -eq 'special:agent') "$(Home-Of 'codex')"
$size = (Client 'agents').size -join 'x'
$sight = @(foreach ($n in 1..4) { [Eye]::Watch("agent$n"); Start-Agent 'claude' "agent$n" 'Crimson'; Until 10 { Home-Of "agent$n" } | Out-Null; Start-Sleep -Milliseconds 700; [int]([Eye]::Stop())[0] })
$seen = @(1..4 | Where-Object { -not (Hidden "agent$_") }); Check 'four more, one after another, are out of sight at once' ($seen.Count -eq 0 -and ($sight | Measure-Object -Maximum).Maximum -le 80) "in sight for $($sight -join ' ') ms, still there: $($seen -join ' ')"
$sizes = @(@('agents') + @(1..4 | ForEach-Object { "agent$_" }) | ForEach-Object { (Client $_).size -join 'x' }); Check 'and each has the size it came with' (@($sizes | Where-Object { $_ -ne $size }).Count -eq 0 -and [int]((Client 'agents').size[0]) -gt 200) "$size, then $($sizes -join ' ')"
# There it floats. Taken elsewhere it is a tile like any other.
$there = (Client 'agent1').floating; $to1 = 'hl.dsp.window.move({{ workspace = "{0}", follow = false, window = "title:^agent1$" }})'
Hypr-Do ($to1 -f '1'); Until 3 { (Home-Of 'agent1') -eq '1' } | Out-Null; Start-Sleep -Milliseconds 500; $away = (Client 'agent1').floating; Shot 'agent-on-1'
Hypr-Do ($to1 -f 'special:agent'); Until 3 { Hidden 'agent1' } | Out-Null; $back = (Client 'agent1').floating
Check 'on special:agent it floats, on workspace 1 it is tiled' ($there -eq $true -and $away -eq $false -and $back -eq $true -and (Hidden 'agent1')) "floating there $there, on 1 $away, back $back"
Get-CimInstance Win32_Process -Filter "Name='demo.exe'" | Where-Object { $_.CommandLine -match '\bagent\d+\b' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }; Until 5 { -not (Client 'agent4') } | Out-Null
Hypr-Do 'togglespecialworkspace agent'; $ms = Until 3 { -not (Hidden 'agents') -and -not (Hidden 'codex') }; Shot 'agent-workspace'; Check 'special:agent opens over the workspace, with both in sight' ($ms -ge 0 -and @(Hyprctl monitors)[0].activeWorkspace.id -eq 1) "after $ms ms, over workspace $(@(Hyprctl monitors)[0].activeWorkspace.id)"
Hypr-Do 'togglespecialworkspace agent'; $ms = Until 3 { (Hidden 'agents') -and (Hidden 'codex') }; Check 'and closes again' ($ms -ge 0) "after $ms ms"

# ---- Leaving, and coming back to what is open, with another word in the config ----

function Gone { Until 8 { -not (Get-Process winmakase-hypr -ErrorAction SilentlyContinue) } }
Hypr-Do 'hl.dsp.exit()'; $ms = Gone; Check 'it leaves when asked' ($ms -ge 0) "after $ms ms"; Say-Alt-Tab 'windows'; $all = @('one', 'two', 'three', 'agents', 'codex'); Start-Hypr
$null = Until 4 { (Home-Of 'agents') -eq 'special:agent' -and (Home-Of 'codex') -eq 'special:agent' -and (Hidden 'agents') }
Check 'windows an agent opened before we started go there as well' ((Home-Of 'agents') -eq 'special:agent' -and (Home-Of 'codex') -eq 'special:agent' -and (Home-Of 'one') -ne 'special:agent') "$(($all | ForEach-Object { "$_ on $(Home-Of $_)" }) -join ', ')"
Start-Sleep 1; Lists 'after a new start' $all 'new-start'
Copy-Item C:\t\run\hypr\rig\hyprland.log $Out; Copy-Item C:\t\home\.local\state\winmakase\logs\hypr-*.log $Out -ErrorAction SilentlyContinue; Hypr-Do 'hl.dsp.exit()'; Gone | Out-Null; Close-Demos
