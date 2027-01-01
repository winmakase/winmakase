# Omarchy's own config, keys and shell with Noren behind them.
# And no key that we press ourselves stays down for Windows. Two did in every kit from 22 December 2026 on, on real desks: 0x97 from the first chord on, and 0x98 from the
# first focus that Windows refused. Both are the stand-in's and Noren's own, for keys no keyboard has. Our hook kept their release to itself, and Windows has a key as down
# until its release has got past every hook.
. C:\t\tiler\behind.ps1
. C:\t\tiler\read-copy.ps1
. C:\t\hypr-tools\trial.ps1
. C:\t\hypr\tools.ps1; . $asNoren
$log = 'C:\t\run\hypr\rig\hyprland.log'
$env:WINMAKASE_HYPR_TRACE = '1'; $env:WINMAKASE_PROFILE = '1'; "stand-in started at $((Get-Date).ToString('HH:mm:ss.fff'))"
function Down { @([Desk]::Held() | ForEach-Object { '0x{0:x2}' -f $_ }) }
function None-Down([string]$When) { $ms = Until 2 { @(Down).Count -eq 0 }; $down = @(Down); Check "$When no key is down" ($down.Count -eq 0) $(if ($down.Count) { "down: $down" } else { "after $ms ms" }) }
if (@(Down).Count) { throw "NOT A RESULT: $(Down) is down before any of ours is there" }
# As such a kit left it, on a PC that has not restarted since: the next one of us lets go of it.
[Hyp]::Key(0x98, $true); Check 'set-up: a key is down that one before us left' (@(Down) -contains '0x98') "down: $(Down)"
Start-Hypr; None-Down 'after our start'
Check 'the real stand-in is running' ([bool](Get-Process winmakase-hypr -ErrorAction SilentlyContinue))
Check 'Noren is behind it, and no GlazeWM' ([bool]([Desk]::Visible() | Where-Object { $_.Class -eq 'noren-backdrop' }) -and -not (Get-Process glazewm -ErrorAction SilentlyContinue))
$configLine = (Select-String -Path $log -Pattern 'config loaded in').Line
Check "Omarchy's config loads with no errors" ($configLine -match ' 0 errors' -and $configLine -match '\b2\d\d binds') $configLine
Check 'listening on the event socket' ([Hyp]::Listen('/t/run/hypr/rig/.socket2.sock'))
# Omarchy has a widget for the active window and leaves it out of the bar. A user adds it here.
$bar = [IO.File]::ReadAllText('C:\t\omarchy\config\omarchy\shell.json').Replace('"id": "omarchy.workspaces"', '"id": "omarchy.workspaces" }, { "id": "omarchy.active-window"')
[IO.File]::WriteAllText('C:\t\home\.config\omarchy\shell.json', $bar)
Limit 'shell answers' (Start-Shell) 30000


foreach ($w in @('one', 'SteelBlue'), @('two', 'DarkOrange'), @('three', 'SeaGreen')) { Open-Demo $w[0] $w[1] }
Start-Sleep -Milliseconds 500; Shot 'three-windows'
$names = @(Hyprctl clients | ForEach-Object { $_ } | ForEach-Object { $_.title }) -join ' '
Check 'hyprctl lists the windows' ($names -match 'one' -and $names -match 'two' -and $names -match 'three') $names
foreach ($q in 'clients', 'workspaces', 'monitors', 'activewindow', 'activeworkspace') { & hyprctl.exe -j $q | Set-Content "$Out\$q.json" }
$m = @(Hyprctl monitors)[0]; $scr = [Desk]::Screen()
# Windows has one name for a monitor in the Sandbox and two where the monitor says its own, as in a Hyper-V machine and on every PC. The shell goes by its own if it has one.
$device = [Windows.Forms.Screen]::PrimaryScreen.DeviceName; $own = @(Get-CimInstance -Namespace root/wmi WmiMonitorID -ErrorAction SilentlyContinue | ForEach-Object { -join [char[]]@($_.UserFriendlyName | Where-Object { $_ }) } | Where-Object { $_ })
Check 'monitors are real' ($m.width -eq (Width) -and $m.height -eq (Height) -and $m.reserved[1] -eq (Strip) -and $m.name -eq $(if ($own) { $own[0] } else { $device })) "$($m.name) (for Windows $device$(if ($own) { ", $own" })) $($m.width)x$($m.height), reserved $($m.reserved -join ' ')"
$c = Client 'three'; $p = Place 'three'
Check 'a client is where Windows has it' ([math]::Abs($c.at[0] - $p.X) -le 12 -and [math]::Abs($c.at[1] - $p.Y) -le 12 -and $c.address -eq ('0x{0:x}' -f $p.Handle) -and $c.pid -eq $p.Process) "$($c.address) at $($c.at -join ',') size $($c.size -join 'x'), Windows says $($p.X),$($p.Y) $($p.W)x$($p.H)"

