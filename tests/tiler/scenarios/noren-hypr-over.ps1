# Everything that Noren places lies over the shell's wallpaper, always: also when its own windows have come to lie under it, as they did at every second start
# after a kill (next-dead-packed-1225-023126), when the shell is started again and when the theme changes. Under it, what is hidden is behind the wallpaper if Noren
# ends, and a click on an empty workspace goes to the shell. The shell's window does not let itself be put anywhere, so here ours are put under it, by this script,
# and the first look after that has to say so: an arm in which it does not is no result.
# The gate runs it with -Person, as only then an administrator's window is open. Without, everything about that window is left out and the rest is the same. It is asked behind session-wayback, in
# the same sign-in, and needs nothing of a new one but that nobody else's Noren, shell or keeper is left.
# Takes long: Windows starts again and somebody signs in who is no administrator until he is asked, and that is more than half of it
. C:\t\tiler\behind.ps1
. C:\t\hypr\tools.ps1; . $asNoren
. C:\t\tiler\apps.ps1
. C:\t\tiler\over-under.ps1
$left = @(Get-Process winmakase-hypr, winmakase-session, quickshell, charmap -ErrorAction SilentlyContinue).Name
Must 'set-up: nobody else''s Noren, shell or keeper runs, and no window of the scenario before' (-not $left) ($left -join ', ')
Note 'the shell' (Get-FileHash C:\t\qs\bin\quickshell.exe).Hash
Add-Type @'
using System; using System.Diagnostics; using System.Runtime.InteropServices; using System.Text; using System.Threading;
public static class Force {
  delegate bool Each(IntPtr h, IntPtr x);
  [DllImport("user32")] static extern bool EnumWindows(Each e, IntPtr x); [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h); [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr GetPropW(IntPtr h, string s); [DllImport("user32")] static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int t, uint flags); [DllImport("user32")] static extern IntPtr GetWindow(IntPtr h, uint which);
  public static IntPtr Wallpaper, Backdrop, Sheet;
  // Whether one is over our backdrop, and so to be seen on every workspace.
  public static bool Over(IntPtr h) { Look(); int n = 0, at = -1, back = -1; EnumWindows(delegate(IntPtr w, IntPtr x) { n++; if (w == h) at = n; if (w == Backdrop) back = n; return true; }, IntPtr.Zero); return at >= 0 && back >= 0 && at < back; }
  // Under all of ours that are seen, and right over the backdrop.
  public static void Lower(IntPtr h) { Look(); var above = GetWindow(Backdrop, 3); if (above != h && above != IntPtr.Zero) SetWindowPos(h, above, 0, 0, 0, 0, 0x413); }
  // Whether the last of ours is over the wallpaper.
  static bool Look() { int n = 0, paper = -1, last = -1; Wallpaper = Backdrop = Sheet = IntPtr.Zero; EnumWindows(delegate(IntPtr h, IntPtr x) { n++; if (!IsWindowVisible(h)) return true; var s = new StringBuilder(80); GetClassNameW(h, s, 80); var c = s.ToString(); if (c == "noren-backdrop") { Backdrop = h; last = n; } if (c == "noren-sheet") { Sheet = h; last = n; } if (GetPropW(h, "winmakase-wallpaper") != IntPtr.Zero) { Wallpaper = h; paper = n; } return true; }, IntPtr.Zero); return paper > last; }
  // Puts ours under it without asking them, and asks at once who is above the backdrop now. A look at all windows takes some ms, and by then Noren may have put
  // them back. Then it looks until they are over it again: after how many ms they were.
  public static string Under() {
    if (!Look() || Wallpaper == IntPtr.Zero || Backdrop == IntPtr.Zero) return "they were not over it before that"; var c = Stopwatch.StartNew();
    SetWindowPos(Backdrop, Wallpaper, 0, 0, 0, 0, 0x413); var above = GetWindow(Backdrop, 3); SetWindowPos(Sheet, Backdrop, 0, 0, 0, 0, 0x413); if (above != Wallpaper) return "they did not go under it";
    while (c.ElapsedMilliseconds < 5000) { if (Look()) return "under " + c.Elapsed.TotalMilliseconds.ToString("0.0"); Thread.Sleep(1); } return "under for good";
  }
}
'@
$names = 'a', 'b', 'c'
function Go([int]$To) { Hypr-Do "hl.dsp.focus({ workspace = $To })"; Until 5 { (Workspace) -eq $To } | Out-Null; Start-Sleep 1 }
function Seen-Now { $all = foreach ($n in $names) { $w = Place "noren-try $n"; if ($w) { $at = [Desk]::At([int]($w.X + $w.W / 2), [int]($w.Y + $w.H / 2)); if ($at.Handle -eq $w.Handle) { $n } } }; "$($all -join '')" }
# Which of the program's windows lie under the wallpaper.
function Behind-It { $over = $true; $all = foreach ($w in [Desk]::Visible()) { if ([IntPtr]$w.Handle -eq [Force]::Wallpaper) { $over = $false } elseif (-not $over -and $w.Title -like 'noren-try *') { $w.Title.Substring(10) } }; "$($all -join '')" }
function Log-Lines { @(Get-ChildItem C:\t\home\.local\state\winmakase\logs\hypr-*.log | Sort-Object CreationTime | Get-Content) }
# With -Person an administrator's window is open, and Windows lets none of ours go right under that one. It is on every workspace, and so over our backdrop.
$boss = (Get-Variable boss -ErrorAction SilentlyContinue).Value; $admin = if ($boss) { $boss.Refresh(); [IntPtr]$boss.MainWindowHandle } else { [IntPtr]::Zero }; function Admin-Seen { $admin -eq [IntPtr]::Zero -or [Force]::Over($admin) }
function Is-Right([string]$What) { $ms = Until 5 { (Over-Under).State -eq 'over' }; Start-Sleep -Milliseconds 500; $u = Over-Under; $b = Behind-It; if ($boss) { Check "$($What): the administrator's window is over our backdrop" (Admin-Seen) '' }; Check "$($What): everything lies over the wallpaper" ($u.State -eq 'over' -and -not $b) "$(if ($ms -lt 0) { 'not within 5 s' } else { "after $ms ms" }); windows under it: '$b'; $($u.Text)" }
$env:WINMAKASE_PROFILE = '1'; Start-Shell | Out-Host; Start-Sleep 3
if ((Over-Under).State -eq 'no answer') { $t = (Over-Under).Text; Stop-Process -Id $shell.Id -Force; Must 'the shell marks its wallpaper window' $false $t }
# An administrator's window that is in front keeps the keyboard and lies over our tiles: Windows lets nobody without his rights change that, Noren's asking is refused and it hears no chord.
# So Noren never gives such a window the keyboard by itself, not at its start either. When the user has clicked on it, what comes of that is written down here and is no fault. A click beside it is his
# way out. From then on it lies right over the backdrop, under whatever of ours is seen.
function In-Front { [Desk]::Describe([Desk]::GetForegroundWindow()).Class }
if ($boss) {
  $boss.Refresh(); $gave = @(Log-Lines | Where-Object { $_ -match " noren-focus .* class=$($boss.ProcessName) " }); Check 'after the start the administrator''s window does not have the keyboard, and Noren never gave it' ((In-Front) -ne 'ConsoleWindowClass' -and -not $gave) "over our backdrop: $(Admin-Seen); in front: $(In-Front); $($gave.Count) requests for it"
  # Until e10ae378 Noren's start put the backdrop over it, and it was to be seen on no workspace.
  Check 'and it is over our backdrop, as it was open before the start' (Admin-Seen) ''
  # The judge has his rights, and brings it where the user has it who has called it up from the taskbar or with Win+Tab.
  [Force]::Lower($admin); Start-Sleep 1; Click 300 ((Height) - 300); Must 'set-up: a click on the administrator''s window puts it in front' ((Until 3 { (In-Front) -eq 'ConsoleWindowClass' }) -ge 0) (In-Front); $n = (Log-Lines).Count; Go 2; $x = Open-App 'x'; Start-Sleep 3; $w = Place 'noren-try x'; $on = [Desk]::At([int]($w.X + $w.W / 4), [int]($w.Y + $w.H * 3 / 4))
  $keys = @(Log-Lines | Select-Object -Skip $n | Where-Object { $_ -match ' noren-focus .* key=(\S+)' } | ForEach-Object { if ($_ -match ' key=(\S+)') { $Matches[1] } })
  # Windows refuses those two, and that is what this part is about. Any other odd line counts at the end.
  $meant = @(Log-Lines | Select-Object -Skip $n | Where-Object { $_ -match " odd .*what=focus-refused .*front=$($boss.ProcessName)" }); $asks = @((Log-Lines) -match ' noren-focus .* class=noren-try '); Must 'set-up: the log names whom Noren asks for' ($asks.Count -ge 1) "$($asks.Count) lines for our own windows"; Note 'with it in front a window opens on another workspace' "Noren's requests for the keyboard: $($keys -join ', '); in front then: $(In-Front); where the two lie over each other $($on.Class) is seen"; Shot 'administrator-in-front' | Out-Null
  Close-Apps @($x); Start-Sleep 1; Click ([int]((Width) * 0.9)) ([int]((Height) * 0.3)); $ms = Until 3 { (In-Front) -eq 'noren-backdrop' }; Check 'a click beside the administrator''s window gives the keyboard back to ours' ($ms -ge 0) "after $ms ms; in front: $(In-Front)"
  # The bar is the other way out. With the click Windows lets the shell bring a window to the front, and not Noren, who does it, and the key by which he helps himself does not reach him while an
  # administrator's window is in front, or one that keeps every key, as a remote PC's does (tmp-out-1226-205845). So the shell has to hand its right on.
  [Force]::Lower($admin); Start-Sleep 1; Click 300 ((Height) - 300); Must 'set-up: a second click puts it in front again' ((Until 3 { (In-Front) -eq 'ConsoleWindowClass' }) -ge 0) (In-Front)
  Click 14 13; $ms = Until 3 { (In-Front) -like 'Qt*' }; $f = In-Front; Shot 'menu-over-the-administrator' | Out-Null; Check 'a click on the menu button in the bar takes the keyboard from the administrator''s window too' ($ms -ge 0) "after $ms ms; in front: $f"
  # With the menu closed the keyboard is back with whom had it, as on Hyprland, also when that is an administrator's window. So the desk is clicked once more.
  if ($ms -ge 0) { Press 'Esc'; $shut = Until 3 { (In-Front) -notlike 'Qt*' }; Check 'and Escape closes the menu' ($shut -ge 0) "after $shut ms; in front: $(In-Front)"; if ($shut -lt 0) { Click ([int]((Width) * 0.9)) ([int]((Height) * 0.3)); $null = Until 3 { (In-Front) -notlike 'Qt*' } } }
  Click ([int]((Width) * 0.9)) ([int]((Height) * 0.3)); Start-Sleep 1
  # The focus follows the mouse, and it counts only when it has moved.
  Follow-Windows
  [Force]::Lower($admin); Start-Sleep 1; $n = (Log-Lines).Count; foreach ($at in @(((Width) * 0.9), ((Height) * 0.3)), @(300, ((Height) - 300)), @(320, ((Height) - 280))) { [Desk]::SetCursorPos([int]$at[0], [int]$at[1]) | Out-Null; [Desk]::mouse_event(1, 3, 3, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 700 }
  $on = [Desk]::At(320, (Height) - 280).Class; $keys = @(Log-Lines | Select-Object -Skip $n | Where-Object { $_ -match ' noren-focus ' }); Check 'the mouse passes over the administrator''s window: Noren asks for nobody' ($on -eq 'ConsoleWindowClass' -and -not $keys) "under the mouse: $on; $($keys.Count) requests"
  if ($ms -ge 0) { Check 'and ours keep the keyboard' ((In-Front) -eq 'noren-backdrop') "in front: $(In-Front)" }
  # One of ours is closed, and right behind it, on the same workspace, lies the administrator's window, which was used last before it. Up to b5e0054 that one got the keyboard then, and our
  # chords were dead until the next click. The mouse is over it all the time.
  Go 1; $y = Open-App 'y'; Until 5 { (Foreground) -eq 'noren-try y' } | Out-Null; [Force]::Lower($admin); Start-Sleep 1; $f = Foreground; $over = [Desk]::At(320, (Height) - 280); $back = Admin-Seen; $c = @(Hyprctl clients | ForEach-Object { $_ } | Where-Object { $_.class -eq $boss.ProcessName })[0]
  $n = (Log-Lines).Count; Press 'Super+W'; $gone = Until 5 { $y.Process.HasExited }; Start-Sleep 2; $then = In-Front; $on = [Desk]::At(320, (Height) - 280).Class; $keys = @(Log-Lines | Select-Object -Skip $n | Where-Object { $_ -match " noren-focus .* class=$($boss.ProcessName) " }); Shot 'administrator-behind' | Out-Null
  Must 'set-up: the administrator''s window lay behind ours on the same workspace, and is seen there when Super+W has closed ours' ($f -eq 'noren-try y' -and $over.Handle -eq $y.Handle -and $back -and "$($c.workspace.id)" -eq '1' -and $gone -ge 0 -and $on -eq 'ConsoleWindowClass') "in front before it: $f; over the administrator's window: $($over.Class) $($over.Title); that one over our backdrop: $back, on workspace $($c.workspace.id); ours was gone after $gone ms; at the same place then: $on"
  Check 'an administrator''s window behind one that is closed does not get the keyboard, and Noren never gave it' ($then -ne 'ConsoleWindowClass' -and -not $keys) "in front: $then; $($keys.Count) requests for it"
  if ($then -eq 'ConsoleWindowClass') { Click ([int]((Width) * 0.9)) ([int]((Height) * 0.3)); Start-Sleep 1 } # so that what follows is judged by itself
}
Go 2; $apps = foreach ($n in $names) { Open-App $n; Start-Sleep -Milliseconds 700 }; Until 5 { -not @($names | Where-Object { -not (Place "noren-try $_") }) } | Out-Null
# What is asked of a window it does in its own time, and one that hangs not at all. Then it lies under its neighbour, and nothing after this would say anything.
function Not-There { @($names | Where-Object { $c = Client "noren-try $_"; $w = Place "noren-try $_"; -not $c -or -not $w -or [math]::Abs($c.size[0] - $w.W) -gt 24 -or [math]::Abs($c.size[1] - $w.H) -gt 24 }) }
$ms = Until 5 { -not @(Not-There) }; Must 'set-up: each of the three has the size of its tile' ($ms -ge 0) "after $ms ms; not: $((Not-There) -join ', ')"
if ($boss) { [Force]::Lower($admin) }; Start-Sleep 1; $there = Seen-Now
$over = foreach ($n in $names) { $w = Place "noren-try $n"; if ($w) { $x = [int]($w.X + $w.W / 2); $y = [int]($w.Y + $w.H / 2); $at = [Desk]::At($x, $y); "$($n) ($('{0:x}' -f $w.Handle), $($w.X),$($w.Y) $($w.W)x$($w.H)): at $x,$y is $('{0:x}' -f $at.Handle) $($at.Class) '$(if ($at.Class -like 'noren*') { $at.Title })'" } }; Note 'what is seen at the middle of each of the three' ($over -join '; '); Shot 'three' | Out-Null; Go 1; $here = Open-App 'here'; Start-Sleep 2
if ($boss) { [Force]::Lower($admin); Start-Sleep 1; Note 'the administrator''s window from here on' "over our backdrop: $(Admin-Seen); in front: $(In-Front)" }
Must 'three windows were seen on workspace 2 and are hidden now' ($there -eq 'abc' -and (Seen-Now) -eq '') "seen there '$there', now '$(Seen-Now)'"
Is-Right 'before anything'
$took = @(foreach ($i in 1..3) { $u = [Force]::Under(); $u; if ($u -eq 'under for good') { break }; Start-Sleep 1 }); $made = @($took | Where-Object { $_ -like 'under *' }); $ms = @($made | Where-Object { $_ -match '^under [\d.]+$' })
Check 'set-up: ours lie under it when they have been put there' ($made.Count -eq $took.Count) ($took -join '; ')
Check 'put under it three times, they are over it again each time' ($ms.Count -eq 3) "found over it again after so many ms at the latest: $($took -join '; ')"; Is-Right 'after that'
$was = [Force]::Wallpaper; Stop-Process -Id $shell.Id -Force; Start-Sleep 1; Start-Shell | Out-Host; Until 20 { (Over-Under).State -ne 'no answer' } | Out-Null; $null = [Force]::Under(); Note 'the shell started again' "its window was $was and is $([Force]::Wallpaper)"; Is-Right 'the shell started again, and ours put under it'
& C:\t\cmds\omarchy-theme-set.exe nord | Out-Null; Start-Sleep 3; Is-Right 'the theme changed'
$tile = Place 'noren-try here'; $on = [Desk]::At([int]($tile.X + $tile.W / 2), [int]($tile.Y + $tile.H / 2)); Check 'the window on this workspace is seen' ($on.Handle -eq $tile.Handle) "there: $($on.Class)"
# An empty workspace: whom does a click belong to, and has the next window the keyboard?
Go 3; $null = [Force]::Under(); Start-Sleep 1; [Desk]::SetCursorPos([int]((Width) / 2), [int]((Height) / 2)) | Out-Null; [Desk]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [Desk]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep 1; $f = [Desk]::Describe([Desk]::GetForegroundWindow())
Check 'a click on an empty workspace is for our backdrop' ($f.Class -eq 'noren-backdrop') "in front after it: $($f.Class)"; $next = Open-App 'next'; $ms = Until 3 { (Foreground) -eq 'noren-try next' }; Check 'and the window that opens next has the keyboard' ($ms -ge 0) "after $ms ms; in front: $(Foreground)"; Close-Apps @($next); Go 1
Start-Sleep 2; $had = Log-Lines; $n = $had.Count; $not = @('noren-place', 'noren-focus', 'noren-monitors' | Where-Object { -not ($had -match " $_ ") }); Must 'set-up: the log has a line of each kind from before that' (-not $not) "none of: $($not -join ', ')"; Start-Sleep 10; $new = @(Log-Lines | Select-Object -Skip $n | Where-Object { $_ -match ' noren-(place|focus|monitors) | odd ' }); Check 'at rest nothing is asked of any window, for 10 s' (-not $new) "$($new.Count) lines; $($new | Select-Object -First 2)"
$odd = @(Log-Lines | Where-Object { $_ -match ' odd .*what=' -and $meant -notcontains $_ }); Check 'nothing odd was written' (-not $odd) "$($odd.Count) lines beside the $(@($meant).Count) refusals that were meant; $($odd | Select-Object -First 3 | ForEach-Object { $_.Substring(11) })"
Must-Find { @((Log-Lines) -match ' odd .*what=let-go').Count }
$null = [Force]::Under(); Start-Sleep 1; $id = (Get-Process winmakase-hypr).Id; Stop-Process -Id $id -Force; Until 5 { -not (Get-Process -Id $id -ErrorAction SilentlyContinue) } | Out-Null; Start-Sleep 1; Close-Apps @($here); Start-Sleep 1
$seen = Seen-Now; Shot 'ended' | Out-Null; Check 'ended hard a second after ours were put under it, all three that were hidden are seen' ($seen -eq 'abc') "seen '$seen', under the wallpaper '$(Behind-It)'"
Copy-Item C:\t\home\.local\state\winmakase\logs\hypr-*.log $Out -ErrorAction SilentlyContinue; Close-Apps $apps; Stop-Process -Id $shell.Id -Force -ErrorAction SilentlyContinue
