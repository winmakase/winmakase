# The shell's bar goes when we do and comes back two seconds after we do. Its strip is reserved again only then, and until then every tile has the room it had:
# no window that one can see is touched, neither at the start nor when the bar comes. And when no bar comes, the next tile takes the strip.
. C:\t\tiler\behind.ps1
. C:\t\hypr\tools.ps1; . $asNoren
. C:\t\tiler\apps.ps1
$i = New-Object Diagnostics.ProcessStartInfo 'C:\t\tiler\bar.exe'; $i.UseShellExecute = $false; $i.CreateNoWindow = $true; $i.RedirectStandardInput = $true; $i.RedirectStandardOutput = $true; $i.WorkingDirectory = 'C:\Windows'
$bar = [Diagnostics.Process]::Start($i); $null = $bar.StandardOutput.ReadLine(); function Bar([string]$Order) { $bar.StandardInput.WriteLine($Order); $said = $bar.StandardOutput.ReadLine(); if ($said -ne 'ok') { throw "the bar would not $($Order): $said" }; Start-Sleep 1 }
# Not Screen's WorkingArea: that is as it was when it was first asked for.
function Top { [Windows.Forms.SystemInformation]::WorkingArea.Y }
function Known { @(Hyprctl clients | ForEach-Object { $_ }).Count }
function Gone { Until 8 { -not (Get-Process winmakase-hypr -ErrorAction SilentlyContinue) } | Out-Null; Start-Sleep 1 }
function Spots { ($apps | ForEach-Object { "$($_.Name) $(Spot $_)$(if (Covered $_.Handle) { ' hidden' })" }) -join '; ' }
$env:WINMAKASE_PROFILE = '1'; Bar 'reserve 40'; $free = Top; $apps = @(foreach ($n in 1..5) { Open-App "k$n" "at=$(100 + 60 * $n),$(80 + 40 * $n),800,600" }); [Desk]::SetCursorPos((Width) - 2, (Height) - 2) | Out-Null
Start-Hypr; Until 10 { (Known) -eq 5 } | Out-Null; Start-Sleep 1; foreach ($n in 3, 4) { Sent $apps[$n] '2' }; Start-Sleep 1; $was = Spots; Note 'the desktop' $was
$highest = { ($apps[0..2] | ForEach-Object { [Desk]::Describe([IntPtr]$_.Handle).Y } | Measure-Object -Minimum).Minimum }; $under = & $highest
Check 'set-up: a strip is reserved, three tiles are under it and two are hidden' ($free -eq 40 -and $under -ge 40 -and @([regex]::Matches($was, 'hidden')).Count -eq 2) "work area from $free; $was"
foreach ($way in 'stopped', 'killed', 'stopped again') {
  if ($way -eq 'killed') { Get-Process winmakase-hypr | Stop-Process -Force } else { Hypr-Do 'hl.dsp.exit()' }; Gone; Bar 'release'; Start-Sleep 1; $none = Top; foreach ($a in $apps) { Tell $a 'trace on' }
  Start-Hypr; $ms = Until 10 { (Known) -eq 5 }; Start-Sleep 2; $between = Spots; Bar 'reserve 40'; Start-Sleep 3; $now = Spots; $t = @(Traces $apps); $asked = ($t | ForEach-Object { "$($_.Name) $($_.Calls) calls, $($_.Moves) moves" }) -join ', '
  Check "$($way): set-up: the strip was free at the start and is reserved after it" ($none -eq 0 -and (Top) -eq 40 -and $ms -ge 0) "from $none, then from $(Top)"
  Check "$($way): every window is where it was, before the bar and with it" ($between -eq $was -and $now -eq $was) "before it: $between; with it: $now"
  Check "$($way): no window one can see was asked anything, and none was moved" (@($t[0..2] | Where-Object Calls).Count -eq 0 -and @($t | Where-Object Moves).Count -eq 0) $asked
  Note "$($way): what each heard" (($t | ForEach-Object { "$($_.Name): $($_.Line)" }) -join '; ')
}
Hypr-Do 'hl.dsp.exit()'; Gone; Bar 'release'; Start-Sleep 1; Start-Hypr; Until 10 { (Known) -eq 5 } | Out-Null; Start-Sleep 2; $held = & $highest; $apps += Open-App 'new' 'at=300,300,500,400'; Start-Sleep 2; $then = & $highest
Check 'without a bar the strip is kept free, and the next tile fills it' ($held -eq $under -and $then -eq $under - 40) "the highest tile from $under with the bar, from $held without it, from $then with one more tile"
Copy-Item C:\t\run\hypr\rig\hyprland.log, C:\t\home\.local\state\winmakase\logs\hypr-*.log $Out; Hypr-Do 'hl.dsp.exit()'; Gone; $bar.StandardInput.Close(); $null = $bar.WaitForExit(5000); Close-Apps $apps
