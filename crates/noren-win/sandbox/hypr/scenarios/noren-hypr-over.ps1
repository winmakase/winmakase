# Everything that Noren places lies over the shell's wallpaper, always: also when its own windows have come to lie under it, as they did at every second start
# after a kill (next-dead-packed-1225-023126), when the shell is started again and when the theme changes. Under it, what is hidden is behind the wallpaper if Noren
# ends, and a click on an empty workspace goes to the shell. The shell's window does not let itself be put anywhere, so here ours are put under it, by this script,
# and the first look after that has to say so: an arm in which it does not is no result.
. C:\t\tiler\behind.ps1
. C:\t\hypr\tools.ps1; . $asNoren
. C:\t\tiler\apps.ps1
. C:\t\tiler\over-under.ps1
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
  public static void Put(IntPtr h, IntPtr after) { SetWindowPos(h, after, 0, 0, 0, 0, 0x413); }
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
function Log-Lines { @(Get-ChildItem C:\t\home\.local\state\winmakase\logs\hypr-*.log | Sort-Object Name | Get-Content) }
# With -Person an administrator's window is open, and Windows lets none of ours go right under that one. It is on every workspace, and so over our backdrop.
$boss = (Get-Variable boss -ErrorAction SilentlyContinue).Value; $admin = if ($boss) { $boss.Refresh(); [IntPtr]$boss.MainWindowHandle } else { [IntPtr]::Zero }; function Admin-Seen { $admin -eq [IntPtr]::Zero -or [Force]::Over($admin) }
function Is-Right([string]$What) { $ms = Until 5 { (Over-Under).State -eq 'over' }; Start-Sleep -Milliseconds 500; $u = Over-Under; $b = Behind-It; if ($boss) { Check "$($What): the administrator's window is over our backdrop" (Admin-Seen) '' }; Check "$($What): everything lies over the wallpaper" ($u.State -eq 'over' -and -not $b) "$(if ($ms -lt 0) { 'not within 5 s' } else { "after $ms ms" }); windows under it: '$b'; $($u.Text)" }
$env:WINMAKASE_PROFILE = '1'; Start-Shell | Out-Host; Start-Sleep 3
if ((Over-Under).State -eq 'no answer') { $t = (Over-Under).Text; Stop-Process -Id $shell.Id -Force; Must 'the shell marks its wallpaper window' $false $t }
Go 2; $apps = foreach ($n in $names) { Open-App $n; Start-Sleep -Milliseconds 700 }; Until 5 { (Hyprctl clients | Measure-Object).Count -eq 3 } | Out-Null; Start-Sleep 1; $there = Seen-Now; Go 1; $here = Open-App 'here'; Start-Sleep 2
if ($boss) { Note 'the administrator''s window at the start' "over our backdrop: $(Admin-Seen)"; [Force]::Put($admin, (Place 'noren-try here').Handle); Start-Sleep 1 }
Must 'three windows were seen on workspace 2 and are hidden now' ($there -eq 'abc' -and (Seen-Now) -eq '') "seen there '$there', now '$(Seen-Now)'"
Is-Right 'before anything'
$took = @(foreach ($i in 1..5) { $u = [Force]::Under(); $u; if ($u -eq 'under for good') { break }; Start-Sleep 1 }); $made = @($took | Where-Object { $_ -like 'under *' }); $ms = @($made | Where-Object { $_ -match '^under [\d.]+$' })
Check 'set-up: ours lie under it when they have been put there' ($made.Count -eq $took.Count) ($took -join '; ')
Check 'put under it five times, they are over it again each time' ($ms.Count -eq 5) "found over it again after so many ms at the latest: $($took -join '; ')"; Is-Right 'after that'
foreach ($i in 1, 2) { $was = [Force]::Wallpaper; Stop-Process -Id $shell.Id -Force; Start-Sleep 1; Start-Shell | Out-Host; Until 20 { (Over-Under).State -ne 'no answer' } | Out-Null; $null = [Force]::Under(); Note "the shell started again, $i" "its window was $was and is $([Force]::Wallpaper)"; Is-Right "the shell started again, $i, and ours put under it" }
& C:\t\cmds\omarchy-theme-set.exe nord | Out-Null; Start-Sleep 3; Is-Right 'the theme changed'
$tile = Place 'noren-try here'; $on = [Desk]::At([int]($tile.X + $tile.W / 2), [int]($tile.Y + $tile.H / 2)); Check 'the window on this workspace is seen' ($on.Handle -eq $tile.Handle) "there: $($on.Class)"
# An empty workspace: whom does a click belong to, and has the next window the keyboard?
Go 3; $null = [Force]::Under(); Start-Sleep 1; [Desk]::SetCursorPos([int]((Width) / 2), [int]((Height) / 2)) | Out-Null; [Desk]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [Desk]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep 1; $f = [Desk]::Describe([Desk]::GetForegroundWindow())
Check 'a click on an empty workspace is for our backdrop' ($f.Class -eq 'noren-backdrop') "in front after it: $($f.Class)"; $next = Open-App 'next'; $ms = Until 3 { (Foreground) -eq 'noren-try next' }; Check 'and the window that opens next has the keyboard' ($ms -ge 0) "after $ms ms; in front: $(Foreground)"; Close-Apps @($next); Go 1
Start-Sleep 5; $n = (Log-Lines).Count; Start-Sleep 20; $new = @(Log-Lines | Select-Object -Skip $n | Where-Object { $_ -match ' noren-(place|focus|monitors) | odd ' }); Check 'at rest nothing is asked of any window, for 20 s' (-not $new) "$($new.Count) lines; $($new | Select-Object -First 2)"
$odd = @(Log-Lines | Where-Object { $_ -match ' odd .*what=' }); Check 'nothing odd was written' (-not $odd) "$($odd.Count) lines; $($odd | Select-Object -First 3 | ForEach-Object { $_.Substring(11) })"
$null = [Force]::Under(); Start-Sleep 1; $id = (Get-Process winmakase-hypr).Id; Stop-Process -Id $id -Force; Until 5 { -not (Get-Process -Id $id -ErrorAction SilentlyContinue) } | Out-Null; Start-Sleep 1; Close-Apps @($here); Start-Sleep 1
$seen = Seen-Now; Shot 'ended' | Out-Null; Check 'ended hard a second after ours were put under it, all three that were hidden are seen' ($seen -eq 'abc') "seen '$seen', under the wallpaper '$(Behind-It)'"
Copy-Item C:\t\home\.local\state\winmakase\logs\hypr-*.log $Out -ErrorAction SilentlyContinue; Close-Apps $apps; Stop-Process -Id $shell.Id -Force -ErrorAction SilentlyContinue