# Contract C3: the shell names the screens.
$told = Until 5 { Select-String -Path $log -SimpleMatch "the shell's names for its screens" -Quiet }; Check 'the shell sent its list of screens' ($told -ge 0) "$((Select-String -Path $log -SimpleMatch "the shell's names for its screens" | Select-Object -First 1).Line)"

$from = Active; Press 'Super+Left'; $ms = Until 3 { (Active) -ne $from }
Check 'Super+Left moves focus' ($ms -ge 0 -and (Foreground) -eq (Active)) "$from to $(Active) in $ms ms; Windows says $(Foreground)"
Press 'Super+Right'; $ms = Until 3 { (Active) -eq $from }
Check 'Super+Right moves it back' ($ms -ge 0 -and (Foreground) -eq $from) "$(Active); Windows says $(Foreground)"
None-Down 'after two chords'
# No hand types a letter in the same moment as the chord. Noren keeps no letter back, so that one goes to whoever is in front right then.
$r = Typing 'direction' 'Super+Left', 'Super+Right' 20; $later = @($r.By.Keys | Where-Object { $_ -ne '0' }); $lost = @($later | Where-Object { $r.By[$_][0] -ne $r.By[$_][1] })
Check 'a letter 5 to 20 ms behind Super+Left or Right is in the window that the chord goes to, every one' ($later.Count -eq 4 -and -not $lost) $r.Said
Check 'and one in the same moment is in that one or in the one before it' ($r.Count.new + $r.Count.old -eq $r.Tries) $r.Said

# A program asks for the focus while another has the keyboard. Windows refuses, and Noren presses its own key, as often as its log says. The click before it makes the other
# one the last that heard the user, or Windows would let us: a chord just before counts as ours.
function Refused { $n = 0; foreach ($f in Get-ChildItem C:\t\home\.local\state\winmakase\logs\hypr-*.log -ErrorAction SilentlyContinue) { $s = [IO.File]::Open($f.FullName, 'Open', 'Read', 'ReadWrite'); $r = New-Object IO.StreamReader $s; $n += [regex]::Matches($r.ReadToEnd(), 'noren-focus .* keys=[1-9]').Count; $r.Dispose() }; $n }
function Click-On([string]$Title) { $p = Place $Title; [Desk]::SetCursorPos($p.X + 200, $p.Y + 12) | Out-Null; [Desk]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [Desk]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Until 3 { (Foreground) -eq $Title } | Out-Null; Start-Sleep -Milliseconds 300 }
$had = Refused; $right = 0; foreach ($i in 1..4) { $t = ('one', 'two')[$i % 2]; Click-On ('two', 'one')[$i % 2]; Hypr-Do "hl.dsp.focus({ window = 'address:0x$('{0:x}' -f (Place $t).Handle)' })"; if ((Until 3 { (Foreground) -eq $t }) -ge 0) { $right++ } }
$needed = (Refused) - $had; Check 'set-up: four times a program asked, and Noren needed its own key' ($right -eq 4 -and $needed -gt 0) "$right of 4 came to the front, $needed of the requests needed a key"
None-Down 'after a focus that Windows refused'

# The pointer has already reached the paste target when the user presses Ctrl+C.
$source = Place 'one'; $target = Place 'two'
Click-On 'one'; Press 'Ctrl+A'; Keys 'qwx'; Press 'Ctrl+A'
Must 'set-up: the source has the text to copy' ([Hyp]::Text($source.Handle) -ceq 'qwx') (Foreground)
Set-Clipboard -Value 'old'
$x = $target.X + 120; $y = $target.Y + 100
[Desk]::SetCursorPos($x, $y) | Out-Null
[Desk]::mouse_event(1, 3, 3, 0, [UIntPtr]::Zero)
$over = Until 3 { $at = [Windows.Forms.Cursor]::Position; [Desk]::At($at.X, $at.Y).Handle -eq $target.Handle }
$from = Foreground; $copy = Read-AfterCopy 3
Check 'by default Ctrl+C copies the selection while the pointer is over the other window' ($over -ge 0 -and $from -eq 'one' -and $copy.ms -ge 0 -and $copy.text -ceq 'qwx' -and (Active) -eq 'one') "front $from, over after $over ms, copied after $($copy.ms) ms"
Click-On 'two'; Press 'Ctrl+A'; Press 'Ctrl+V'
$pasted = Until 3 { [Hyp]::Text($target.Handle) -ceq 'qwx' }
Check 'clicking the other window gives it the keyboard and Ctrl+V pastes there' ((Foreground) -eq 'two' -and (Active) -eq 'two' -and $pasted -ge 0) "front $(Foreground), pasted after $pasted ms"

