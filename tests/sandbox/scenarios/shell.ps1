# The bar, the menu, the launcher, an app started from it, a notification, a click on the bar, and how long they take.
# Limits are loose enough for a busy machine and tight enough to catch bash coming back onto a hot path.
# And whether the bar is ever deaf, by the shell's log. The one click below can't judge that: it was green beside a wait of 9.2 s (shell-1225-045146).
# At its end whether every QML file of the shell loads. When one doesn't, a file of Omarchy's shell names something that our build of Quickshell lacks, and that shows only when somebody opens that
# panel: nothing else in the gate opens them all.
# Must have run: quickshell, winmakase-hypr, winmakase-omarchy, qs
$x = (Width) / 2; $y = (Height) / 2
Check-Omarchy 'before'
Limit 'shell answers' (Start-Shell) 30000
$lost = Steady-Strip
Check 'the bar reserves its strip' ($lost -ge 0 -and (Strip) -ge 20 -and (Strip) -le 60) "$(Strip) px"
Note 'times the strip went away while the shell settled' $lost
Shot 'bar'

# A click before anything has been opened. The click scenario has the harder cases. The bar marks a workspace only when the window manager calls its monitor what Qt calls it, and on a PC
# whose monitor has a name of its own Windows has two for it: the machine's is "HyperVMonitor" and \\.\DISPLAY1.
function Marks-Three { @(@(83, 9), @(91, 17) | Where-Object { $p = [Desk]::Pixel($_[0], $_[1]); [math]::Abs($p[0] - 169) -le 12 -and [math]::Abs($p[1] - 177) -le 12 -and $p[2] -ge 180 }).Count -eq 2 }
$before = (Hyprctl activeworkspace).id; $marked = Marks-Three
Click 86 13
$ms = Until 60 { (Hyprctl activeworkspace).id -eq 3 }
Check 'a click on workspace 3 reaches Hyprland' ($before -ne 3 -and $ms -ge 0) "workspace $before to $((Hyprctl activeworkspace).id) in $ms ms"
Limit 'and does so while the user still looks at it' $ms 5000
$ms = Until 20 { Marks-Three }; Check 'and then the bar marks it' (-not $marked -and $ms -ge 0) "$ms ms; before the click: $marked; the monitor is $((Hyprctl monitors)[0].name)"

# Up and away again, each by the shell's own word. Has-Keys: its window has the keyboard, so that what is typed next goes there.
function Has-Keys { (Until 5 { $f = Front; $f -and $f.Process -eq $shell.Id }) -ge 0 }
function Put-Away([int]$X, [int]$Y) { $ms = Once { Keys '{ESC}' } 'shell memory why=hidden'; if ($ms -lt 0 -or (Until 5 { -not (Dark $X $Y) }) -lt 0) { Must 'Escape puts it away' $false "$ms ms, in front $(Say-Front (Front))" } }
$menu = @(); $launcher = @()
foreach ($i in 1..5) {
  $up = Once { $script:menu += Appears ($x - 143) $y 15 { Start-Process C:\t\qs\bin\qs.exe -ArgumentList '-p /t/omarchy/shell ipc call shell summon omarchy.menu {\"menu\":\"root\"}' -WindowStyle Hidden } } $shellOpened
  Must "the menu is up, $i" ($up -ge 0 -and (Has-Keys)) "$up ms, in front $(Say-Front (Front))"; if ($i -eq 1) { Shot 'menu' }
  $up = Once { $script:launcher += Appears ($x - 440) ($y + 10) 15 { Keys '{ENTER}' } } $shellOpened # Apps is the first entry
  Must "the launcher is up, $i" ($up -ge 0 -and (Has-Keys)) "$up ms, in front $(Say-Front (Front))"; if ($i -eq 1) { Shot 'launcher' }
  Put-Away ($x - 440) ($y + 10)
}
Limit 'menu opens' $menu 1000
Limit 'launcher opens from the menu' $launcher 1000

# From Hyprland's event, or Enter, to the frame that shows it. On a quiet PC the menu takes 4 frames and the launcher 3, two of them on
# purpose: a window that opens again stays hidden until it has drawn, or its old picture would flash up. Bash on the way adds 5 or more.
# The limits leave one frame of room, or a hiccup of the PC would look like a fault of the shell. Only in the plain run: a loaded one is about the cold start, and one as a person about his own desk.
if (-not $rigLoad -and -not $rigPerson) {
foreach ($i in 1..9) {
  Pause (Get-Random -Maximum 60) 'at no particular moment of a frame'
  Time-Pixels 'menu shortcut, event to pixels' ($x - 143) $y { Shortcut 'omarchy:menu.root' }
  Time-Pixels 'launcher from the menu, Enter to pixels' ($x - 440) ($y + 10) { [Frames]::Arm(); Keys '{ENTER}' }; Put-Away ($x - 440) ($y + 10)
  Time-Pixels 'launcher shortcut, event to pixels' ($x - 440) ($y + 10) { Shortcut 'omarchy:ipc.omarchy.dock.apps' }; Put-Away ($x - 440) ($y + 10)
}
Report 'menu shortcut, event to pixels' 5
Report 'launcher shortcut, event to pixels' 4
Report 'launcher from the menu, Enter to pixels' 5
}

