# The keys whose work on Omarchy a Linux program does, or that Windows does itself: each starts what Windows has for it, at once.
# Red means: the key does nothing, or shows a card where Windows' Magnifier, Narrator or page of settings should be (every kit up to db97b98), or Task Manager is a tile, or the Magnifier moves the windows, or the second key doesn't end it.
# Runs once: nothing in it is a matter of time. The Clock, the new tab and whether the screen gets larger are in cmds-windows-apps: a Sandbox has neither of the first two, and its Magnifier stays at 100 %.
# Must have run: winmakase-hypr, xdg-open
. C:\t\hypr\tools.ps1
# Docker Desktop, as far as anybody can tell: a prompt under its name, where its installer puts it.
$docker = "$env:ProgramFiles\Docker\Docker\Docker Desktop.exe"
$null = New-Item -ItemType Directory -Force (Split-Path $docker); Copy-Item "$env:SystemRoot\System32\cmd.exe" $docker
if (-not (Test-Path C:\t\home\.config\hypr\hyprland.lua)) { $null = New-Item -ItemType Directory -Force C:\t\home\.config; Copy-Item -Recurse -Force C:\t\omarchy\config\hypr C:\t\home\.config }
function Clients { @(Hyprctl clients | ForEach-Object { $_ }) }
function Runs([string]$Name) { @(Get-Process $Name -ErrorAction SilentlyContinue).Count }
function Say { $all = @(Clients | ForEach-Object { "$($_.class) '$($_.title)' $($_.size -join 'x') at $($_.at -join ',')" }); if ($all) { $all -join '; ' } else { 'no window' } }
function Close-All { foreach ($c in Clients) { Hypr-Do ('hl.dsp.window.close({ window = "address:' + $c.address + '" })') }; Must 'set-up: every window is closed' ((Until 15 { @(Clients).Count -eq 0 }) -ge 0) (Say) }
# Compare Windows' view of Ctrl with the chord in the stand-in's log. Do not send a release to clear it.
function Ctrl-State {
  $down = [Desk]::Held()
  "left=$($down -contains 0xA2) right=$($down -contains 0xA3)"
}
function Write-CtrlTrace {
  foreach ($line in [Desk]::CtrlTrace) { Note 'Ctrl timing' $line }
  [Desk]::CtrlTrace.Clear()
}
function Opens([string]$What, [int[]]$Keys, [string]$Class) {
  $slash = $Keys -contains 0xBF
  if ($slash) { $beforeSlash = Ctrl-State }
  Chord $Keys
  if ($slash) { $afterSlash = Ctrl-State; Write-CtrlTrace }
  $ms = Until 15 { @(Clients | Where-Object { $_.class -like "*$Class*" }).Count -eq 1 }
  if ($slash) { Note 'Ctrl in Windows' "before closing Magnifier $beforeClose, after release $afterClose, before Super $beforeSlash, after slash $afterSlash, when judged $(Ctrl-State)" }
  Check $What ($ms -ge 0) "$ms ms; $(Say)"
  if ($ms -ge 0) { Pause 1500 'it has drawn itself, for the picture'; Shot ($What -replace '\W+', '-') | Out-Null }
  Close-All
}
$win = 0x5B; $ctrl = 0xA2; $alt = 0xA4; $shift = 0xA0
$beganHere = Get-Date
Plain-Wallpaper; Start-Hypr | Out-Host; Check 'the config has no errors' (-not "$((Hyprctl configerrors) -join '')") "$((Hyprctl configerrors) -join '; ')"

