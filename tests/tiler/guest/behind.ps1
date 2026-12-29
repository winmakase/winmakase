# What the scenarios of winmakase-hypr with Noren share. The program is the kit's.
$hypr = 'C:\t\noren\winmakase-hypr.exe'
# What the stand-in is started with: nothing. "--desk" is the word that lets Noren move the windows of a real desktop. No scenario says it, only the runner may, for a
# lane that is one and a scenario that is meant for it. So one that strays there starts nothing. A build that still has a choice of window managers, as kit six, is
# told of Noren. That goes when nothing is compared with one any more.
$chooses = @{}
function Own-Words { if (-not $chooses.ContainsKey($hypr)) { $chooses[$hypr] = (& $hypr --help 2>&1 | Out-String).Contains('--backend <name>') }; if ($chooses[$hypr]) { '--backend', 'noren' } }
function Words { $all = @(Own-Words); if ($all.Count) { @{ ArgumentList = $all } } else { @{} } } # Start-Process takes no empty list
# Which build this run is of, as a check and by the file of the process itself, for scenarios can run another one than the packed. BUILDS.txt in its folder, or
# in the one above, has a line for it: its path from there, its hash and what it is. A kit has COMMIT.txt beside it instead, which begins with the commit and names the
# hash. Said once for each file.
$proven = @{}
function Prove-Hypr {
  $p = Get-Process winmakase-hypr -ErrorAction SilentlyContinue | Select-Object -First 1; $ran = if ($p) { [Desk]::PathOf($p.Id) } else { '' }; if ($proven[$ran]) { return }; $proven[$ran] = $true; $record = ''; $hash = ''
  if ($ran) { $hash = (Get-FileHash $ran).Hash; $near = Split-Path $ran; foreach ($up in (Split-Path $near), $near) { if (Test-Path "$up\BUILDS.txt") { [IO.File]::ReadAllLines("$up\BUILDS.txt") | Where-Object { $_.StartsWith($ran.Substring($up.Length + 1) + ' ') } | ForEach-Object { $record = $_ } } }; if (-not $record -and (Test-Path "$near\COMMIT.txt")) { $kit = [IO.File]::ReadAllText("$near\COMMIT.txt"); if ($kit -match "(?i)\b$hash\b") { $record = "$(Split-Path $ran -Leaf) $hash $(($kit -split '\s')[0]), by its COMMIT.txt" } } }
  # The program says itself when its source had changes that are in no commit. The record has to say so then, too.
  $made = if ($ran) { [regex]::Match([Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($ran)), '[0-9a-f]{12}-dirty').Value }; $known = -not $made -or $record -match 'in[ -]no[ -]commit'
  # One that does not run may have said why. It is started once more for that.
  $why = ''; if (-not $ran) { $words = Words; $p = Start-Process $hypr @words -NoNewWindow -PassThru -RedirectStandardOutput "$env:TEMP\why-out.txt" -RedirectStandardError "$env:TEMP\why-err.txt"; if ($p.WaitForExit(5000)) { $why = "; it ends at once and says: $((Get-Content "$env:TEMP\why-err.txt", "$env:TEMP\why-out.txt" | Where-Object { $_ } | Select-Object -First 3) -join ' ')" } else { $why = '; started once more it stays'; Stop-Process -Id $p.Id -Force } }
  $right = $ran -eq $hypr -and ($record -split ' ')[1] -eq $hash -and $known
  Check 'set-up: the build that runs is the one on record' $right "$ran $hash $(Own-Words); on record: $record$(if ($ran -ne $hypr) { "; meant was $hypr" })$(if (-not $known) { "; built from $made, which the record does not say" })$why" | Out-Host
  if (-not $right) { throw 'NOT A RESULT: the build that is meant to be tested does not run, so nothing after this would say anything about it' }
}

