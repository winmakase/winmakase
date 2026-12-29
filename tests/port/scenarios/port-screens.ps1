# With more than one monitor each has its bar and its dock, a card comes up on the one that has the focus, and all of it is there again after monitors went and came back.
# It alone catches a monitor that is left without a bar or with two, also after changes that the shell only hears of when they are over, one that is switched off and keeps its bar, windows made anew at each turn of a KVM switch, a card or a menu on a monitor where nobody looks, hidden windows that each hold the shell up at every change of Windows, and bars on every monitor, a game's too, from a shell that nobody told which are ours: every other line has one monitor, and a window manager that answers.
# Pretend monitors, each a part of the one screen (the rig's Put-Screens). Explorer has one screen, so its taskbars on other monitors are not in here, nor are other scales than 100 %.
# Must have run: quickshell, winmakase-hypr
. C:\t\port\Signals.ps1
$three = '2 DEL40A3 Panel_0001 0 0 640 1066', '1 GSM7714 Panel_00002+ 640 0 640 1066', '3 GSM5B09 Panel_03 1280 0 638 1066'; $two = $three[0, 1]; $one = , '1 TXD0001 HDMI 0 0 1918 1066'
Add-Type -Namespace Port -Name Hold -MemberDefinition '[DllImport("ntdll.dll")] public static extern int NtSuspendProcess(IntPtr p); [DllImport("ntdll.dll")] public static extern int NtResumeProcess(IntPtr p);'
Add-Type -Path C:\t\port\Cover.cs; Add-Type -Namespace Port -Name Screens -MemberDefinition '[DllImport("user32.dll")] static extern bool SendNotifyMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  public static void Changed(int w, int h) { SendNotifyMessageW(new IntPtr(0xFFFF), 0x7E, new IntPtr(32), new IntPtr(h << 16 | w)); }'
function Set-Screens([string[]]$Lines) { [IO.File]::WriteAllLines('C:\screens\screens.txt', $Lines); [Desk]::OwnChange(); [Port.Screens]::Changed((Width), (Height)) }
function Bars { @(Shell-Windows | Where-Object { $_.Topmost -and $_.H -eq 26 -and $_.Y -lt 200 }) }
function Docks { @(Shell-Windows | Where-Object { $_.Y -gt (Height) / 2 -and $_.H -gt 60 -and $_.H -lt 400 }) }
function Say($List) { ($List | Sort-Object X | ForEach-Object { "$($_.W)x$($_.H) at $($_.X),$($_.Y)" }) -join ', ' }
# One bar and one dock on each monitor, and no wide one left of a time with a single monitor.
function All-There([int]$Monitors) { $at = @(0, 640, 1280)[0..($Monitors - 1)] -join ' '; foreach ($l in @(Bars), @(Docks)) { if ((($l | Sort-Object X | ForEach-Object X) -join ' ') -ne $at -or @($l | Where-Object { ($_.W -lt 700) -ne ($Monitors -gt 1) }).Count) { return $false } }; $true }
Remove-Item C:\t\home\.local\state\omarchy\monitors\* -Force -ErrorAction SilentlyContinue # places another scenario left behind
Put-Screens $(Hypr-Exe), C:\t\qs\bin\quickshell.exe $three
# A window on each, open before the window manager looks: a later one would go where the focus is.
foreach ($x in 100, 740, 1380) { [Cover]::Show([Cover]::Make($true, $x, 300, 400, 300)) }
Start-Shell | Out-Null; $ms = Until 20 { All-There 3 }; $null = At-Rest { Say (Shell-Windows) } 1000; $count = @(Shell-Windows).Count; Shot 'three'; Check-Screens 3 'at the start'
Check 'each of three monitors has a bar and a dock' ($ms -ge 0) "after $ms ms, bars $(Say (Bars)), docks $(Say (Docks))"
# Windows tells every window without a parent of each change, and the main thread waits a turn for each: 3.0 s for 39 on a desk whose three monitors came back. So nothing has one there that needs no telling.
$told = @([Cover]::Told($shell.Id)); $idle = @($told | Where-Object { $_ -notmatch '^(Qt\d+QWindow|Qt\d+(Theme|Screen)ChangeObserverWindow$|IME$|MSCTFIME UI$)' })
Check 'Windows tells no window of the shell of its changes that has no use for them' ($told.Count -ge $count -and $idle.Count -eq 0) "$($idle.Count) of $($told.Count): $(($idle | Group-Object | ForEach-Object { "$($_.Count) $($_.Name)" }) -join ', ')"

