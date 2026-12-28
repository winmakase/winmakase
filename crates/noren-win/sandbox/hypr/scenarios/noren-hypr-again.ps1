# Where each window belongs is left on the window itself, so the next one of us knows it. Stopped and started again, and killed and started again, over windows on
# three workspaces, a split that was turned, one that floats and one that is fullscreen: nothing has moved, and nothing moves. --forget takes it off them again, and
# the start after that finds them as if there had never been one of us.
. C:\t\tiler\behind.ps1
. C:\t\hypr\tools.ps1; . $asNoren
. C:\t\tiler\apps.ps1
Add-Type 'using System; using System.Runtime.InteropServices; public static class Left { [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr GetPropW(IntPtr h, string s); public static long On(long h) { return GetPropW((IntPtr)h, "noren-place").ToInt64(); } }'
$apps = @(foreach ($n in 1..8) { Open-App "k$n" "at=$(100 + 60 * $n),$(80 + 40 * $n),800,600" }); [Desk]::SetCursorPos((Width) - 2, (Height) - 2) | Out-Null
function Named([int]$Number) { "window = 'title:^noren-try k$Number$'" }
function Known { @(Hyprctl clients | ForEach-Object { $_ }).Count }
function To([int]$Number) { Hypr-Do "hl.dsp.focus({ workspace = $Number })"; Until 5 { (Workspace) -eq $Number } | Out-Null; Start-Sleep -Milliseconds 500 }
function Turn-Split { Hypr-Do "hl.dsp.focus({ $(Named 3) })"; Start-Sleep -Milliseconds 300; Hypr-Do 'hl.dsp.layout("togglesplit")'; Start-Sleep -Milliseconds 700; ($apps[0..2] | ForEach-Object { Spot $_ }) -join '; ' }
# Which workspace is shown, and of each window what is told of it, where it is in truth and whether one can see it.
function All-Of-It {
  $told = @{}; Hyprctl clients | ForEach-Object { $_ } | ForEach-Object { $told[$_.title.Substring(10)] = "$($_.workspace.name)$(if ($_.floating) { ' floating' })$(if ($_.fullscreen) { " fullscreen $($_.fullscreen)" })" }
  "shown $(Workspace); " + (($apps | ForEach-Object { "$($_.Name) on $($told[$_.Name]) $(Spot $_)$(if (Covered $_.Handle) { ' hidden' })" }) -join '; ')
}
function Bits { ($apps | ForEach-Object { '{0:x}' -f [Left]::On($_.Handle) }) -join ' ' }
function Gone { Until 8 { -not (Get-Process winmakase-hypr -ErrorAction SilentlyContinue) } | Out-Null; Start-Sleep 1 }
# None is moved. Those that are hidden are asked once each, to go under our new backdrop, and those one can see are asked nothing.
function Moved($Hidden) { foreach ($t in Traces $apps) { if ($t.Moves -or $t.Calls -ne [int]($Hidden -contains $t.Name)) { "$($t.Name) $($t.Moves) moves, $($t.Calls) calls" } } }

Check 'nothing is on a window before the first start' ((Bits) -eq '0 0 0 0 0 0 0 0') (Bits)
Start-Hypr; Until 10 { (Known) -eq 8 } | Out-Null; Start-Sleep 1
foreach ($n in 3, 4, 5) { Sent $apps[$n] '2' }; foreach ($n in 6, 7) { Sent $apps[$n] '3' }; Start-Sleep 1
$flat = ($apps[0..2] | ForEach-Object { Spot $_ }) -join '; '; $turned = Turn-Split; Check 'the split is turned' ($turned -ne $flat) "$flat, then $turned"
To 3; Hypr-Do "hl.dsp.window.fullscreen({ $(Named 8) })"; Start-Sleep 1
To 2; Hypr-Do "hl.dsp.window.float({ $(Named 6) })"; Start-Sleep -Milliseconds 500; Hypr-Do "hl.dsp.window.move({ x = 333, y = 222, $(Named 6) })"; Start-Sleep 1
$was = All-Of-It; $bits = Bits; Note 'the desktop' $was; Note 'what is on the windows' $bits; Shot 'before'
Check 'three workspaces, one floating, one fullscreen' (@([regex]::Matches($was, ' on 1 ')).Count -eq 3 -and @([regex]::Matches($was, ' on 2')).Count -eq 3 -and @([regex]::Matches($was, ' on 3')).Count -eq 2 -and $was -match 'k6 on 2 floating' -and $was -match 'k8 on 3 fullscreen') $was
Check 'something is on each window' (($bits -split ' ') -notcontains '0') $bits
$under = @($apps | Where-Object { Covered $_.Handle } | ForEach-Object Name); Note 'hidden' ($under -join ' ')
foreach ($way in 'stopped', 'killed', 'stopped again') {
  if ($way -eq 'killed') { Get-Process winmakase-hypr | Stop-Process -Force } else { Hypr-Do 'hl.dsp.exit()' }; Gone; $between = Bits; if ($way -eq 'stopped') { Shot 'between' }
  foreach ($a in $apps) { Tell $a 'trace on' }; Start-Hypr; $ms = Until 10 { (Known) -eq 8 }; Start-Sleep 3; $moved = @(Moved $under); $now = All-Of-It
  Check "$way and started again, everything is as it was" ($ms -ge 0 -and $now -eq $was) $now
  Check "$($way): no window was moved, and only the hidden ones were asked, once each" ($moved.Count -eq 0 -and $under.Count -eq 5) $(if ($moved) { $moved -join '; ' } else { 'as it should be' })
  Check "$($way): it stays on the windows" ($between -eq $bits -and (Bits) -eq $bits) "$between, then $(Bits)"
}
Shot 'after'; To 1; $back = Turn-Split; Check 'it knows the split, not only the places' ($back -eq $flat) "$back"
Press 'Caps+3'; $ms = Until 3 { (Workspace) -eq 3 }; Check 'and chords work' ($ms -ge 0) "$ms ms"; To 2
Hypr-Do 'hl.dsp.exit()'; Gone; $p = Start-Process $hypr -ArgumentList '--forget' -WindowStyle Hidden -Wait -PassThru -RedirectStandardOutput "$Out\forget.txt"; $left = @([Desk]::Visible() | Where-Object { [Left]::On([long]$_.Handle) } | ForEach-Object Class)
Check '--forget takes it off all of them' ((Bits) -eq '0 0 0 0 0 0 0 0' -and $left.Count -eq 0) "exit code $($p.ExitCode); $(([IO.File]::ReadAllText("$Out\forget.txt")).Trim()); $(Bits); $($left -join ', ')"
Start-Hypr; Until 10 { (Known) -eq 8 } | Out-Null; Start-Sleep 3; $new = All-Of-It; Check 'and then all are on the one workspace, as at a first start' ($new -match '^shown 1;' -and @([regex]::Matches($new, ' on 1')).Count -eq 8) $new; Shot 'forgotten'
Copy-Item C:\t\run\hypr\rig\hyprland.log $Out; Hypr-Do 'hl.dsp.exit()'; Gone; Close-Apps $apps
