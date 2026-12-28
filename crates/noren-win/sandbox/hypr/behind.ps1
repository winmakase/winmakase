# For scenarios of winmakase-hypr with Noren behind it. The stand-in's own (LAB/artifacts/hypr/scenarios) are its builder's:
# Behind reads one of them as it is there, makes the changes it is given and hands it back to be run. A change whose text is no
# longer in it stops the run, so that nobody believes a check that is not made any more.
$hypr = 'C:\t\tiler\winmakase-hypr.exe'
# What the stand-in is started with: nothing. "--desk" is the word that lets Noren move the windows of a real desktop. No scenario says it, only the runner may, for a
# lane that is one and a scenario that is meant for it. So one that strays there starts nothing.
$backend = @()
function Words { if ($backend) { @{ ArgumentList = $backend } } else { @{} } } # Start-Process takes no empty list
# Which build this run is of, as a check and by the file of the process itself, for scenarios can run another one than the packed. BUILDS.txt in its folder, or
# in the one above, has a line for it: its path from there, its hash and what it is. Said once for each file.
$proven = @{}
function Prove-Hypr {
  $p = Get-Process winmakase-hypr -ErrorAction SilentlyContinue | Select-Object -First 1; $ran = "$($p.Path)"; if ($proven[$ran]) { return }; $proven[$ran] = $true; $record = ''; $hash = ''
  if ($ran) { $hash = (Get-FileHash $ran).Hash; $near = Split-Path $ran; foreach ($up in (Split-Path $near), $near) { if (Test-Path "$up\BUILDS.txt") { [IO.File]::ReadAllLines("$up\BUILDS.txt") | Where-Object { $_.StartsWith($ran.Substring($up.Length + 1) + ' ') } | ForEach-Object { $record = $_ } } } }
  # The program says itself when its source had changes that are in no commit. The record has to say so then, too.
  $made = if ($ran) { [regex]::Match([Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($ran)), '[0-9a-f]{12}-dirty').Value }; $known = -not $made -or $record -match 'in no commit'
  # One that does not run may have said why. It is started once more for that.
  $why = ''; if (-not $ran) { $words = Words; $p = Start-Process $hypr @words -NoNewWindow -PassThru -RedirectStandardOutput "$env:TEMP\why-out.txt" -RedirectStandardError "$env:TEMP\why-err.txt"; if ($p.WaitForExit(5000)) { $why = "; it ends at once and says: $((Get-Content "$env:TEMP\why-err.txt", "$env:TEMP\why-out.txt" | Where-Object { $_ } | Select-Object -First 3) -join ' ')" } else { $why = '; started once more it stays'; Stop-Process -Id $p.Id -Force } }
  $right = $ran -eq $hypr -and ($record -split ' ')[1] -eq $hash -and $known
  Check 'set-up: the build that runs is the one on record' $right "$ran $hash $backend; on record: $record$(if ($ran -ne $hypr) { "; meant was $hypr" })$(if (-not $known) { "; built from $made, which the record does not say" })$why" | Out-Host
  if (-not $right) { throw 'NOT A RESULT: the build that is meant to be tested does not run, so nothing after this would say anything about it' }
}

# As the rig's, for a program that wants arguments.
function Start-Hypr([switch]$Fake) {
  if (-not (Get-Process winmakase-hypr -ErrorAction SilentlyContinue)) { $words = Words; Start-Process $hypr @words -WindowStyle Hidden | Out-Null }
  $ms = Until 20 { [Desk]::Request($hyprPipe, 'j/monitors') }; Prove-Hypr; "winmakase-hypr $backend answers after $ms ms"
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
# Alt+Tab is Omarchy's with Noren, and Windows' own only for whoever asks for it. Then it lists every window, whatever workspace it is on.
function Want-Windows-AltTab { $env:WINMAKASE_HOME = 'C:\t\run\winmakase'; New-Item -ItemType Directory -Force $env:WINMAKASE_HOME | Out-Null; [IO.File]::WriteAllText("$env:WINMAKASE_HOME\config.toml", "[keys]`nalt_tab = `"windows`"`n") }
# To be run after the stand-in's tools.ps1 and explorer.ps1, whose functions of the same names it replaces.
$asNoren = {
  # A hidden window lies under Noren's backdrop.
  function Covered([long]$Handle) { foreach ($w in [Desk]::Visible()) { if ($w.Handle -eq $Handle) { return $false }; if ($w.Class -eq 'noren-backdrop') { return $true } }; $false }
  function Hidden([string]$Title) { Covered (Place $Title).Handle }
  function Start-Logged([string]$Name) { $words = Words; Start-Process $hypr @words -NoNewWindow -RedirectStandardOutput "$Out\$Name.out.txt" -RedirectStandardError "$Out\$Name.err.txt"; Start-Hypr; Start-Sleep 1 }
}
function Behind([string]$Scenario, [object[]]$Changes = @()) {
  $text = [IO.File]::ReadAllText("C:\kit\scenarios\$Scenario.ps1")
  foreach ($c in $Changes) { if (-not $text.Contains($c[0])) { throw "$Scenario has changed and no longer says: $($c[0])" }; $text = $text.Replace($c[0], $c[1]) }
  foreach ($f in 'tools', 'explorer') { $text = $text.Replace(". C:\t\hypr\$f.ps1", ". C:\t\hypr\$f.ps1; . `$asNoren") }
  $text = [regex]::Replace($text, '\[Hyp\]::Cloaked\((\(Place [^()]+\)\.Handle|\$_\.Handle)\)', '(Covered $1)').Replace('C:\t\hypr\winmakase-hypr.exe', $hypr)
  if ($text.Contains('[Hyp]::Cloaked')) { throw "$Scenario asks whether a window is cloaked in a way that is not known here" }
  [scriptblock]::Create($text)
}