# Where a card shows on each: below the bar, at the right.
$names = @(Hyprctl monitors | ForEach-Object { $_ } | Sort-Object x | ForEach-Object name); function Corner([int]$I) { Look (640 * $I + 420) 82 200 40 }
foreach ($i in 2, 0) {
  Click (640 * $i + 320) 500; $ms = Until 5 { (Hyprctl monitors | ForEach-Object { $_ } | Where-Object focused).name -eq $names[$i] }; Must "set-up: a click on its window gives monitor $($i + 1) the focus" ($ms -ge 0) "after $ms ms"
  $null = At-Rest { 0..2 | ForEach-Object { Corner $_ } } 700; $was = 0..2 | ForEach-Object { Corner $_ }
  Ipc notifications notify "Card$i" Body critical | Out-Null; $ms = Until 5 { (Corner $i) -ne $was[$i] }; $null = At-Rest { Corner $i } 700; $also = @(0..2 | Where-Object { $_ -ne $i -and (Corner $_) -ne $was[$_] }).Count; Shot "card-$($i + 1)"
  Check "a card comes up on monitor $($i + 1), which has the focus, and on no other" ($ms -ge 0 -and $also -eq 0) "after $ms ms, on $also others"
  Ipc notifications dismissAll | Out-Null; $null = Until 5 { (Corner $i) -eq $was[$i] }
}

# A button of the bar on a monitor that doesn't have the focus. On Hyprland the mouse gives it to the monitor that it goes to, also over a bar (misc:mouse_move_focuses_monitor), so what the button opens comes up there. On lane3
# the launcher came up on the monitor of the window in front (26 December, 05:36).
$stood = @(Shell-Windows | ForEach-Object { "$($_.Handle)" }); function Opened { @(Shell-Windows | Where-Object { "$($_.Handle)" -notin $stood -and $_.H -gt (Height) - 100 }) }
$b = @(Bars | Where-Object X -eq 1280)[0]; [Desk]::SetCursorPos($b.X + 30, $b.Y + 13) | Out-Null; [Desk]::mouse_event(1, 1, 0, 0, [UIntPtr]::Zero); Pause 300 'a hand is there before it clicks'; Click ($b.X + 22) ($b.Y + 13)
$ms = Until 5 { @(Opened).Count }; $menu = @(Opened)[0]; Shot 'button'; Must 'set-up: a click on the first button of a bar opens the menu' ($ms -ge 0) "after $ms ms, clicked at $($b.X + 22),$($b.Y + 13)"
Check 'a button of a bar opens the menu on the monitor of that bar, with the focus on another' ($menu.X -eq 1280) "it came up at $($menu.X),$($menu.Y), after $ms ms, on the bar at $($b.X)"
# The menu can be visible before Windows gives it the keyboard. An earlier Escape
# goes to the window underneath and the next shortcut closes the previous menu.
function Close-Menu {
  $ready = Until 5 { @(Opened | Where-Object { $_.Handle -eq (Front).Handle }).Count }
  Must 'the open menu has the keyboard before Escape' ($ready -ge 0) "after $ready ms"
  Keys '{ESC}'
  $closed = Until 5 { -not @(Opened).Count }
  Must 'Escape closed the menu before the next shortcut' ($closed -ge 0) "after $closed ms"
}
Close-Menu
# The same window, asked for by a key while the first monitor has the focus.
[Desk]::SetCursorPos(300, 480) | Out-Null; foreach ($i in 1..8) { [Desk]::mouse_event(1, 3, 3, 0, [UIntPtr]::Zero); Pause 30 'a hand moves the mouse there, and Windows tells nobody of a pointer that is only put somewhere' }; Click 320 500; $f = Until 5 { (Hyprctl monitors | ForEach-Object { $_ } | Where-Object focused).name -eq $names[0] }; Shortcut 'omarchy:menu.root'; $ms = Until 5 { @(Opened).Count }; $again = @(Opened)[0]
Check 'and a key opens it on the monitor that has the focus, also when it was on another before' ($f -ge 0 -and $ms -ge 0 -and $again.X -eq 0) "at $($again.X),$($again.Y) after $ms ms, the same window: $($again.Handle -eq $menu.Handle); the first monitor had the focus after $f ms"
Close-Menu