function Start-App([string]$Case, [int]$Max) {
  $up = Once { Ipc omarchy.dock apps } $shellOpened; Must "the launcher is up, $Case" ($up -ge 0 -and (Has-Keys)) "$up ms, in front $(Say-Front (Front))"
  Keys 'character'; Pause 300 'somebody who types fast and knows what he wants'; Shot "typed-$Case"; Keys '{ENTER}'
  $w = [Diagnostics.Stopwatch]::StartNew(); $helper = $process = $window = -1
  while ($window -lt 0 -and $w.Elapsed.TotalSeconds -lt 40) {
    if ($helper -lt 0 -and (Get-Process omarchy-launch-app -ErrorAction SilentlyContinue)) { $helper = [int]$w.ElapsedMilliseconds }
    $p = Get-Process charmap -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($p) { if ($process -lt 0) { $process = [int]$w.ElapsedMilliseconds }; if ($p.MainWindowHandle -ne [IntPtr]::Zero) { $window = [int]$w.ElapsedMilliseconds } }
  }
  Limit "Character Map starts from the launcher, $Case" $window $Max
  Note "of which, $Case" "omarchy-launch-app seen at $helper ms, charmap.exe at $process ms"
  # Giving a new window the keyboard is the window manager's job, and the pretend Hyprland doesn't do it.
  if ($p) { Note "Character Map got the keyboard by itself, $Case" ((Until 5 { $p.Refresh(); [Desk]::GetForegroundWindow() -eq $p.MainWindowHandle }) -ge 0) }
  Shot "launched-$Case"; if ($Case -eq 'second') { Record-Replies } # with a window open
  Stop-Process -Name charmap -Force -ErrorAction SilentlyContinue; $null = Until 10 { -not (Get-Process charmap -ErrorAction SilentlyContinue) }
}
Start-App 'first' 20000 # nothing has been started in this Windows before
Start-App 'second' 3000

Limit 'a notification card shows' (Appears ((Width) - 25) 45 10 { Ipc notifications notify 'Hello from Omarchy' 'Drawn by its own notification code' normal }) 3000
Shot 'notification'
Check-Never-Deaf
Check 'the shell is still running' (Shell-Alive) "$([int]((Get-Process -Id $shell.Id -ErrorAction SilentlyContinue).PrivateMemorySize64 / 1MB)) MB"

# The files, by a second Quickshell once the shell is gone, as both would want the same names. One that can't load goes along, or a silence would be a green.
Stop-Process -Id $shell.Id -Force; $null = Until 10 { -not (Shell-Alive) }
$qml = [IO.Directory]::GetFiles('C:\t\omarchy\shell', '*.qml', 'AllDirectories') | ForEach-Object { $_.Substring(19).Replace('\', '/') } | Sort-Object
[IO.File]::WriteAllText('C:\t\omarchy\shell\rig-broken.qml', "import QtQuick`nItem { notThere: 1 }`n"); $env:LOAD_FILES = (@($qml) + 'rig-broken.qml') -join '|'
Copy-Item C:\kit\rig\loadall.qml C:\t\omarchy\shell\ # beside shell.qml, because the shell's files import each other from the folder the config starts in
$p = Start-Process C:\t\qs\bin\quickshell.exe -ArgumentList '--no-color -p /t/omarchy/shell/loadall.qml' -PassThru -NoNewWindow -RedirectStandardOutput "$Out\loadall.txt" -RedirectStandardError "$Out\loadall.err.txt"
$ms = Until 180 { $p.HasExited -or (Select-String -Path "$Out\loadall.txt" -Pattern 'LOADED' -Quiet) }
if (-not $p.HasExited) { $p.Kill(); $p.WaitForExit(5000) | Out-Null }
'loadall', 'rig-broken' | ForEach-Object { [IO.File]::Delete("C:\t\omarchy\shell\$_.qml") }
$lines = @(Select-String -Path "$Out\loadall.txt" -Pattern 'LOAD\|([^|]*)\|(\w+)\|(.*)' | ForEach-Object { $_.Matches[0] }); $ok = @($lines | Where-Object { $_.Groups[2].Value -eq 'ok' }).Count
$bad = @($lines | Where-Object { $_.Groups[2].Value -ne 'ok' } | ForEach-Object { "$($_.Groups[1].Value): $($_.Groups[3].Value)" }); $broken = @($bad -match '^rig-broken\.qml: '); $bad = @($bad -notmatch '^rig-broken\.qml: ')
Must "set-up: the file that can't load is reported" ([bool]($broken -match 'notThere')) "$broken"
Check 'every QML file loads' ($ok -eq $qml.Count -and $qml.Count -gt 100) "$ok of $($qml.Count) in $ms ms $(($bad | Select-Object -First 5) -join ' ; ')"
Check-Omarchy 'after'
