# The stand-in's own hypr-display with Noren behind it: the display goes and comes back, the config switches the only monitor off, and a
# window over the whole desktop that nobody sees.
# Its plain numbers for workspaces are right in a lane with one screen, and wrong on a PC with more: there each monitor has ten of its own, and Super+3 on the third goes to 23.
. C:\t\tiler\behind.ps1
# The display goes away and comes back, as a KVM has it, with windows on two workspaces. Then the config switches off the only
# monitor there is, which is what it can say of the screen a KVM pretends to be. The Sandbox has one monitor, so nothing here
# shows how windows get back to a second one: crates/winmakase-hypr/tests/monitors.rs does, with a pretend window manager.
# Must have run: quickshell, winmakase-hypr
. C:\t\hypr-tools\trial.ps1
. C:\t\hypr\tools.ps1; . $asNoren
$env:WINMAKASE_HYPR_TRACE = '1'; $env:WINMAKASE_PROFILE = '1'
# To this workspace by its key, until Noren is through with it.
function To([int]$Number) { Settled { Press "Super+$Number" } | Out-Null; Until 3 { (Workspace) -eq $Number } | Out-Null }
Limit 'shell answers' (Start-Shell) 30000
foreach ($w in @('one', 'SteelBlue'), @('two', 'DarkOrange')) { Open-Demo $w[0] $w[1] }
To 3; Settled { Open-Demo 'three' 'SeaGreen' } 1 'Admit' | Out-Null; To 1
function Where-All { (@(Hyprctl clients | ForEach-Object { $_ }) | Sort-Object title | ForEach-Object { "$($_.title) on $($_.workspace.name) at $($_.at -join ',') $($_.size -join 'x'), for Windows $($p = Place $_.title; "$($p.X),$($p.Y) $($p.W)x$($p.H)$(if (Hidden $_.title) { ' hidden' })")" }) -join '; ' }
function Desk-Now { $m = @(Hyprctl monitors); "$(Where-All); showing $($m[0].activeWorkspace.name) of $((@(Hyprctl workspaces | ForEach-Object { $_ }) | ForEach-Object { $_.name } | Sort-Object) -join ' ') on $($m[0].description), $($m[0].width)x$($m[0].height) reserved $($m[0].reserved -join ' ')" }
$was = Desk-Now; Note 'the desk' $was
# Windows tells every window of a program of each change of the monitors, one after the other. With all of ours on the thread that hears of them it stood still for half a second (lane1, 25 December, monitors/1225-2311).
Add-Type 'using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text; public static class Threads { delegate bool Each(IntPtr h, IntPtr l); [DllImport("user32")] static extern bool EnumWindows(Each e, IntPtr l); [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p); [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n); public static string[] Of(int process) { var all = new List<string>(); EnumWindows((h, l) => { uint p; uint t = GetWindowThreadProcessId(h, out p); if (p == process) { var s = new StringBuilder(99); GetClassNameW(h, s, 99); all.Add(t + " " + s); } return true; }, IntPtr.Zero); return all.ToArray(); } }'
$ours = @([Threads]::Of(@(Get-Process winmakase-hypr)[0].Id)); $ear = "$($ours | Where-Object { $_ -match '^\d+ noren$' })" -replace ' .*'
Check 'the thread that hears of the monitors has one window to hear it with' ($ear -and @($ours | Where-Object { $_ -like "$ear *" }).Count -eq 1) "by thread: $($ours -join ', ')"
$gone = Once { Ask-Host 'disconnect' } 'count=0 settled_ms=' 10; Note 'Noren writes that no monitor is there' "after $gone ms"; Note 'monitors without a display' (@(Hyprctl monitors | ForEach-Object { $_ } | ForEach-Object { "$($_.name) $($_.description) $($_.width)x$($_.height) showing $($_.activeWorkspace.name)" }) -join '; '); Note 'windows without a display' (Where-All)
Ask-Host 'connect'; Until 40 { [Desk]::InputDesktop() -eq 'Default' -and (Width) -gt 1800 } | Out-Null
$ms = Until 30 { (Desk-Now) -eq $was }; Shot 'back'
Check 'every window is back where it was, on its workspace' ($ms -ge 0) "after $ms ms. $(Desk-Now)"
Check 'the hidden one is still hidden' (Hidden 'three')
$ms = Until 10 { (Pill) -eq 1 }; Check 'the bar marks the workspace' ($ms -ge 0) "marks $(Pill)"
Press 'Super+3'; $ms = Until 3 { (Workspace) -eq 3 -and -not (Hidden 'three') }; Check 'and shows when asked for' ($ms -ge 0) "in $ms ms"; To 1

# ---- An empty workspace, which the bar has to know its place on ----