# Move from monitor one to three without clicking. The keyboard stays behind but the launcher follows.
$beforeMove = [Desk]::At(320, 500).Handle
$back = Until 5 { $beforeMove -and (Front).Handle -eq $beforeMove }
Must 'set-up: the first monitor has the keyboard before moving to the third' ($back -ge 0) "after $back ms"
[Desk]::SetCursorPos(1550, 500) | Out-Null
[Desk]::mouse_event(1, 3, 3, 0, [UIntPtr]::Zero)
$moved = Until 5 { (Hyprctl monitors | ForEach-Object { $_ } | Where-Object focused).name -eq $names[2] }
$stayed = (Front).Handle -eq $beforeMove
Chord 0x5B, 0x20
$ms = Until 5 { @(Opened | Where-Object { $_.X -eq 1280 -and $_.Handle -eq (Front).Handle }).Count }
Check "Super+Space opens on the pointer's monitor without a click and the window kept the keyboard until then" ($moved -ge 0 -and $stayed -and $ms -ge 0) "monitor after $moved ms, kept keyboard $stayed, launcher after $ms ms, $(Say (Opened))"
Close-Menu

# One that the config switches off, as a line in monitors.lua does, has none until it is on again. Windows still has it.
$about = (Hyprctl monitors | ForEach-Object { $_ } | Where-Object name -eq $names[2]).description; $switch = { param($Off) [Desk]::Request($hyprPipe, "eval hl.monitor({ output = `"desc:$about`", disabled = $Off })") | Out-Null }
& $switch 'true'; $ms = Until 10 { All-There 2 }; Shot 'off'; Check 'a monitor that is switched off has neither bar nor dock' ($ms -ge 0) "after $ms ms, bars $(Say (Bars)), docks $(Say (Docks))"
& $switch 'false'; $ms = Until 10 { All-There 3 }; Check 'and has both when it is on again' ($ms -ge 0) "after $ms ms, bars $(Say (Bars)), docks $(Say (Docks))"

Set-Screens $one; $ms = Until 15 { All-There 1 }; Shot 'one'; Check 'with one monitor left there is one bar and one dock' ($ms -ge 0) "after $ms ms, bars $(Say (Bars)), docks $(Say (Docks))"
Set-Screens $three; $ms = Until 15 { All-There 3 }; Shot 'back'; Check 'and three of each when they are back' ($ms -ge 0) "after $ms ms, bars $(Say (Bars)), docks $(Say (Docks))"
# At a KVM switch all of them go, and on lane3 a shell that made its windows anew took 6 s more to have them back. They come one after another, or at other ports; all at once is port-kvm's.
$none = , '9 WinDisc none 0 0 1918 1066'; $ports = '5 DEL40A3 Panel_0001 0 0 640 1066', '4 GSM7714 Panel_00002+ 640 0 640 1066', '6 GSM5B09 Panel_03 1280 0 638 1066'
# By the shell's log, which has a line for each that is made. By its handle one is new to Windows too when Qt gives it another, as it does for a monitor that it lost: that costs no time (port-screens-1226-061200).
function Made { @(Get-ChildItem C:\t\home\.local\state\winmakase\logs\shell-*.log | Get-Content | Where-Object { $_ -match ' first-frame ' }).Count }
$null = At-Rest { Say (Shell-Windows) } 1000; $had = @(Shell-Windows).Count; $made = Made; Must 'set-up: the log tells of the windows that were made' ($made -ge $had) "$made made, $had there"
# At a real switch they also go one after another. A try of kit twelve then put new backdrops up for monitors that had theirs, in the middle of it, and on lane1 it stood 0.5 s in that until Windows was through with its screens. So its word that there is no
# monitor left came late, and the shell took down ten of its fifteen windows for two that it thought gone for good (monitors/1226-0849). Here the screens are pretended and nothing is slow, so what is asked is whether Noren does it and not how long it takes.
# The room of a bar by the shell's own line on each monitor: these ones are pretended, so Windows has no other room to show.
function Rooms { $l = @{}; Get-ChildItem C:\t\home\.local\state\winmakase\logs\shell-*.log | Sort-Object CreationTime | Get-Content | ForEach-Object { if ($_ -match ' appbar space=(\S+) monitor=(\S+)') { $l[$Matches[2]] = $Matches[1] } }; @('0,0', '640,0', '1280,0' | ForEach-Object { "$_ $($l[$_])" }) }
# One line for each time that the monitors have come to rest: how many there are then, in how many steps they changed, and how long it put backdrops up meanwhile.
function Rested { @(Get-ChildItem C:\t\home\.local\state\winmakase\logs\hypr-*.log | Sort-Object CreationTime | Get-Content | Where-Object { $_ -match ' noren-monitors us=\d+ count=(\d+) .*\bsets=(\d+) .*\bcover_us=(\d+)' } | ForEach-Object { [pscustomobject]@{ Count = [int]$Matches[1]; Sets = [int]$Matches[2]; Cover = [int]$Matches[3] } }) }
# No program can unplug the last one on lane1 either, so there a rule switches it off, and all of them with it. Without a rule Noren waits 2 s before it says that none is left, and then kit eleven makes ten windows anew here as well (port-screens-1226-135804).
# How many monitors the shell went by, since they were last all there and none was away.
function Counts { $l = @(); Get-ChildItem C:\t\home\.local\state\winmakase\logs\shell-*.log | Sort-Object CreationTime | Get-Content | ForEach-Object { if ($_ -match ' screens count=(\d+) away=(\d)(?: lost=(\d+))?') { if ($Matches[1] -eq 3 -and $Matches[2] -eq 0 -and [int]$Matches[3] -eq 0) { $l = @() } else { $l += [int]$Matches[1] } } }; $l }
$told2 = @(Hyprctl monitors | ForEach-Object { $_ } | ForEach-Object description); $all = { param($Off) $rules = @($told2 | ForEach-Object { 'hl.monitor({ output = "desc:' + $_ + '", disabled = ' + $Off + ' })' }) -join '; '; [Desk]::Request($hyprPipe, "eval $rules") | Out-Null }
# With all of them unplugged Noren waits 2 s before it says that none is left, as at each switch of lane3's KVM (12 of 12), and Qt has lost them long before. Until kit twelve the shell took down two monitors' windows on that alone and made ten of fifteen anew.
foreach ($way in 'one by one', 'at other ports', 'after they went one after another', 'before the window manager had said that they went') {
  $seen = @(Rested).Count; if ($way -match '^after|^before') { foreach ($left in 1, 0) { Set-Screens $ports[0..$left]; Pause 200 'the next one goes, as on lane1' } }; if ($way -like 'after*') { & $all 'true' } else { Set-Screens $none }
  $a = Until 15 { @(Hyprctl monitors | ForEach-Object { $_ }).Count -eq 0 }; $b = Until 15 { @(Shell-Windows).Count -eq 0 }; Must "set-up: all are gone, before they come back $way" ($a -ge 0 -and $b -ge 0) "none listed after $a ms, no window $b ms later"
  if ($way -like 'after*') {
    $null = Until 10 { @(Rested | Select-Object -Skip $seen | Where-Object Count -eq 0).Count }; $l = @(Rested | Select-Object -Skip $seen); $told = ($l | ForEach-Object { "$($_.Count) left after $($_.Sets) steps, $($_.Cover) us at backdrops" }) -join ', '
    Must 'set-up: the window manager saw them go in more than one step' (@($l | Where-Object { $_.Count -eq 0 -and $_.Sets -gt 1 }).Count -or $l.Count -gt 1) $told
    Check 'and it puts no new backdrop up for a monitor that has one' (-not @($l | Where-Object Cover).Count) $told
  }
  if ($way -like 'before*') { $s = @(Counts); Check 'and it had all three until the window manager had spoken' ($s -and -not @($s | Where-Object { $_ -ne 3 }).Count) "listed $($s -join ', ')" }
  if ($way -eq 'one by one') { foreach ($i in 0..2) { Set-Screens $three[0..$i]; Pause 300 'one more wakes up' } } else { Set-Screens $ports; if ($way -like 'after*') { & $all 'false' } }
  $ms = Until 20 { All-There 3 }; $null = At-Rest { "$(Say (Shell-Windows)) $(Made)" } 2500 20; $has = @(Shell-Windows).Count; $now = Made
  $null = Until 10 { -not @(Rooms | Where-Object { $_ -notmatch 'there$' }).Count }
  Check "each has the windows it had when they come back $way" ($ms -ge 0 -and $now -eq $made -and $has -eq $had) "after $ms ms, $($now - $made) made anew, $has there, $had before, bars $(Say (Bars)), docks $(Say (Docks))"; $made = $now
  $r = @(Rooms); Check "and each bar has its room $way" (-not @($r | Where-Object { $_ -notmatch 'there$' }).Count) ($r -join ', ')
}
$random = New-Object Random 7; $steps = $one, $three, $two, $three; $w = [Diagnostics.Stopwatch]::StartNew(); $n = 0
while ((Shell-Alive) -and $w.Elapsed.TotalSeconds -lt 10) { Set-Screens $steps[$n % 4]; $n++; Pause $random.Next(20, 700) 'a KVM brings them at any pace' }
Set-Screens $three; $ms = Until 20 { All-There 3 }; $null = At-Rest { Say (Shell-Windows) } 1000
Check 'the shell outlives monitors that come and go' (Shell-Alive) "$n changes in 10 s"
# A busy PC holds the shell up, and what came meanwhile is over. Then it has to go to how things are now, and not through each change that was.
$count = @(Shell-Windows).Count; [Cover]::CountShown($shell.Id); $held = [Port.Hold]::NtSuspendProcess($shell.Handle); $heard = @()
try { foreach ($i in 1..5) { foreach ($to in $one, $three) { Set-Screens $to; $heard += Until 10 { @(Hyprctl monitors | ForEach-Object { $_ }).Count -eq $to.Count } } } } finally { $went = [Port.Hold]::NtResumeProcess($shell.Handle) }
Must 'set-up: the shell stood still while the window manager heard of each change' ($held -eq 0 -and $went -eq 0 -and $heard -notcontains -1) "held $held, let go $went, heard after $($heard -join ', ') ms"
$ms = Until 40 { (Ipc shell ping) -match 'ok|pong' }; $null = At-Rest { "$(Say (Shell-Windows)) $([Cover]::Shown)" } 1500; $shown = [Cover]::Shown; Shot 'end'
Check 'and after ten changes that it stood still in it has every window once, and opened none twice' ($ms -ge 0 -and (All-There 3) -and @(Shell-Windows).Count -eq $count -and $shown -le $count) "it opened $shown on the way; $(@(Shell-Windows).Count) windows, $count at the start, bars $(Say (Bars)), docks $(Say (Docks))"

# A shell that comes while the window manager stands still can't know which monitors are ours: one may be a game's, which goes small under a bar.
End-Shell; $hypr = [Desk]::Keep((Get-Process winmakase-hypr)); $held = [Port.Hold]::NtSuspendProcess($hypr.Handle)
try {
  $script:shell = Start-Process C:\t\qs\bin\quickshell.exe -ArgumentList '--no-color -n -p /t/omarchy/shell' -PassThru -NoNewWindow -RedirectStandardOutput "$Out\untold.txt" -RedirectStandardError "$Out\untold.err.txt"; $null = [Desk]::Keep($script:shell)
  $ms = Until 40 { (Ipc shell ping) -match 'ok|pong' }; $null = At-Rest { Say (Shell-Windows) } 1000; $there = Say (Shell-Windows); Shot 'untold'
} finally { $went = [Port.Hold]::NtResumeProcess($hypr.Handle) }
Must 'set-up: the window manager stood still meanwhile' ($held -eq 0 -and $went -eq 0) "held $held, let go $went"; Must 'the shell answers without it' ($ms -ge 0) "after $ms ms"
Check 'and is on no monitor before it was told which are ours' (-not $there) $there
$ms = Until 20 { All-There 3 }; Shot 'told'; Check 'each has its bar and its dock once it was told' ($ms -ge 0) "after $ms ms, bars $(Say (Bars)), docks $(Say (Docks))"
Remove-Item C:\screens\screens.txt # without it the library does nothing, for whoever is next here
