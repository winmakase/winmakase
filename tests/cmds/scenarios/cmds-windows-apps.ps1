# What a Sandbox has not got: a new tab in the Windows Terminal that is open (Super+Alt+Return, where Omarchy has tmux), Windows' Clock on the three keys for reminders, and a Magnifier that makes the screen larger. The rest is in cmds-windows-has.
# Red means: the key does nothing, or a second window comes and no tab, or a card where the Clock should be, or the screen stays as large as it was (every kit up to db97b98).
# Runs once: nothing in it is a matter of time.
# Must have run: winmakase-hypr, omarchy-reminder
. C:\t\hypr\tools.ps1
if (-not (Get-Command wt.exe -ErrorAction SilentlyContinue)) { throw 'NOT A RESULT: there is no Windows Terminal here' }
if (-not @(Get-AppxPackage *WindowsAlarms*).Count) { throw 'NOT A RESULT: Windows has no Clock here' }
if (-not (Test-Path C:\t\home\.config\hypr\hyprland.lua)) { $null = New-Item -ItemType Directory -Force C:\t\home\.config; Copy-Item -Recurse -Force C:\t\omarchy\config\hypr C:\t\home\.config }
function Clients { @(Hyprctl clients | ForEach-Object { $_ }) }
function Runs([string]$Name) { @(Get-Process $Name -ErrorAction SilentlyContinue).Count }
function Say { $all = @(Clients | ForEach-Object { "$($_.class) '$($_.title)' $($_.size -join 'x') at $($_.at -join ',')" }); if ($all) { $all -join '; ' } else { 'no window' } }
function Close-All { foreach ($c in Clients) { Hypr-Do ('hl.dsp.window.close({ window = "address:' + $c.address + '" })') }; Must 'set-up: every window is closed' ((Until 15 { @(Clients).Count -eq 0 }) -ge 0) (Say) }
function Opens([string]$What, [int[]]$Keys, [string]$Class) { Chord $Keys; $ms = Until 15 { @(Clients | Where-Object { $_.class -like "*$Class*" }).Count -eq 1 }; Check $What ($ms -ge 0) "$ms ms; $(Say)"; if ($ms -ge 0) { Pause 1500 'it has drawn itself, for the picture'; Shot ($What -replace '\W+', '-') | Out-Null }; Close-All }
$win = 0x5B; $ctrl = 0xA2; $alt = 0xA4; $shift = 0xA0
Plain-Wallpaper; Start-Hypr | Out-Host

Opens 'Super+Ctrl+R opens the Clock' @($win, $ctrl, 0x52) 'WindowsAlarms'
Opens 'Super+Ctrl+Alt+R too' @($win, $ctrl, $alt, 0x52) 'WindowsAlarms'
Opens 'and Super+Shift+Ctrl+R' @($win, $shift, $ctrl, 0x52) 'WindowsAlarms'

# The upper and the left edge of the screen show the picture behind the window, until it is enlarged: then one of them does not.
# Not the lower one: Windows' own taskbar is see-through and changes its shade by itself.
function Edges { "$([Desk]::Pixel(960, 3)) $([Desk]::Pixel(3, [int]((Height) / 2)))" }
Open-Demo 'one' 'SteelBlue'; Must 'set-up: a window is there' ((Until 20 { @(Clients).Count -eq 1 }) -ge 0) (Say); Pause 1500 'it has drawn itself'; $were = Edges
Chord @($win, $ctrl, 0x5A); $ms = Until 15 { (Edges) -ne $were }; Pause 1500 'it zooms in for a while'; Shot 'zoom' | Out-Null; Check 'Super+Ctrl+Z makes the screen larger' ($ms -ge 0) "$ms ms; edges $were, then $(Edges); $(Say)"
Chord @($win, $ctrl, $alt, 0x5A); $ms = Until 15 { (Edges) -eq $were -and (Runs Magnify) -eq 0 }; Shot 'zoom-gone' | Out-Null; Check 'Super+Ctrl+Alt+Z puts it back' ($ms -ge 0) "$ms ms; edges $were, now $(Edges); $(Say)"; Close-All

# A tab in the terminal that is open, and before that a terminal where there is none. It comes last, as a terminal with two tabs asks before it closes.
Chord @($win, $alt, 0x0D); $ms = Until 20 { (Runs OpenConsole) -eq 1 -and @(Clients).Count -eq 1 }; Check 'Super+Alt+Return with no terminal open: one opens' ($ms -ge 0) "$ms ms; $(Say)"
if ($ms -lt 0) { Chord @($win, 0x0D); Must 'set-up: Super+Return opens a terminal' ((Until 20 { @(Clients).Count -eq 1 }) -ge 0) (Say) }; Pause 1500 'the terminal has drawn itself'
$shells = Runs OpenConsole; Chord @($win, $alt, 0x0D); $ms = Until 15 { (Runs OpenConsole) -eq $shells + 1 }; Pause 1500 'a second window would be there by now'
Check 'and again: a new tab in it, no second window' ($ms -ge 0 -and @(Clients).Count -eq 1) "$ms ms, $(Runs OpenConsole) shells; $(Say)"; Shot 'a-new-tab' | Out-Null