# The Magnifier, over a window.
[Desk]::CtrlTrace = New-Object 'System.Collections.Generic.List[string]'
try {
Open-Demo 'one' 'SteelBlue'; Must 'set-up: a window is there' ((Until 20 { @(Clients).Count -eq 1 }) -ge 0) (Say); Pause 1500 'it has drawn itself'
$was = @(Clients)[0]; Chord @($win, $ctrl, 0x5A); $ms = Until 15 { (Runs Magnify) -eq 1 }; Pause 2500 'it zooms in for a while'; Shot 'zoom' | Out-Null
$is = @(Clients | Where-Object { $_.address -eq $was.address })[0]; Check 'Super+Ctrl+Z starts the Magnifier' ($ms -ge 0) "$ms ms; $(Say)"
Check 'and no window moves for it' ("$($is.size) $($is.at)" -eq "$($was.size) $($was.at)") "before $($was.size -join 'x') at $($was.at -join ','); $(Say)"
if ($ms -ge 0) {
  $beforeClose = Ctrl-State
  Chord @($win, $ctrl, $alt, 0x5A)
  $afterClose = Ctrl-State
  $ms = Until 15 { (Runs Magnify) -eq 0 }
  Check 'Super+Ctrl+Alt+Z ends it' ($ms -ge 0) "$ms ms; $(Say)"
}
Pause 800 'the screen is as large as before'; Shot 'zoom-gone' | Out-Null; Close-All

Opens 'Super+slash opens the page for displays' @($win, 0xBF) 'immersivecontrolpanel'
Opens 'Super+Ctrl+Delete too' @($win, $ctrl, 0x2E) 'immersivecontrolpanel'
Opens 'Super+Ctrl+H opens Settings' @($win, $ctrl, 0x48) 'immersivecontrolpanel'

# Task Manager, where Omarchy has btop: it floats, at the size that Omarchy's rule for btop gives. It is busy when it comes, and takes its
# place a quarter of a second later: so Windows is asked where it is, and not only the window manager where it wants it.
function For-Windows { $p = Place 'Task Manager'; if ($p) { "$($p.W)x$($p.H) at $($p.X),$($p.Y)" } else { 'no such window' } }
function In-The-Middle { $p = Place 'Task Manager'; $p -and [Math]::Abs($p.W - 875) -le 20 -and [Math]::Abs($p.H - 600) -le 20 -and [Math]::Abs($p.X + $p.W / 2 - 960) -le 10 }
Chord @($win, $shift, 0x54); $ms = Until 20 { @(Clients | Where-Object { $_.class -eq 'Taskmgr' }).Count -eq 1 }; $right = Until 5 { @(Clients | Where-Object { $_.class -eq 'Taskmgr' -and $_.floating -and "$($_.size)" -eq '875 600' }).Count -eq 1 }
$there = Until 5 { In-The-Middle }; Pause 1500 'it has drawn itself, for the picture'; Shot 'task-manager' | Out-Null
Check 'Super+Shift+T opens Task Manager, and it floats as btop does on Omarchy' ($ms -ge 0 -and $right -ge 0) "$ms ms; $(Say); floating: $(@(Clients | Where-Object { $_.class -eq 'Taskmgr' }).floating)"
Check 'and that is where Windows has it' ($there -ge 0 -and (In-The-Middle)) "after $there ms; at the end $(For-Windows)"; Close-All

$binds = @(Hyprctl binds | ForEach-Object { $_ }); $music = @(65, 73 | ForEach-Object { $mask = $_; "$(@($binds | Where-Object { $_.modmask -eq $mask -and $_.key -eq 'M' } | ForEach-Object arg) -join ', ')" })
Check 'Super+Shift+Alt+M starts what Super+Shift+M starts' ($music[0] -and $music[0] -eq $music[1]) "$($music -join ' / ')"
# With its input closed the prompt can finish between two looks. Windows records the start even then.
$pressed = Get-Date
Chord @($win, $shift, 0x44)
$ms = Until 15 {
  @(Get-WinEvent -FilterHashtable @{ LogName = 'Security'; Id = 4688; StartTime = $pressed } -ErrorAction SilentlyContinue |
    Where-Object { $_.Properties[5].Value -eq $docker }).Count -eq 1
}
if ($ms -lt 0) {
  $seen = Get-WinEvent -FilterHashtable @{ LogName = 'Security'; Id = 4688; StartTime = $beganHere } -MaxEvents 1 -ErrorAction SilentlyContinue
  Must 'set-up: Windows records program starts in this run' ([bool]$seen)
}
Check 'Super+Shift+D starts Docker Desktop where it is installed' ($ms -ge 0) "$ms ms for Windows to record the start of $docker"
Stop-Process -Name 'Docker Desktop' -Force -ErrorAction SilentlyContinue
Chord @($win, $ctrl, 0x0D); $ms = Until 20 { (Runs Narrator) -eq 1 }; Check 'Super+Ctrl+Return starts Narrator' ($ms -ge 0) "$ms ms; $(Say)"
if ($ms -ge 0) { Pause 4000 'it says its first words'; Chord @($win, $ctrl, 0x0D); $ms = Until 20 { (Runs Narrator) -eq 0 }; Check 'and ends it' ($ms -ge 0) "$ms ms" }
} finally {
  Write-CtrlTrace
  [Desk]::CtrlTrace = $null
}