To 4; Until 1 { (Pill) -eq 4 } | Out-Null; $m = @(Hyprctl monitors)[0]; $ws = @(Hyprctl workspaces | ForEach-Object { $_ } | Where-Object { $_.id -eq 4 })
Check 'an empty workspace is reported like any other' ($m.activeWorkspace.id -eq 4 -and $ws.Count -eq 1 -and $ws[0].monitor -eq $m.name -and -not $ws[0].hasfullscreen -and -not $m.specialWorkspace.name -and $m.reserved[1] -eq (Strip)) "$($m.activeWorkspace.id) on $($ws[0].monitor), $($ws[0].windows) windows, fullscreen $($ws[0].hasfullscreen)"
Check 'and the bar is there' ((Pill) -eq 4 -and (Bar-Place) -like 'bar on top: True*nothing') "$(Bar-Place), marks $(Pill)"; Shot 'empty'; To 1

# ---- A window over the whole desktop that nobody sees, such as the one an agent draws its mouse cursor in ----

Add-Type -Path C:\t\port\Cover.cs; $o = [Cover]::Overlay(0x080800a0, 0, 0, (Width), (Height)); Pause 2000 'nobody writes that he passes over a window, and one that is taken for a client has to show'; $n = @(Hyprctl clients | ForEach-Object { $_ }).Count
Check 'an unseen window over the desktop is no client and changes nothing' ($n -eq 3 -and (Desk-Now) -eq $was) "$n clients. $(Desk-Now)"
To 4; $ws = @(Hyprctl workspaces | ForEach-Object { $_ } | Where-Object { $_.id -eq 4 }); Check 'nor is anything fullscreen on an empty workspace with it' ($ws[0].windows -eq 0 -and -not $ws[0].hasfullscreen -and @(Hyprctl clients | ForEach-Object { $_ } | Where-Object { $_.fullscreen }).Count -eq 0) "$($ws[0].windows) windows, fullscreen $($ws[0].hasfullscreen)"
To 1; [Cover]::Hide($o)

# ---- The keys that go to another monitor, where there is none ----

foreach ($k in 'Super+Shift+Ctrl+Right', 'Super+Shift+Alt+Right', 'Super+Shift+Alt+Left', 'Ctrl+Alt+Tab') { Once { Press $k } ' hypr chord ' 3 | Out-Null }; Pause 500 'whatever one of them moved has to show'
Check 'with one monitor the keys for the next one change nothing' ((Desk-Now) -eq $was) (Desk-Now)

# ---- The config switches the only monitor off ----

$log = 'C:\t\run\hypr\rig\hyprland.log'; $about = @(Hyprctl monitors)[0].description
$switch = { param($Off) [Desk]::Request($hyprPipe, "eval hl.monitor({ output = `"desc:$about`", disabled = $Off })") }
Note 'the monitor' $about; & $switch 'true'; $ms = Until 5 { @(Hyprctl monitors | ForEach-Object { $_ }).Count -eq 0 }
Check 'a monitor the config switches off is gone' ($ms -ge 0) "$(@(Hyprctl monitors | ForEach-Object { $_ }).Count) monitors after $ms ms"
Pause 3000 'the shell has to live without one for a while'; Check 'the shell lives without one' (Shell-Alive); $places = @(foreach ($t in 'one', 'two') { $p = Place $t; "$t $($p.X),$($p.Y)" }) -join '; '; Note 'windows meanwhile' "$places; $(Where-All)"
& $switch 'false'; $ms = Until 10 { (Desk-Now) -eq $was }; Check 'switched on again, all is as it was' ($ms -ge 0) "after $ms ms. $(Desk-Now)"
$ms = Until 10 { (Pill) -eq 1 }; Shot 'on-again'; Check 'the bar too' ($ms -ge 0) "marks $(Pill), $(Bar-Place)"
# A switch is used all day. Our windows are made once for a monitor and wait hidden while it is away, all but one of them where nobody waits for them.
$back = foreach ($n in 1..3) { & $switch 'true'; Until 5 { @(Hyprctl monitors | ForEach-Object { $_ }).Count -eq 0 } | Out-Null; & $switch 'false'; Until 10 { (Desk-Now) -eq $was } }
$then = @([Threads]::Of(@(Get-Process winmakase-hypr)[0].Id)); $kinds = { param($All) @($All | ForEach-Object { $_ -replace '^\d+ ' } | Where-Object { $_ -like 'noren*' } | Sort-Object) -join ',' }
Check 'after three times more we have the windows we had, and one where the monitors are heard' (@($back | Where-Object { $_ -lt 0 }).Count -eq 0 -and (& $kinds $then) -eq (& $kinds $ours) -and @($then | Where-Object { $_ -like "$ear *" }).Count -eq 1) "back after $($back -join ', ') ms: $(& $kinds $then), and before $(& $kinds $ours)"
Check 'the shell is still running' (Shell-Alive); Check-Omarchy 'after'
Copy-Item $log $Out; Close-Demos