function Follow-Windows {
  [Desk]::Request($hyprPipe, 'eval hl.config({ input = { follow_mouse = 1 } })') | Out-Null
  $mode = (Hyprctl 'getoption input:follow_mouse').int
  Must 'set-up: Omarchy hover focus is on' ($mode -eq 1) "follow_mouse = $mode"
}
# As the rig's, for a program that wants arguments.
function Start-Hypr([switch]$Fake) {
  if (-not (Get-Process winmakase-hypr -ErrorAction SilentlyContinue)) { $words = Words; Start-Process $hypr @words -WindowStyle Hidden | Out-Null }
  $ms = Until 20 { [Desk]::Request($hyprPipe, 'j/monitors') }; Prove-Hypr; "winmakase-hypr $(Own-Words) answers after $ms ms"
}
# Windows does not put every window in front that a script opens, and what is pressed or typed then goes to another one: twice on 24 December 2026 a Win+arrow
# went to the desktop. A click on its title brings a window up when nothing else does. When that is no help either, nothing after it would say anything.
function Bring-Up([string]$Title) {
  if ((Until 2 { (Foreground) -eq $Title }) -ge 0) { return }
  $p = Place $Title; if (-not $p) { throw "NOT A RESULT: there is no window '$Title' to bring to the front" }
  $x = $p.X + 200; $y = $p.Y + 12; $over = [Desk]::At($x, $y).Title; if ($over -ne $Title) { throw "NOT A RESULT: '$over' lies over the title of '$Title'" }
  [Desk]::SetCursorPos($x, $y) | Out-Null; [Desk]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [Desk]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
  if ((Until 3 { (Foreground) -eq $Title }) -lt 0) { throw "NOT A RESULT: '$Title' does not come to the front, not even by a click, and '$(Foreground)' is there" }
}
# What Noren or the shell has to do before the rest makes sense: a red, and the scenario ends there. "set-up: ..." is about the ground only. The rig's own, for the runners that have none yet.
if (-not (Get-Command Must -ErrorAction SilentlyContinue)) { function Must([string]$Name, $Pass, $Value = '') { Check $Name $Pass $Value; if (-not $Pass) { throw "it ends here, as everything after it needs this: $Name" } } }
# For the first window of a scenario, which may come after another one that has left the taskbar in front. Windows then gives a new window no keyboard.
function Come-Up([string]$Title) { if ((Until 15 { Place $Title }) -lt 0) { throw "NOT A RESULT: '$Title' did not open" }; Start-Sleep -Milliseconds 300; Bring-Up $Title }
# Does something and waits until Noren is through with it, for whoever looks at the windows next. For every request Noren writes a line (noren-ask), and another one when it has seen each window in
# its place and in its order (noren-settled ... left=0). Milliseconds, or -1 after 5 s. $Many is how many requests come at least, of this name where others come as well. What is done runs in here,
# so a variable that it sets for later is a $script: one.
function Settled([scriptblock]$Does, [int]$Many = 1, [string]$Of = '\w+') {
  $whole = { -join @(Get-Item C:\t\home\.local\state\winmakase\logs\hypr-*.log -ErrorAction SilentlyContinue | Sort-Object CreationTime | ForEach-Object { $r = New-Object IO.StreamReader (New-Object IO.FileStream $_.FullName, 'Open', 'Read', 'ReadWrite, Delete'); try { $r.ReadToEnd() } finally { $r.Dispose() } }) }
  $hadThen = (& $whole).Length; & $Does | Out-Null
  Until 5 { $new = (& $whole).Substring($hadThen); [regex]::Matches($new, " noren-ask name=$Of ").Count -ge $Many -and [regex]::Matches($new, ' noren-settled .* left=0').Count -ge [regex]::Matches($new, ' noren-ask ').Count }
}
# To be run after the stand-in's tools.ps1 and explorer.ps1, whose functions of the same names go by GlazeWM's ways.
$asNoren = {
  # GlazeWM has Windows cloak a window. With Noren a hidden one lies under Noren's backdrop.
  function Covered([long]$Handle) { foreach ($w in [Desk]::Visible()) { if ($w.Handle -eq $Handle) { return $false }; if ($w.Class -eq 'noren-backdrop') { return $true } }; $false }
  function Hidden([string]$Title) { Covered (Place $Title).Handle }
  function Start-Logged([string]$Name) { $words = Words; Start-Process $hypr @words -NoNewWindow -RedirectStandardOutput "$Out\$Name.out.txt" -RedirectStandardError "$Out\$Name.err.txt"; Start-Hypr; Start-Sleep 1 }
}