# The user's file takes precedence on save. A program can move the pointer without any raw mouse input.
$userInput = 'C:\t\home\.config\hypr\input.lua'
$original = [IO.File]::ReadAllBytes($userInput)
[IO.File]::AppendAllText($userInput, "`nhl.config({ input = { follow_mouse = 1 } })`n")
$ms = Until 8 { (Hyprctl 'getoption input:follow_mouse').int -eq 1 }
Check 'saving input.lua enables hover focus without restarting' ($ms -ge 0) "after $ms ms"
$p = Place 'three'
[Desk]::SetCursorPos($p.X + 80, $p.Y + 80) | Out-Null
$ms = Until 3 { (Foreground) -eq 'three' -and (Active) -eq 'three' }
Check 'a single programmatic pointer move brings focus along' ($ms -ge 0) "in $ms ms"
function Hover([int]$X, [int]$Y) { [Desk]::SetCursorPos($X, $Y) | Out-Null; foreach ($i in 1..6) { [Desk]::mouse_event(1, 3, 3, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 40 } }
$p = Place 'one'; Hover ($p.X + $p.W / 2) ($p.Y + $p.H / 2); $ms = Until 3 { (Active) -eq 'one' }; Check 'the mouse brings focus along' ($ms -ge 0 -and (Foreground) -eq 'one') "$(Active) in $ms ms; Windows says $(Foreground)"
$p = Place 'three'; Hover ($p.X + $p.W / 2) ($p.Y + $p.H / 2); Until 3 { (Active) -eq 'three' } | Out-Null
[IO.File]::WriteAllBytes($userInput, $original)
$ms = Until 8 { (Hyprctl 'getoption input:follow_mouse').int -eq 0 }
Check 'removing the override restores click focus without restarting' ($ms -ge 0) "after $ms ms"

$t = Active; $before = Place $t; Press 'Super+Shift+Left'; $ms = Until 3 { (Place $t).X -ne $before.X -or (Place $t).Y -ne $before.Y }; Start-Sleep -Milliseconds 300; $after = Place $t
Check 'Super+Shift+Left moves the window' ($ms -ge 0 -and (Active) -eq $t) "$t from $($before.X),$($before.Y) to $($after.X),$($after.Y) in $ms ms"

# The screen is a stack. Which windows lie over its top edge, and in what order, over the first second.
function Stack { @([Desk]::Visible() | Where-Object { $_.Y -le 13 -and $_.Y + $_.H -gt 13 -and $_.W -gt 200 -and -not (Covered $_.Handle) } | ForEach-Object { "$(if ($_.Title) { $_.Title } else { $_.Class })$(if ($_.Topmost) { '*' }) $($_.W)x$($_.H)" }) }
Press 'Super+F'; $w = [Diagnostics.Stopwatch]::StartNew(); $ms = Until 3 { $p = Place $t; $p.W -ge (Width) -and $p.H -ge (Height) }
$last = ''; $history = @(while ($w.ElapsedMilliseconds -lt 1000) { $now = (Stack) -join ', '; if ($now -ne $last) { "$($w.ElapsedMilliseconds) ms: $now"; $last = $now }; Start-Sleep -Milliseconds 15 }); $history | Set-Content "$Out\fullscreen-stack.txt"
Check 'Super+F goes fullscreen' ($ms -ge 0 -and (Client $t).fullscreen -eq 2) "$((Place $t).W)x$((Place $t).H) in $ms ms"
Shot 'fullscreen'
$stack = @(Stack); Check 'and covers the bar' ($stack[0] -like "$t*") "top first, * is always-on-top: $($stack -join ', ')"
Press 'Super+F'; $ms = Until 3 { (Place $t).W -lt (Width) }
Check 'and back' ($ms -ge 0 -and (Client $t).fullscreen -eq 0) "$((Place $t).W)x$((Place $t).H)"

$n = [Hyp]::Count(); Press 'Super+2'; $ms = Until 3 { (Workspace) -eq 2 }; Start-Sleep -Milliseconds 500
Check 'Super+2 switches workspace' ($ms -ge 0 -and (Covered (Place 'one').Handle)) "in $ms ms, windows of 1 hidden"
Check 'the shell was told' ([bool]([Hyp]::Since($n) -match 'workspacev2>>2,2')) ([Hyp]::Since($n) -join ' | ')
$bar = Until 5 { (Pill) -eq 2 }; Check 'and the bar shows it' ($bar -ge 0) "bar marks $(Pill), after $bar ms more, at $((Get-Date).ToString('HH:mm:ss.fff'))"
Note 'in front with an empty workspace' (Foreground)
Shot 'workspace-2'
# No program's window is in front here, maybe one of the window manager's own. The keys have to come to us all the same.
$lost = @(foreach ($i in 1..10) { $to = 3 + $i % 2; Press "Super+$to"; if ((Until 3 { (Workspace) -eq $to }) -lt 0) { "number $i, Super+$to" } })
Check 'ten chords in a row, from one empty workspace to another, all arrive' ($lost.Count -eq 0 -and [bool](Get-Process winmakase-hypr -ErrorAction SilentlyContinue)) "lost: $(if ($lost) { $lost -join ', ' } else { 'none' }); in front: $(Foreground)"
# A theme switch has the config loaded again. A chord that is pressed meanwhile is handled after it, by what the config says then. It counts only when the
# load was not over at the key: the log's lines are counted right before and after it.
function Loads { $f = [IO.File]::Open($log, 'Open', 'Read', 'ReadWrite'); try { [regex]::Matches((New-Object IO.StreamReader($f)).ReadToEnd(), 'config loaded in').Count } finally { $f.Dispose() } }
$lost = @(); $during = 0; $super = Code 'Super'; $times = 8; foreach ($i in 1..$times) {
  $to = 3 + $i % 2; Pressed "Super+$to"; $key = Code "$to"; $had = Loads; [Hyp]::Key($super, $true); Start-Sleep -Milliseconds 30; [Desk]::Request($hyprPipe, 'reload') | Out-Null; [Hyp]::Key($key, $true); $now = Loads; [Hyp]::Key($key, $false); [Hyp]::Key($super, $false)
  $came = (Until 3 { (Workspace) -eq $to }) -ge 0; if ((Until 10 { (Loads) -gt $had }) -lt 0) { throw "NOT A RESULT: load $i never came" }; if ($now -eq $had) { $during++; if (-not $came) { $lost += "number $i, Super+$to" } }; Start-Sleep -Milliseconds 300; if (-not $came) { Press "Super+$to"; Start-Sleep -Milliseconds 300 }
}
Check 'a chord pressed while the config is loaded again, as after a theme switch, arrives' ($during -ge 5 -and $lost.Count -eq 0) "$during of $times were pressed during a load; lost: $(if ($lost) { $lost -join ', ' } else { 'none' })"
Press 'Super+2'; if ((Until 3 { (Workspace) -eq 2 }) -lt 0) { Check 'and back on 2' $false "on $(Workspace)" }
Press 'Super+1'; $ms = Until 3 { (Workspace) -eq 1 }; Start-Sleep -Milliseconds 300
Check 'Super+1 comes back' ($ms -ge 0 -and -not (Covered (Place 'one').Handle)) "in $ms ms"
$bar = Until 5 { (Pill) -eq 1 }; Check 'and the bar shows it too' ($bar -ge 0) "bar marks $(Pill), after $bar ms more, at $((Get-Date).ToString('HH:mm:ss.fff'))"

$t = Active; Press 'Super+Shift+2'; $ms = Until 3 { (Client $t).workspace.id -eq 2 }; Start-Sleep -Milliseconds 500
$others = @('one', 'two', 'three' | Where-Object { $_ -ne $t })
Check 'Super+Shift+2 sends the window there' ($ms -ge 0) "$t to workspace $((Client $t).workspace.id) in $ms ms, showing workspace $(Workspace)"
Check 'and goes along, as Omarchy does' ((Workspace) -eq 2 -and -not (Hidden $t) -and (Hidden $others[0]) -and (Hidden $others[1]) -and (Foreground) -eq $t) "in front: $(Foreground); hidden: $t $(Hidden $t), $($others[0]) $(Hidden $others[0]), $($others[1]) $(Hidden $others[1])"
$bar = Until 5 { (Pill) -eq 2 }; Check 'and the bar follows' ($bar -ge 0) "bar marks $(Pill), after $bar ms more, at $((Get-Date).ToString('HH:mm:ss.fff'))"
Shot 'sent-to-2'

# The wheel goes through the workspaces while Super is down, and is the window's own at any other time. 1 and 2 are all there are, so either way round leads to the other one.
# Like Hyprland we take one turn in 0.3 s for the key, and what comes sooner goes to the window under the mouse.
. C:\t\tiler\wheel.ps1
function Super-Is([bool]$Down) { [Hyp]::Key((Code 'Super'), $Down); Start-Sleep -Milliseconds 100 }
Start-Process C:\t\run\scrolls.exe; $ms = Until 10 { (Active) -eq 'scrolls' }; Start-Sleep -Milliseconds 300; $p = Place 'scrolls'; Hover ($p.X + $p.W / 2) ($p.Y + $p.H / 2)
Turn -120; Until 2 { (Heard) -eq '-120' } | Out-Null; Check 'set-up: the wheel without Super is the window''s' ($ms -ge 0 -and (Heard) -eq '-120' -and (Workspace) -eq 2) "it heard: $(Heard); on $(Workspace)"
$n = [Hyp]::Count(); Super-Is $true
$gone = foreach ($by in -120, 120, -120, 120) { $from = Workspace; Turn $by; $ms = Until 2 { (Workspace) -ne $from }; "$from to $(Workspace) in $ms ms"; Start-Sleep -Milliseconds 400 }
Check 'Super and the wheel go to the other workspace, each time and either way' (@($gone -match ' in \d').Count -eq 4 -and (Workspace) -eq 2) ($gone -join ', ')
Check 'and the window hears none of it' ((Heard) -eq '-120') "it heard: $(Heard)"
$n = [Hyp]::Count(); foreach ($i in 1..3) { Turn -120 }; Until 2 { (Workspace) -eq 1 } | Out-Null; Start-Sleep -Milliseconds 400; $steps = @([Hyp]::Since($n) -match ' workspace>>'); Check 'three notches at once are one step' ($steps.Count -eq 1 -and (Workspace) -eq 1) "$($steps -join ', '); on $(Workspace)"
Turn -120; Until 2 { (Workspace) -eq 2 } | Out-Null; $was = Heard; Super-Is $false; Start-Sleep -Milliseconds 400; Turn -120; Until 2 { (Heard) -ne $was } | Out-Null
Check 'with Super up again the wheel is the window''s at once' ((Heard) -eq "$was -120" -and (Workspace) -eq 2) "it heard: $was, and then $(Heard); on $(Workspace)"

# Super and the left button take the window along that lies there. Its program hears neither the press nor the release of it, and both of any other click.
function Button([bool]$Down) { [Desk]::mouse_event($(if ($Down) { 2 } else { 4 }), 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 150 }
function Clicks { $said = "$(Get-Content C:\t\run\button.txt -Raw -ErrorAction SilentlyContinue)".Trim(); if ($said) { $said } else { 'nothing' } }
# Where in it the mouse is, and how big it is.
function Held([string]$Title) { $at = [Windows.Forms.Cursor]::Position; $its = Place $Title; "$($at.X - $its.X),$($at.Y - $its.Y) of $($its.W)x$($its.H)" }
function Lies([string]$Title) { $c = Client $Title; "$Title at $($c.at -join ',') $($c.size -join 'x')$(if ($c.floating) { ' floating' })" }
$p = Place 'scrolls'; $q = Place $t; Hover ($p.X + $p.W / 2) ($p.Y + $p.H / 2); Button $true; Button $false; Until 2 { (Clicks) -eq 'down up' } | Out-Null
Check 'set-up: a click without Super is the window''s' ((Clicks) -eq 'down up') "it heard: $(Clicks)"
Hover ($p.X + $p.W / 4) ($p.Y + $p.H / 4); $was = "$(Lies 'scrolls'); $(Lies $t)"; $held = Held 'scrolls'; Super-Is $true; Button $true; $ms = Until 2 { (Client 'scrolls').floating -and (Place $t).W -gt $q.W }; $now = Held 'scrolls'
Check 'Super and the left button take a tile up' ($ms -ge 0) "$(Lies 'scrolls') after $ms ms; it was $was"
Check 'and it has not moved: the spot that was clicked is under the mouse' ($now -eq $held) "the mouse is on $now, and was on $held before"
Hover ($q.X + $q.W / 4) ($q.Y + $q.H / 2); $on = Until 2 { (Held 'scrolls') -eq $held }; $way = "$(Lies 'scrolls'), the mouse on $(Held 'scrolls')"; Button $false; Super-Is $false
$ms = Until 2 { -not (Client 'scrolls').floating -and (Client 'scrolls').at[0] -lt (Client $t).at[0] -eq ($p.X -gt $q.X) }
Check 'it goes where the mouse goes, and is a tile in that half of the other one' ($on -ge 0 -and $ms -ge 0 -and (Active) -eq 'scrolls') "on the way $way; then $(Lies 'scrolls'); $(Lies $t); $(Active) has the keyboard"
$p = Place 'scrolls'; Hover ($p.X + $p.W / 2) ($p.Y + $p.H / 2); Super-Is $true; Button $true; Until 2 { (Client 'scrolls').floating } | Out-Null; $up = Lies 'scrolls'; Super-Is $false; $ms = Until 2 { -not (Client 'scrolls').floating }; Button $false; Start-Sleep -Milliseconds 300
Check 'Super let go first ends it as well' ($up -match 'floating' -and $ms -ge 0) "$up; $(Lies 'scrolls') after $ms ms"
Check 'and its program has heard none of it' ((Clicks) -eq 'down up') "it heard: $(Clicks)"
Button $true; Button $false; Until 2 { (Clicks) -eq 'down up down up' } | Out-Null; Check 'the next click is its own again' ((Clicks) -eq 'down up down up') "it heard: $(Clicks)"
# The bar's own click, with Super down: the place of the number 1 (Pill). Hover ends 18 px further down than it is told, and that is below the bar.
Hover 27 1; [Desk]::SetCursorPos(44, 13) | Out-Null; [Desk]::mouse_event(1, 1, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 100; $spot = [Windows.Forms.Cursor]::Position
# Since 80333b86 a bound button outside a game is consumed even where there is
# no window to move. Prove the binding ran and the same spot works without Super.
function Bar-Chords([int]$Code) {
  $count = 0
  foreach ($f in Get-ChildItem C:\t\home\.local\state\winmakase\logs\hypr-*.log) {
    $reader = New-Object IO.StreamReader ([IO.File]::Open($f.FullName, 'Open', 'Read', 'ReadWrite, Delete'))
    try { $count += [regex]::Matches($reader.ReadToEnd(), "chord name=SUPER\+mouse:$Code ").Count } finally { $reader.Dispose() }
  }
  $count
}
Must 'the bar can switch from 2 to 1' ((Workspace) -eq 2)
$tiles = "$(Lies 'scrolls'); $(Lies $t)"
foreach ($code in 272,273) {
  $beforeBar = Bar-Chords $code
  Super-Is $true
  if ($code -eq 272) { Button $true; Button $false }
  else { foreach ($eventFlag in 8,16) { [Desk]::mouse_event($eventFlag, 0, 0, 0, [UIntPtr]::Zero) } }
  Super-Is $false
  $heard = Until 3 { (Bar-Chords $code) -eq $beforeBar + 1 }
  $changed = Until 1 { (Workspace) -ne 2 }
  Check "Super plus button $code over the bar is consumed without moving a tile" ($heard -ge 0 -and $changed -lt 0 -and $tiles -eq "$(Lies 'scrolls'); $(Lies $t)") "workspace $(Workspace), chord after $heard ms, clicked at $($spot.X),$($spot.Y)"
}
Button $true; Button $false; $ms = Until 3 { (Workspace) -eq 1 }
Check 'a plain click at the same spot on the bar switches workspaces' ($ms -ge 0) "on $(Workspace) after $ms ms, clicked at $($spot.X),$($spot.Y)"
Press 'Super+2'; Until 3 { (Workspace) -eq 2 } | Out-Null; Hypr-Do "hl.dsp.focus({ window = 'title:^scrolls$' })"; Until 3 { (Active) -eq 'scrolls' } | Out-Null
Press 'Super+W'; Until 5 { -not (Client 'scrolls') } | Out-Null; $ms = Until 3 { (Active) -eq $t }; if ($ms -lt 0) { throw "NOT A RESULT: $(Active) is the active one after the wheel, not $t" }

Start-Process C:\t\demo.exe -ArgumentList 'victim', 'Crimson'; Until 10 { (Active) -eq 'victim' } | Out-Null; $id = (Client 'victim').pid
$wide = (Place 'three').W; $wideNew = (Place 'victim').W; Press 'Super+Minus'; $ms = Until 3 { (Place 'three').W -ne $wide -or (Place 'victim').W -ne $wideNew }
Check 'Super+minus resizes' ($ms -ge 0) "three $wide to $((Place 'three').W), victim $wideNew to $((Place 'victim').W) in $ms ms"
& hyprctl.exe dispatch focuswindow "address:$((Client 'victim').address)" | Out-Null; & hyprctl.exe dispatch togglefloating | Out-Null; $ms = Until 3 { (Client 'victim').floating }; Start-Sleep -Milliseconds 300
$h = (Place 'victim').H; $said = & hyprctl.exe dispatch 'hl.dsp.window.resize({ x = 0, y = -80, relative = true })'; $hit = Until 3 { [math]::Abs((Place 'victim').H - ($h - 80)) -le 2 }
Check 'a floating window shrinks in height' ($ms -ge 0 -and $hit -ge 0) "$h to $((Place 'victim').H), said $said"
Press 'Super+W'; $ms = Until 5 { -not (Get-Process -Id $id -ErrorAction SilentlyContinue) }
Check 'Super+W closes the window' ($ms -ge 0 -and -not (Client 'victim')) "in $ms ms"

# One program draws the frames of all Store apps, and their windows are its windows. Each goes by the app's own name, or no rule could tell them apart.
Start-Process 'ms-settings:'; $ms = Until 20 { Client 'Settings' }; $class = (Client 'Settings').class
Check 'Settings goes by its own name' ($class -eq 'windows.immersivecontrolpanel') "$class, after $ms ms"
if ((Until 5 { (Active) -eq 'Settings' }) -ge 0) { Press 'Super+W'; Until 10 { -not (Client 'Settings') } | Out-Null }; if (Client 'Settings') { throw "NOT A RESULT: Settings does not close, and $(Active) is the active one" }

# The menu: no program may start between the key and the pixels.
Press 'Super+1'; Until 3 { (Workspace) -eq 1 } | Out-Null
$x = (Width) / 2; $y = (Height) / 2
# Windows' own audit log has every start with its command line and parent.
auditpol /set /subcategory:'{0CCE922B-69AE-11D9-BED3-505054503030}' /success:enable | Out-Null
reg add HKLM\Software\Microsoft\Windows\CurrentVersion\Policies\System\Audit /v ProcessCreationIncludeCmdLine_Enabled /t REG_DWORD /d 1 /f | Out-Null
function Starts([datetime]$From) { @(Get-WinEvent -FilterHashtable @{ LogName = 'Security'; Id = 4688; StartTime = $From } -ErrorAction SilentlyContinue | Sort-Object TimeCreated | ForEach-Object { [pscustomobject]@{ at = $_.TimeCreated; name = [IO.Path]::GetFileName($_.Properties[5].Value); parent = [IO.Path]::GetFileName($_.Properties[13].Value); line = $_.Properties[8].Value } }) }
# The shell is still busy with its own start: wait until it has started nothing for four seconds.
$quiet = Until 90 { Start-Sleep 1; (Starts (Get-Date).AddSeconds(-4)).Count -eq 0 }; Note 'the shell went quiet' "after $quiet ms"
$n = [Hyp]::Count(); $at = Get-Date; $ms = Appears ($x - 143) $y 5 { Press 'Super+Space' }; $shown = Get-Date; Start-Sleep 1; Shot 'menu'
# One that is started for it has to be in there, or an empty log would do as well.
Start-Process cmd.exe -ArgumentList '/c rem marker' -WindowStyle Hidden -Wait; Must 'set-up: Windows writes down every start' ((Until 10 { @(Starts $at | Where-Object { $_.line -match 'rem marker' }).Count }) -ge 0)
$all = @(Starts $at | Where-Object { $_.line -notmatch 'rem marker' }); $all | ForEach-Object { "$($_.at.ToString('HH:mm:ss.fff')) $($_.parent) > $($_.line)" } | Set-Content "$Out\menu-starts.txt"
$started = @($all | Where-Object { $_.at -le $shown } | ForEach-Object { $_.name })
$sent = @([Hyp]::Since($n) -match 'globalshortcut')
Check 'Super+Space reaches the event socket' ([bool]($sent -match 'globalshortcut>>omarchy:menu.root,1') -and [bool]($sent -match 'omarchy:menu.root,0')) ($sent -join ' | ')
Check "Super+Space opens Omarchy's menu" ($ms -ge 0) "$ms ms from the key"
# The menu looks up icons and row conditions for itself each time it opens. What must not happen is a program between the key and the menu.
$ours = @($all | Where-Object { $_.parent -match 'winmakase|hyprctl|glazewm' -or $_.line -match 'hyprctl|omarchy-menu|omarchy-shell|qs\.exe' } | ForEach-Object { $_.line })
Check 'and the key starts no program' ($quiet -ge 0 -and $ours.Count -eq 0) ($ours -join ' | ')
Note "programs the shell's menu started for itself" "$($started.Count) before it showed ($($started -join ' ')), $($all.Count - $started.Count) after"
if ($ms -ge 0) { Keys '{DOWN}'; Start-Sleep -Milliseconds 500; Shot 'menu-down'; Hover 300 ((Height) - 200); Start-Sleep -Milliseconds 300; Check 'the mouse does not take the keyboard from the menu' ((Foreground) -notmatch '^(one|two)$') "in front: $(Foreground)"; Keys '{ESC}'; Start-Sleep 1; Check 'the menu had the keyboard' (-not (Dark ($x - 143) $y)) 'Escape closed it' }

# The older dispatchers the shell's own client sends.
$one = Client 'one'; Check 'focuswindow, as the dock sends it' ((& hyprctl.exe dispatch focuswindow "address:$($one.address)") -eq 'ok' -and (Until 3 { (Active) -eq 'one' }) -ge 0 -and (Foreground) -eq 'one') "$(Active); Windows says $(Foreground)"

# What Omarchy does with a special workspace.
Press 'Super+S'; $ms = Until 3 { @(Hyprctl monitors)[0].specialWorkspace.name -eq 'special:scratchpad' }; Start-Sleep -Milliseconds 300; Shot 'scratchpad'
Check 'Super+S shows the scratchpad over workspace 1' ($ms -ge 0 -and @(Hyprctl monitors)[0].activeWorkspace.id -eq 1) "in $ms ms"
Press 'Super+S'; Check 'and puts it away' ((Until 3 { -not @(Hyprctl monitors)[0].specialWorkspace.name }) -ge 0 -and (Workspace) -eq 1)

# In the Sandbox Qt has only the device name to send, so another name comes from us, over the same pipe. Late, because the
# shell looks its monitor up once for each of Qt's screens, and here Qt's stays as it was.
$n = [Hyp]::Count(); $said = [Desk]::Request($hyprPipe, ('winmakase/screens [{"name":"Panel 0001","device":"' + $device.Replace('\', '\\') + '","x":0,"y":0,"width":' + $m.width + ',"height":' + $m.height + ',"scale":1}]')); $ms = Until 3 { @(Hyprctl monitors)[0].name -eq 'Panel 0001' }; Start-Sleep -Milliseconds 300
Check "a monitor takes the shell's name for it" ($said -eq 'ok' -and $ms -ge 0 -and (Client 'three').monitor -eq 0 -and @(Hyprctl workspaces)[0].monitor -eq 'Panel 0001') ([Hyp]::Since($n) -join ' | ')
$file = 'C:\t\home\.local\state\omarchy\monitors\workspaces'; $ms = Until 3 { (Get-Content $file -Raw) -match 'Panel 0001' }; Check "and Omarchy's list of monitors follows" ($ms -ge 0) ((Get-Content $file) -join ' | ')
Check 'and no window moved to another workspace' ((Client 'one').workspace.id -eq 1 -and (Client 'two').workspace.id -eq 1 -and (Client 'three').workspace.id -eq 2)

# The way out.
Press 'Super+3'; $hidden = (Until 3 { Covered (Place 'one').Handle }) -ge 0
Press 'Ctrl+Space+Esc'; $ms = Until 5 { -not (Get-Process winmakase-hypr, glazewm -ErrorAction SilentlyContinue) }
$back = Until 5 { -not (Covered (Place 'one').Handle) }
Check 'the panic chord ends it and gives the windows back' ($hidden -and $ms -ge 0 -and $back -ge 0) "gone in $ms ms, windows back in $back ms"; None-Down 'after our end'
Start-Sleep 1; $left = @('one', 'two', 'three' | Where-Object { (Covered (Place $_).Handle) }); Check 'every window is back' ($left.Count -eq 0) "still hidden: $($left -join ' ')"
Shot 'after-panic'

# The profile log.
$logs = @(Get-ChildItem C:\t\home\.local\state\winmakase\logs\hypr-*.log -ErrorAction SilentlyContinue)
$logs | Copy-Item -Destination $Out; $said = & C:\t\noren\winmakase-hypr.exe --profile-summary $logs.FullName | Out-String; $said | Set-Content "$Out\profile-summary.txt"; $said
$missing = @($pressed.Keys | Where-Object { $n = [regex]::Match($said, '(?im)^' + [regex]::Escape($_) + '\s+(\d+)'); -not $n.Success -or [int]$n.Groups[1].Value -ne $pressed[$_] } | ForEach-Object { "$_ $($pressed[$_]) times" })
Check 'the summary has every chord pressed, as often as it was' ($missing.Count -eq 0 -and $pressed.Count -gt 8) "pressed $($pressed.Count) chords; wrong or missing: $($missing -join ', ')"
$text = $logs | Get-Content -Raw | Out-String; $told = @('SteelBlue', 'victim', 'address:', '--id', 'Omarchy menu', 'demo.exe victim' | Where-Object { $text.Contains($_) }); Check 'and the log no titles or arguments' ($told.Count -eq 0) ($told -join ' ')
$of = @('noren-ask', 'noren-place', 'noren-settled', 'noren-focus' | Where-Object { $text -notmatch "(?m)\bk\d+ .*\b$_\b|\b$_\b.*\bk\d+\b" }); Check "Noren's lines are in the log, under the chord they follow from" ($of.Count -eq 0) "without: $($of -join ' ')"

[Hyp]::Since(0) | Set-Content "$Out\events.txt"; Copy-Item $log $Out
Close-Demos; Check-Omarchy 'after'
