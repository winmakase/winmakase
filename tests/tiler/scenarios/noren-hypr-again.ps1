# Everything is where it was: when we go and come back, when the user leaves a desktop of Windows' own and returns to it, and when he has moved a window while we were not there.
#
# Where each window belongs is left on the window itself, so the next one of us knows it. Stopped and started again, and killed and started again, over windows on
# three workspaces, a split that was turned, one that floats and one that is fullscreen: nothing has moved, and nothing moves. --forget takes it off them again, and
# the start after that finds them as if there had never been one of us.
#
# Killed outright in the middle of a workspace switch, at six different moments, with windows on three workspaces. Nobody is left to put anything right, so everything has to be on screen by itself.
# Then it starts again over the same windows, and each is where it was.
#
# Windows' own desktops, left by accident: Win+Ctrl+D makes another one and goes there, Win+Ctrl+Left goes back. Windows hides every window that stays behind. Omarchy has those chords for
# itself, so here config.toml gives them back to Windows; a touchpad reaches the desktops without any.
# Noren does not tile there. But there and back again nothing may be lost or changed: every window is still known, none is asked for anything, and what Noren
# has left on it says the same. And Super+W there closes the window that he sees there, and none of those he does not. In noren-hypr-desktops-1224-165008 all
# five were forgotten on the way, and back again they came in as new ones, one after another, on the workspace that was shown.
# What tells it is how Windows hides them. noren-probe-cloak has that for Windows alone, with the empty frame that a closed Store app leaves, hidden the same
# way: Noren never knew that one, so what is hidden and unknown has to stay unknown.
#
# And when somebody moves a window to another monitor by hand between a stop and a start, it stays there. Until 25 December 2026 it was taken back, as what we leave on
# a window said its workspace and not where it had lain. That is on two pretend monitors, beside one another on the one screen (the rig's guest/screens.rs); the hand is this script's.
#
# What Windows minimised because the monitors went, when none of us was there, comes up again when they are back, and what its user had put into the dock stays there.
#
# And on the two monitors the one under the mouse is the active one, also with a window in front that is not ours to place.
# Must have run: winmakase-hypr
. C:\t\tiler\behind.ps1
. C:\t\hypr\tools.ps1; . $asNoren
. C:\t\tiler\apps.ps1
$env:WINMAKASE_HOME = 'C:\t\run\winmakase'; New-Item -ItemType Directory -Force $env:WINMAKASE_HOME | Out-Null
"[keys.chords]", ('D', 'LEFT', 'RIGHT' | ForEach-Object { """SUPER+CTRL+$_"" = ""windows""" }) | ForEach-Object { $_ } | Set-Content "$env:WINMAKASE_HOME\config.toml" -Encoding ASCII
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Left {
  [DllImport("dwmapi")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int n); [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr GetPropW(IntPtr h, string s);
  public static long On(long h) { return GetPropW((IntPtr)h, "noren-place").ToInt64(); }
  // 0 when Windows shows it, 2 when the shell hides it, as on a desktop the user has left.
  public static int How(long h) { int v; DwmGetWindowAttribute((IntPtr)h, 14, out v, 4); return v; }
  // 255 is solid.
  [DllImport("user32")] static extern bool GetLayeredWindowAttributes(IntPtr h, out uint key, out byte alpha, out uint flags);
  public static int Solid(long h) { uint k, f; byte a; return GetLayeredWindowAttributes((IntPtr)h, out k, out a, out f) ? a : 255; }
}
'@
Add-Type @'
using System; using System.Diagnostics; using System.Runtime.InteropServices; using System.Threading;
public static class Hard {
  [StructLayout(LayoutKind.Sequential)] struct RECT { public int L, T, R, B; }
  [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32")] public static extern bool IsIconic(IntPtr h);
  [DllImport("user32")] static extern bool ShowWindow(IntPtr h, int how); public static void Down(long h) { ShowWindow((IntPtr)h, 6); }
  [DllImport("user32")] static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32")] static extern int GetSystemMetrics(int i);
  [DllImport("dwmapi")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int n);
  [StructLayout(LayoutKind.Sequential)] struct KI { public ushort vk, scan; public uint flags, time; public UIntPtr extra; }
  [StructLayout(LayoutKind.Explicit, Size = 40)] struct IN { [FieldOffset(0)] public uint type; [FieldOffset(8)] public KI k; }
  [DllImport("user32", SetLastError = true)] static extern uint SendInput(uint n, IN[] i, int size);
  [DllImport("user32")] static extern uint MapVirtualKeyW(uint c, uint t);
  [DllImport("kernel32", SetLastError = true)] static extern IntPtr OpenProcess(uint access, bool inherit, int id); [DllImport("kernel32")] static extern bool CloseHandle(IntPtr h);
  [DllImport("kernel32", SetLastError = true)] static extern bool TerminateProcess(IntPtr h, uint code); [DllImport("kernel32")] static extern uint WaitForSingleObject(IntPtr h, uint ms);
  static void Key(int vk, bool down) { SendInput(1, new[] { new IN { type = 1, k = new KI { vk = (ushort)vk, scan = (ushort)MapVirtualKeyW((uint)vk, 0), flags = (down ? 0u : 2u) | (vk == 0x5B ? 1u : 0u) } } }, 40); }
  static volatile bool ready, go;
  // Super and a key, and this many ms after the key the end of this process. The key has a thread of its own, as it comes back
  // only when the stand-in lets go of it. How long it was. It is opened with no more rights than to end it and to see that it has ended.
  public static double Kill(int key, int id, double after) {
    var h = OpenProcess(0x100001, false, id); if (h == IntPtr.Zero) throw new Exception("it can't be opened to end it, error " + Marshal.GetLastWin32Error()); ready = go = false; Key(0x5B, true); Thread.Sleep(15);
    var t = new Thread(delegate() { ready = true; while (!go) { } Key(key, true); }); t.Start(); while (!ready) Thread.Sleep(0);
    var w = Stopwatch.StartNew(); go = true; while (w.Elapsed.TotalMilliseconds < after) { } var ended = TerminateProcess(h, 1); var at = w.Elapsed.TotalMilliseconds; WaitForSingleObject(h, 5000); CloseHandle(h); t.Join(3000); Key(key, false); Key(0x5B, false); if (!ended) throw new Exception("Windows did not end it"); return at;
  }
  // What keeps somebody from seeing this window, or nothing.
  public static string Wrong(long window) {
    var h = new IntPtr(window); RECT r; int c; if (!GetWindowRect(h, out r)) return "gone"; if (!IsWindowVisible(h)) return "invisible"; if (IsIconic(h)) return "minimised"; DwmGetWindowAttribute(h, 14, out c, 4); if (c != 0) return "cloaked " + c;
    int x = GetSystemMetrics(76), y = GetSystemMetrics(77), w = Math.Min(r.R, x + GetSystemMetrics(78)) - Math.Max(r.L, x), t = Math.Min(r.B, y + GetSystemMetrics(79)) - Math.Max(r.T, y); return w < 200 || t < 200 ? "off the screen at " + r.L + "," + r.T : "";
  }
}
'@
$env:WINMAKASE_PROFILE = '1'; $late = 'a window that is moved late has to show as well'
$apps = @(foreach ($n in 1..8) { Open-App "k$n" "at=$(100 + 60 * $n),$(80 + 40 * $n),800,600" }); [Desk]::SetCursorPos((Width) - 2, (Height) - 2) | Out-Null
function Named([int]$Number) { "window = 'title:^noren-try k$Number$'" }
function Known { @(Hyprctl clients | ForEach-Object { $_ }).Count }
function To([int]$Number) { Settled { Hypr-Do "hl.dsp.focus({ workspace = $Number })" } | Out-Null; Until 5 { (Workspace) -eq $Number } | Out-Null }
function Turn-Split { Settled { Hypr-Do "hl.dsp.focus({ $(Named 3) })" } | Out-Null; Settled { Hypr-Do 'hl.dsp.layout("togglesplit")' } | Out-Null; ($apps[0..2] | ForEach-Object { Spot $_ }) -join '; ' }
# Which workspace is shown, and of each window what is told of it, where it is in truth and whether one can see it.
function All-Of-It($Of = $apps) {
  $told = @{}; Hyprctl clients | ForEach-Object { $_ } | ForEach-Object { $told[[Convert]::ToInt64($_.address, 16)] = "$($_.workspace.name)$(if ($_.floating) { ' floating' })$(if ($_.fullscreen) { " fullscreen $($_.fullscreen)" })" }
  "shown $(Workspace); " + (($Of | ForEach-Object { "$($_.Name) on $(if ($told[$_.Handle]) { $told[$_.Handle] } else { 'no workspace' }) $(Spot $_)$(if (Covered $_.Handle) { ' hidden' })" }) -join '; ')
}
function Bits { ($apps | ForEach-Object { '{0:x}' -f [Left]::On($_.Handle) }) -join ' ' }
# The windows of ours that are to be seen, and a wait until those and the process are gone.
function Ours { @([Desk]::Visible() | Where-Object { $_.Class -like 'noren-*' -and $_.Class -ne 'noren-try-app' } | ForEach-Object Class) }
function Gone([double]$Seconds = 8) { Until $Seconds { -not (Get-Process winmakase-hypr -ErrorAction SilentlyContinue) -and -not @(Ours).Count } | Out-Null }
# None is moved. Those that are hidden are asked once each, to go under our new backdrop, and those one can see are asked nothing.
function Moved($Hidden) { foreach ($t in Traces $apps) { if ($t.Moves -or $t.Calls -ne [int]($Hidden -contains $t.Name)) { "$($t.Name) $($t.Moves) moves, $($t.Calls) calls" } } }

Check 'nothing is on a window before the first start' ((Bits) -eq '0 0 0 0 0 0 0 0') (Bits)
Settled { Start-Hypr; Until 10 { (Known) -eq 8 } } 8 'Admit' | Out-Null
Settled { foreach ($n in 3, 4, 5) { Sent $apps[$n] '2' }; foreach ($n in 6, 7) { Sent $apps[$n] '3' } } 5 'MoveToWorkspace' | Out-Null
$flat = ($apps[0..2] | ForEach-Object { Spot $_ }) -join '; '; $turned = Turn-Split; Check 'the split is turned' ($turned -ne $flat) "$flat, then $turned"
To 3; Settled { Hypr-Do "hl.dsp.window.fullscreen({ $(Named 8) })" } | Out-Null
To 2; Settled { Hypr-Do "hl.dsp.window.float({ $(Named 6) })" } | Out-Null; Settled { Hypr-Do "hl.dsp.window.move({ x = 333, y = 222, $(Named 6) })" } | Out-Null
$was = All-Of-It; $bits = Bits; Note 'the desktop' $was; Note 'what is on the windows' $bits; Shot 'before'
Check 'three workspaces, one floating, one fullscreen' (@([regex]::Matches($was, ' on 1 ')).Count -eq 3 -and @([regex]::Matches($was, ' on 2')).Count -eq 3 -and @([regex]::Matches($was, ' on 3')).Count -eq 2 -and $was -match 'k6 on 2 floating' -and $was -match 'k8 on 3 fullscreen') $was
Check 'something is on each window' (($bits -split ' ') -notcontains '0') $bits
$under = @($apps | Where-Object { Covered $_.Handle } | ForEach-Object Name); Note 'hidden' ($under -join ' ')
foreach ($way in 'stopped', 'killed') {
  # One is see-through, as Omarchy has its terminals. A kill leaves it so until the next one of us is there.
  foreach ($prop in 'opacity', 'opacity_inactive') { Hypr-Do "hl.dsp.window.set_prop({ $(Named 1), prop = '$prop', value = '0.6' })" }; $ms = Until 5 { [Left]::Solid($apps[0].Handle) -eq 153 }; Must "set-up: $($way): one is see-through" ($ms -ge 0) "$([Left]::Solid($apps[0].Handle)) of 255"
  if ($way -eq 'killed') { Get-Process winmakase-hypr | Stop-Process -Force } else { Hypr-Do 'hl.dsp.exit()' }; Gone; $between = Bits; $glass = [Left]::Solid($apps[0].Handle); if ($way -eq 'stopped') { Shot 'between' }
  foreach ($a in $apps) { Tell $a 'trace on' }; $ms = Settled { Start-Hypr; Until 10 { (Known) -eq 8 } } 8 'Admit'; Pause 1000 $late; $moved = @(Moved $under); $now = All-Of-It
  Check "$way and started again, everything is as it was" ($ms -ge 0 -and $now -eq $was) $now
  Check "$($way): no window was moved, and only the hidden ones were asked, once each" ($moved.Count -eq 0 -and $under.Count -eq 5) $(if ($moved) { $moved -join '; ' } else { 'as it should be' })
  $solid = [Left]::Solid($apps[0].Handle); Check "$($way): what was see-through is solid$(if ($way -eq 'killed') { ' once we are there again' })" ($solid -eq 255 -and ($way -eq 'killed' -or $glass -eq 255)) "$glass of 255 with nobody there, then $solid"
  Check "$($way): it stays on the windows" ($between -eq $bits -and (Bits) -eq $bits) "$between, then $(Bits)"
}
Shot 'after'; To 1; $back = Turn-Split; Check 'it knows the split, not only the places' ($back -eq $flat) "$back"
Press 'Super+3'; $ms = Until 3 { (Workspace) -eq 3 }; Check 'and chords work' ($ms -ge 0) "$ms ms"; To 2
Hypr-Do 'hl.dsp.exit()'; Gone; $p = Start-Process $hypr -ArgumentList '--forget' -WindowStyle Hidden -Wait -PassThru -RedirectStandardOutput "$Out\forget.txt"; $left = @([Desk]::Visible() | Where-Object { [Left]::On([long]$_.Handle) } | ForEach-Object Class)
Check '--forget takes it off all of them' ((Bits) -eq '0 0 0 0 0 0 0 0' -and $left.Count -eq 0) "exit code $($p.ExitCode); $(([IO.File]::ReadAllText("$Out\forget.txt")).Trim()); $(Bits); $($left -join ', ')"
# Windows' "minimised" is Omarchy's dock.
[Hard]::Down($apps[7].Handle); Settled { Start-Hypr; Until 10 { (Known) -eq 8 } } 8 'Admit' | Out-Null; $new = All-Of-It; $seven = ($new -split '; k8 ')[0]; Shot 'forgotten'
Check 'and then all are on the one workspace, as at a first start' ($new -match '^shown 1;' -and @([regex]::Matches($seven, ' on 1')).Count -eq 7 -and $seven -notmatch ' hidden') $new
# A minimised window has no required Z order relative to the backdrop.
$iconic = [Hard]::IsIconic([IntPtr]$apps[7].Handle)
Check 'but for one that was minimised by then, which is in the dock' ($new -match '; k8 on special:minimized\b' -and $iconic) "$new; iconic=$iconic"
Copy-Item C:\t\run\hypr\rig\hyprland.log $Out; Close-Apps $apps; Until 5 { (Known) -eq 0 } | Out-Null

# ---- Killed in the middle of a switch ----

# Top first, those of ours in between.
function Order { @([Desk]::Visible() | Where-Object { $_.Class -eq 'noren-try-app' -or $_.Class -like 'noren-*' } | ForEach-Object { if ($_.Class -eq 'noren-try-app') { $_.Title.Substring(10) } else { $_.Class.Substring(6) } }) -join ' ' }
function Homes { @(Hyprctl clients | ForEach-Object { $_ } | Sort-Object title | ForEach-Object { "$($_.title.Substring(10)):$($_.workspace.name)" }) -join ' ' }
# The workspace that is shown and the windows one can see.
function Seen { "$(Workspace): $(($apps | Where-Object { -not (Covered $_.Handle) } | ForEach-Object Name) -join ' ')" }
# Every workspace in turn, and who is to be seen there.
function Walk { @(foreach ($n in 2, 3, 1) { To $n; Seen }) -join '; ' }
function Send-Four { Settled { foreach ($n in 2, 3) { Sent $apps[$n] '2'; Sent $apps[$n + 2] '3' } } 4 'MoveToWorkspace' | Out-Null }
Settled { $script:apps = @(foreach ($n in 1..6) { Open-App "k$n" "at=$(100 + 60 * $n),$(80 + 50 * $n),800,600" }) } 6 'Admit' | Out-Null; [Desk]::SetCursorPos((Width) - 2, (Height) - 2) | Out-Null
$wrong = @(); $left = @(); $twice = @(); $lost = @(); $shows = @(); $rows = @(); $meant = 'k1:1 k2:1 k3:2 k4:2 k5:3 k6:3'; $seen = '2: k3 k4; 3: k5 k6; 1: k1 k2'
# Four of six go to other workspaces, so the second gets the room of those on its side. If that cannot be counted, nothing that is counted after it says anything.
$apps | ForEach-Object { Tell $_ 'trace on' }; $from = Spot $apps[1]; Send-Four; Until 5 { (Homes) -eq $meant -and (Spot $apps[1]) -ne $from } | Out-Null; $t = @(Traces $apps); Must 'set-up: a window that is moved counts it' ($t[1].Moves -ge 1 -and $t[1].Calls -ge 1) "from $from to $(Spot $apps[1]); $(($t | ForEach-Object { "$($_.Name) $($_.Moves) moves, $($_.Calls) calls" }) -join ', ')"
foreach ($after in 0, 4, 8, 15, 30, 60) {
  # By what we say and by what Windows shows, after the start before this one. Then those that are wrong are sent again, for the next round.
  $homes = Homes; $walk = Walk; if ($homes -ne $meant -or $walk -ne $seen) { $lost += "before $after ms: $homes, seen $walk"; Send-Four; $null = Walk }; $was = Order
  $at = [Hard]::Kill(50, (Get-Process winmakase-hypr).Id, $after); $now = Order; Gone 1; if ($after -eq 8) { Shot 'killed' }
  $wrong += @($apps | ForEach-Object { $w = [Hard]::Wrong($_.Handle); if ($w) { "$($_.Name) $w at $after ms" } })
  $left += @(Ours | ForEach-Object { "$_ at $after ms" }); if (Get-Process winmakase-hypr -ErrorAction SilentlyContinue) { $left += "a process at $after ms" }
  foreach ($a in $apps) { Tell $a 'trace on' }; $from = @($apps | ForEach-Object { Spot $_ }); Settled { Start-Hypr; Until 10 { (Known) -eq 6 } } 6 'Admit' | Out-Null; Pause 1000 $late; $t = @(Traces $apps); if ((Homes) -ne $meant) { $lost += "after $after ms: $(Homes)" }
  # The kill came before the switch or after it, which the window on top says.
  $see = Seen; $top = if ($now.Split(' ')[0] -in 'k1', 'k2') { '1: k1 k2' } else { '2: k3 k4' }; if ($see -ne $top) { $shows += "after $after ms: $see and not $top" }
  $twice += @(foreach ($two in 0, 2, 4) { $both = $two..($two + 1); Strays $apps[$both] $from[$both] $t[$both] | ForEach-Object { "at $after ms: $_" } }) + @($t | Where-Object { $_.Moves } | ForEach-Object { "at $after ms: $($_.Name) was moved" })
  $rows += "killed $([math]::Round($at, 1)) ms after the key. Before, top first: $was. Right after: $now. Adopted: $(Homes), $see, moved $(($t | ForEach-Object { $_.Moves }) -join ' ') times, calls $(($t | ForEach-Object { $_.Calls }) -join ' ')"
}
$walk = Walk; if ($walk -ne $seen) { $lost += "at the end: seen $walk" }; $rows | Set-Content "$Out\killed.txt"; $rows | ForEach-Object { Note 'round' $_ }; Shot 'adopted'
Check 'killed at any moment of a switch, every window can be seen' ($wrong.Count -eq 0) ($wrong -join '; ')
Check 'and nothing of ours is left' ($left.Count -eq 0) ($left -join '; ')
Check 'started again it has each of them on its own workspace' ($lost.Count -eq 0) ($lost -join '; ')
Check 'and shows the workspace that was seen' ($shows.Count -eq 0) ($shows -join '; ')
Check 'and moves none of them' ($twice.Count -eq 0) ($twice -join '; ')
Press 'Super+3'; $ms = Until 3 { (Workspace) -eq 3 }; Check 'chords work after all that' ($ms -ge 0) "$ms ms"
Copy-Item C:\t\run\hypr\rig\hyprland.log "$Out\hyprland-killed.log"; To 1; Close-Apps $apps; Until 5 { (Known) -eq 0 } | Out-Null

# ---- Another desktop of Windows' own, and back ----

function Ways { ($apps | ForEach-Object { [Left]::How($_.Handle) }) -join ' ' }
function Desktops { $v = Get-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\VirtualDesktops -ErrorAction SilentlyContinue; if ($v.VirtualDesktopIDs) { $v.VirtualDesktopIDs.Count / 16 } else { 0 } }
# Two on the first workspace, two on the second, one of them floating and the other with a dialog, and one on the third. The second is the one on screen.
Settled { $script:apps = @(foreach ($n in 1..5) { Open-App "a$n" "at=$(100 + 60 * $n),$(80 + 40 * $n),800,600" }) } 5 'Admit' | Out-Null; [Desk]::SetCursorPos((Width) - 2, (Height) - 2) | Out-Null
Settled { foreach ($n in 2, 3) { Sent $apps[$n] '2' }; Sent $apps[4] '3' } 3 'MoveToWorkspace' | Out-Null; To 2
Settled { Hypr-Do "hl.dsp.window.float({ window = 'title:^noren-try a4$' })" } | Out-Null; Settled { Hypr-Do "hl.dsp.window.move({ x = 333, y = 222, window = 'title:^noren-try a4$' })" } | Out-Null
Settled { $apps[2].Process.StandardInput.WriteLine('dialog'); $script:dialog = [long](Hear $apps[2] 'DIALOG').Split(' ')[1]; Hear $apps[2] 'DONE' } 1 'Admit' | Out-Null; Until 5 { (Known) -eq 6 } | Out-Null
$all = $apps + [pscustomobject]@{ Name = 'dialog'; Handle = $dialog }
function Now { "$(All-Of-It $all); in front $((Foreground))" }
function Asked { @(Traces $apps) }; function Say-Asked($All) { ($All | ForEach-Object { "$($_.Name) $($_.Calls) calls, $($_.Moves) moves" }) -join ', ' }
function Watched { foreach ($a in $apps) { Tell $a 'trace on' } }
# To another desktop or back, until Windows has all five so.
function Go([string]$Keys, [string]$Want) { Press $Keys; $ms = Until 5 { (Ways) -eq $Want }; Pause 2000 'Noren has to leave them all alone, and writes nothing of having heard of it'; $ms }

$was = Now; $bits = Bits; Note 'the desktop' $was; Note 'what is on the windows' $bits; Shot 'before-the-desktops'
Must 'five windows on three workspaces, one floating, one with a dialog' ((Known) -eq 6 -and @([regex]::Matches($was, ' on 1 ')).Count -eq 2 -and $was -match '3 on 2 ' -and $was -match '4 on 2 floating' -and $was -match '5 on 3 ' -and $was -match 'dialog on 2 floating') $was
Must 'something of Noren''s is on each window' (($bits -split ' ') -notcontains '0') $bits
$n = Desktops; Watched; $ms = Go 'Win+Ctrl+D' '2 2 2 2 2'; $asked = Asked; Shot 'away'
Check 'set-up: Windows goes to a new desktop and hides all five' ($ms -ge 0) "$ms ms; desktops $n, then $(Desktops); hidden how: $(Ways), the dialog $([Left]::How($dialog))"
Check 'on the way there no window is asked for anything' ((Most $asked 'Calls') -eq 0) (Say-Asked $asked)
$there = All-Of-It $all; Check 'there all six are known, each on its workspace' ((Known) -eq 6 -and ($there -replace ' hidden') -eq ((($was -split '; in front ')[0]) -replace ' hidden')) "$(Known) known; $there"
Check 'and what is on them says the same' ((Bits) -eq $bits) "$bits, then $(Bits)"
Watched; Settled { $script:x = Open-App 'x' 'at=200,200,800,600' } 1 'Admit' | Out-Null; $in = Until 8 { (Foreground) -eq 'noren-try x' -and (Known) -eq 7 }
Must 'one that is opened there is in front' ($in -ge 0) "$in ms; $(Known) known; in front $((Foreground)); at $(Spot $x)"
# Noren writes of the keyboard when nobody is left to have it.
Once { Press 'Super+W'; $script:gone = Until 8 { $x.Process.HasExited -and (Known) -eq 6 } } ' noren-focus ' 3 | Out-Null; Check 'Super+W there closes the one he sees' ($gone -ge 0) "$gone ms; $(Known) known"
Once { Press 'Super+W' } ' chord name=SUPER+W ' 3 | Out-Null; Pause 1000 'one that was asked to close may take a moment to go'; $open = @($apps | Where-Object { -not $_.Process.HasExited }).Count
Check 'and with none to be seen it closes none' ($open -eq 5 -and (Known) -eq 6) "$open of 5 run, $(Known) known; in front $((Foreground))"
$asked = Asked; Check 'all that asked none that stayed behind for anything' ((Most $asked 'Calls') -eq 0) (Say-Asked $asked)
Watched; $ms = Go 'Win+Ctrl+Left' '0 0 0 0 0'; $asked = Asked; $now = Now; Shot 'back'
Check 'set-up: back again, Windows shows them' ($ms -ge 0) "$ms ms; hidden how: $(Ways), the dialog $([Left]::How($dialog))"
Check 'back again every window is where it was' ($now -eq $was) $now
Check 'and none was seen anywhere else on the way' ((Most $asked 'Moves') -eq 0) (Say-Asked $asked)
Check 'and what is on them still says the same' ((Bits) -eq $bits) "$bits, then $(Bits)"
# As fast as Windows takes the keys, so that looks fall in between.
Watched; foreach ($i in 1..6) { Press 'Win+Ctrl+Right'; Pause (30 * $i) 'a hand that is this fast'; Press 'Win+Ctrl+Left'; Pause (40 * $i) 'and this fast' }; $ms = Until 5 { (Ways) -eq '0 0 0 0 0' }; Pause 3000 'Noren writes nothing of being through with the last of them, and what it did late has to show'; $asked = Asked; $now = Now
Check 'six times to and fro, and every window is where it was' ($ms -ge 0 -and $now -eq $was) $now
Check 'and none has moved' ((Most $asked 'Moves') -eq 0) (Say-Asked $asked)
Check 'and what is on them says the same after that' ((Bits) -eq $bits) "$bits, then $(Bits)"
Copy-Item C:\t\run\hypr\rig\hyprland.log "$Out\hyprland-desktops.log"; Hypr-Do 'hl.dsp.exit()'; Gone; Close-Apps $apps

# ---- Moved to another monitor by hand while none of us runs ----

Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Hand {
  [DllImport("user32")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int t, uint how);
  [DllImport("user32")] static extern bool ShowWindowAsync(IntPtr h, int how); [DllImport("user32")] public static extern bool IsIconic(IntPtr h);
  [DllImport("user32")] static extern bool SendNotifyMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  // Without another window getting the keyboard for it.
  public static void Down(IntPtr h) { ShowWindowAsync(h, 7); }
  public static void Changed(int w, int h) { SendNotifyMessageW(new IntPtr(0xFFFF), 0x7E, new IntPtr(32), new IntPtr(h << 16 | w)); }
}
'@
$two = '1 GSM7714 Left 0 0 960 1066', '2 DEL40A3 Right 960 0 958 1066'; Put-Screens $hypr $two
function Stop-Them { Hypr-Do 'hl.dsp.exit()'; if ((Until 8 { -not (Get-Process winmakase-hypr -ErrorAction SilentlyContinue) }) -lt 0) { throw 'NOT A RESULT: the stand-in does not end' } }
# Where each of them is: its monitor by where most of it lies, its workspace and its place.
function Where-Is([string]$Title) { $p = Place $Title; $c = Client $Title; [pscustomobject]@{ side = $(if ($p.X + $p.W / 2 -lt 960) { 'left' } else { 'right' }); workspace = "$($c.workspace.name)"; at = "$($p.W)x$($p.H)+$($p.X)+$($p.Y)" } }
function Say($w) { "$($w.side), workspace $($w.workspace), $($w.at)" }
function Again([string[]]$Titles) { Settled { Start-Hypr; Until 8 { @($Titles | Where-Object { Client $_ }).Count -eq $Titles.Count } } $Titles.Count 'Admit' | Out-Null; Pause 1000 $late }

try {
Make-Demo; Start-Hypr | Out-Host; Check-Screens 2 'at the start'
$left = (Hyprctl monitors | ForEach-Object { $_ } | Where-Object { $_.x -eq 0 }).name
foreach ($round in 'alone', 'beside one that stays') {
  $moves = "moves-$($round -replace ' ', '-')"; $all = @($moves); Settled { Hypr-Do "hl.dsp.focus({ monitor = '$left' })" } | Out-Null; Settled { Open-Demo $moves 'SteelBlue' } 1 'Admit' | Out-Null
  if ($round -ne 'alone') { $all += 'stays'; Settled { Open-Demo 'stays' 'SeaGreen' } 1 'Admit' | Out-Null }
  if ($gone = @($all | Where-Object { -not (Place $_) })) { throw "NOT A RESULT: these have no window: $($gone -join ', ')" }
  $was = @($all | ForEach-Object { Where-Is $_ }); Check "set-up: $round, all lie on the left" (-not @($was | Where-Object { $_.side -ne 'left' })) (($was | ForEach-Object { Say $_ }) -join '; ')
  Stop-Them; Again $all; $now = @($all | ForEach-Object { Where-Is $_ })
  Check "$round, a start after nobody has moved anything changes nothing" ((($was | ForEach-Object { Say $_ }) -join '; ') -eq (($now | ForEach-Object { Say $_ }) -join '; ')) "before: $(($was | ForEach-Object { Say $_ }) -join '; '); after: $(($now | ForEach-Object { Say $_ }) -join '; ')"
  Stop-Them; $h = (Place $moves).Handle; $null = [Hand]::SetWindowPos([IntPtr]$h, [IntPtr]::Zero, 1100, 200, 600, 500, 0x14); Until 2 { (Place $moves).X -eq 1100 } | Out-Null; $hand = Place $moves
  Again $all; $it = Where-Is $moves; Shot ($round -replace ' ', '-')
  Check "$round, one that somebody has moved to the right stays there" ($hand.X -eq 1100 -and $it.side -eq 'right' -and $it.workspace -ne $was[0].workspace) "it was $(Say $was[0]); by hand at $($hand.X),$($hand.Y); now $(Say $it)"
  if ($round -ne 'alone') { $s = Where-Is 'stays'; Check 'and the other is where it was' ($s.side -eq 'left' -and $s.workspace -eq $was[1].workspace) "before: $(Say $was[1]); now $(Say $s)" }
  Close-Demos; Until 5 { -not (Client $moves) } | Out-Null
}

# ---- The monitor under the mouse, beside a window that is nobody's ----

# A notice of Windows' own or a program in the tray has a window that we do not list. While one was in front the mouse counted for nothing, and the launcher opened on the monitor from before (lane1, 27 December, 05:04).
Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing -OutputType WindowsApplication -OutputAssembly C:\t\run\notice.exe @'
using System.Drawing; using System.Windows.Forms;
static class Notice { [System.STAThread] static void Main() { Application.Run(new Form { Text = "a notice", FormBorderStyle = FormBorderStyle.FixedToolWindow, ShowInTaskbar = false, StartPosition = FormStartPosition.Manual, Location = new Point(300, 400), Size = new Size(300, 200), BackColor = Color.Khaki }); } }
'@
function Mouse-To([int]$X, [int]$Y) { foreach ($step in 3, 0) { [Desk]::SetCursorPos($X - $step, $Y) | Out-Null; [Desk]::mouse_event(1, 2, 0, 0, [UIntPtr]::Zero) } }
function Active-Monitor { @(Hyprctl monitors | ForEach-Object { $_ } | Where-Object { $_.focused } | ForEach-Object { $_.x }) -join ',' }
Mouse-To 200 900; $notice = Start-Process C:\t\run\notice.exe -PassThru; $null = Until 5 { Place 'a notice' }; Click 450 415; Must 'set-up: a window that we do not list is in front, with the mouse on the left monitor' ((Until 3 { (Foreground) -eq 'a notice' }) -ge 0 -and -not (Client 'a notice') -and (Active-Monitor) -eq '0') "in front: $(Foreground); active: the monitor at $(Active-Monitor)"
$went = foreach ($at in 1500, 200, 1600) { Mouse-To $at 900; $want = if ($at -gt 960) { '960' } else { '0' }; $ms = Until 2 { (Active-Monitor) -eq $want }; "to $($at): the monitor at $(Active-Monitor) after $ms ms" }
Check 'beside it the monitor under the mouse is the active one, where the launcher opens' (-not @($went | Where-Object { $_ -like '*-1 ms' })) ($went -join '; ')
Check 'and it keeps the keyboard' ((Foreground) -eq 'a notice') (Foreground); $notice.Kill(); $null = $notice.WaitForExit(3000)
# Two workspaces cannot distinguish the two directions. Three on the left, with
# the keyboard on the right and the pointer in the gap above the left tile.
. C:\t\tiler\wheel.ps1
function Shown-On([int]$X) { (Hyprctl monitors | ForEach-Object { $_ } | Where-Object { $_.x -eq $X }).activeWorkspace.id }
function Wheel-Target {
  $point = [Windows.Forms.Cursor]::Position
  [Desk]::At($point.X, $point.Y).Title
}
$right = (Hyprctl monitors | ForEach-Object { $_ } | Where-Object { $_.x -eq 960 }).name
Settled { Hypr-Do "hl.dsp.focus({ monitor = '$right' })"; Open-Demo 'keyboard' 'SeaGreen' } 1 'Admit' | Out-Null
$there = Shown-On 960
Settled { Hypr-Do "hl.dsp.focus({ monitor = '$left' })" } | Out-Null
$first = Shown-On 0
$second = $first + 1; $third = $first + 2
$scrolls = Start-Process C:\t\run\scrolls.exe -PassThru
try {
  Come-Up 'scrolls'
  foreach ($num in $second,$third) {
    To $num
    Settled { Open-Demo "page$num" 'SteelBlue' } 1 'Admit' | Out-Null
    Must "workspace $num belongs to the left monitor" ((Shown-On 0) -eq $num -and (Shown-On 960) -eq $there -and (Where-Is "page$num").side -eq 'left') "left $(Shown-On 0), right $(Shown-On 960)"
  }
  # The single-screen row checks the default delay. Here every turn must count.
  [Desk]::Request($hyprPipe, 'eval hl.config({ binds = { scroll_event_delay = 0 } })') | Out-Null
  foreach ($mode in 0,1) {
    if ($mode) { Follow-Windows }
    To $first
    Mouse-To 400 500
    $ready = Until 3 { (Hyprctl 'getoption input:follow_mouse').int -eq $mode -and (Foreground) -eq 'scrolls' -and (Wheel-Target) -eq 'scrolls' }
    $over = Wheel-Target
    Must "mode $mode plain wheel over its own window" ($ready -ge 0 -and $over -eq 'scrolls' -and (Foreground) -eq 'scrolls') "over $over, front $(Foreground)"
    Turn -120
    $plain = if ($mode) { '-120 -120' } else { '-120' }
    $heardIt = Until 2 { (Heard) -eq $plain }
    $leftNow = Shown-On 0; $rightNow = Shown-On 960
    Check "mode $mode the program hears a plain wheel" ($heardIt -ge 0 -and $leftNow -eq $first -and $rightNow -eq $there) "over $over, now $(Wheel-Target), heard $(Heard), left/right $leftNow/$rightNow"
    Settled { Hypr-Do "hl.dsp.focus({ window = 'title:^keyboard$' })" } | Out-Null
    # The placement can settle before Windows gives the keyboard and the cursor follows.
    Must "mode $mode the pointer followed focus to the right" ((Until 3 { (Foreground) -eq 'keyboard' -and [Windows.Forms.Cursor]::Position.X -ge 960 }) -ge 0) ([Windows.Forms.Cursor]::Position)
    Mouse-To 400 1
    Must "mode $mode pointer left and keyboard right" ((Until 3 { (Active-Monitor) -eq '0' -and (Foreground) -eq 'keyboard' -and (Where-Is 'keyboard').side -eq 'right' }) -ge 0) "monitor $(Active-Monitor), keyboard $(Foreground)"
    [Hyp]::Key((Code 'Super'), $true)
    try {
      foreach ($by in -120,120) {
        $want = if ($by -lt 0) { $second,$third,$first } else { $third,$second,$first }
        $got = foreach ($step in 1..3) {
          $from = Shown-On 0
          Turn $by
          Until 2 { (Shown-On 0) -ne $from } | Out-Null
          "$(Shown-On 0)/$(Shown-On 960)"
        }
        $expected = @($want | ForEach-Object { "$_/$there" })
        Check "mode $mode Super wheel $by wraps on the pointer monitor" (($got -join ' ') -eq ($expected -join ' ') -and (Heard) -eq $plain) "left/right $got, wanted $expected, heard $(Heard)"
      }
    } finally { [Hyp]::Key((Code 'Super'), $false) }
  }
} finally { Close-Demos; if (-not $scrolls.HasExited) { $scrolls.Kill() } }

Stop-Them

# ---- Minimised by Windows while none of us runs, as the monitors went ----

# A switch takes the monitors to another PC when our session is not there, and it starts before they are back. The switch has a screen of its own, and the config says that it is none. Windows
# minimises each window whose monitor has gone, and brings it up again by itself or does not: with three real monitors it left 8 of 13 down (monitors/1227-0525-soft-lost1), and kit fourteen
# took each of them for one that its user had minimised. This script does what Windows did there, and brings none up. The one that its user had put into the dock before has to stay there.
$lua = 'C:\t\home\.config\hypr\monitors.lua'; New-Item -ItemType Directory -Force (Split-Path $lua) | Out-Null; Copy-Item C:\t\omarchy\config\hypr\* (Split-Path $lua) -Recurse -Force; Must 'set-up: the user has a file for monitors' (Test-Path $lua) $lua; [IO.File]::AppendAllText($lua, "`nhl.monitor({ output = `"desc:HDMI`", disabled = true })`n")
Start-Hypr | Out-Host; $names = 'left1', 'left2', 'right', 'down'; $right = (Hyprctl monitors | ForEach-Object { $_ } | Where-Object { $_.x -eq 960 }).name
foreach ($n in $names) { $m = if ($n -like 'left*') { $left } else { $right }; Settled { Hypr-Do "hl.dsp.focus({ monitor = '$m' })" } | Out-Null; Settled { Open-Demo $n 'SteelBlue' } 1 'Admit' | Out-Null }
$h = @{}; foreach ($n in $names) { $h[$n] = [IntPtr](Place $n).Handle }; Settled { Hypr-Do "hl.dsp.window.move({ workspace = 'special:minimized', follow = false, window = 'title:^down$' })" } | Out-Null; Must 'set-up: the user has put one into the dock' ((Until 5 { (Client 'down').workspace.name -like 'special:minimized*' }) -ge 0) "$((Client 'down').workspace.name)"; Pause 1000 $late
$up = $names | Where-Object { $_ -ne 'down' }; function How-It-Is { ($up | ForEach-Object { "$_ $(if ([Hand]::IsIconic($h[$_])) { 'minimised' } else { Say (Where-Is $_) })" }) -join '; ' }
$was = How-It-Is; Must 'set-up: two tiles on the left and one on the right' ((Where-Is 'left1').side -eq 'left' -and (Where-Is 'left2').side -eq 'left' -and (Where-Is 'right').side -eq 'right' -and $was -notlike '*minimised*') $was
Stop-Them; [IO.File]::WriteAllLines('C:\screens\screens.txt', [string[]]@('3 TXD0001 HDMI 0 0 1918 1066')); foreach ($n in $names) { [Hand]::Down($h[$n]) }; Must 'set-up: Windows has minimised them all' ((Until 5 { -not @($names | Where-Object { -not [Hand]::IsIconic($h[$_]) }) }) -ge 0) (How-It-Is)
Start-Hypr | Out-Host; Pause 1500 'the switch stays on the other PC for longer than a start takes, and nothing of ours says that it waits'; Must 'set-up: with the screen of the switch alone there is no monitor' (-not @(Hyprctl monitors | ForEach-Object { $_ }).Count) "$(@(Hyprctl monitors | ForEach-Object { $_ }).Count)"; Must 'set-up: they are all still down then' (-not @($names | Where-Object { -not [Hand]::IsIconic($h[$_]) })) (How-It-Is)
[IO.File]::WriteAllLines('C:\screens\screens.txt', [string[]]$two); [Desk]::OwnChange(); [Hand]::Changed((Width), (Height)); $ms = Until 10 { (How-It-Is) -eq $was }; Pause 1000 $late; Shot 'minimised-by-windows'
Check 'what Windows minimised with none of us there comes up again, each in its place' ($ms -ge 0 -and (How-It-Is) -eq $was) "after $ms ms: $(How-It-Is); it was: $was"
Check 'and what its user had put into the dock stays there' ((Client 'down').workspace.name -like 'special:minimized*') "$((Client 'down').workspace.name)"
Copy-Item C:\t\run\hypr\rig\hyprland.log "$Out\hyprland-minimised.log"; Remove-Item (Split-Path $lua) -Recurse -Force; Close-Demos; Stop-Them
} finally { Remove-Item C:\screens\screens.txt -ErrorAction SilentlyContinue } # without it the library does nothing, for whoever is next here
