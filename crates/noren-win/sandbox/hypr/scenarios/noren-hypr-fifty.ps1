# Fifty windows of coding agents that nobody looks at, beside five ordinary ones, all open before Noren starts: how often each is
# moved until everything is in its place, and how long the one call for all of them takes, which only Windows can say. That a switch asks
# nothing of the fifty is a host test, fifty_that_nobody_looks_at_are_asked_once in winmakase-hypr's tests/noren/start.rs, and that nothing is
# asked of any window while nothing happens is in there and in noren-hypr-session.
. C:\t\tiler\behind.ps1
. C:\t\hypr\tools.ps1; . $asNoren
. C:\t\tiler\timing.ps1
. C:\t\tiler\apps.ps1
$env:WINMAKASE_PROFILE = '1'; $env:WINMAKASE_HYPR_TRACE = ''; $env:WINMAKASE_HOME = 'C:\t\run\winmakase'; New-Item -ItemType Directory -Force $env:WINMAKASE_HOME | Out-Null
[Desk]::SetCursorPos((Width) - 2, (Height) - 2) | Out-Null
function Start-Watched([string]$Name, $Apps) {
  foreach ($a in $Apps) { Tell $a 'trace on' }; $handles = [long[]]@($Apps | ForEach-Object { $_.Handle }); $script:from = @($Apps | ForEach-Object { Spot $_ }); $words = Words; Start-Process $hypr @words -WindowStyle Hidden
  $r = [Timing]::Still($handles, 12000); Prove-Hypr; Note "${Name}: the first window moves or goes, and the last one, ms from the start of the program" ('{0:0} and {1:0}' -f $r[0], $r[1]) | Out-Host; Shot ($Name -replace '\W+', '-'); Traces $Apps
}
$a = @(foreach ($n in 1..3) { Open-App "a$n" "at=$(100 + 60 * $n),$(80 + 50 * $n),800,600" }); $b = @(foreach ($n in 1..2) { Open-App "b$n" "at=$(300 + 60 * $n),$(280 + 50 * $n),800,600" }); $five = $a + $b
$agents = @(foreach ($n in 1..50) { Open-App "s$n" "at=$(20 * ($n % 20)),$(12 * $n),900,500" -Agent }); Start-Sleep 2
$at = @{}; foreach ($x in $agents) { $w = [Desk]::Describe([IntPtr]$x.Handle); $at[$x.Name] = "$($w.W)x$($w.H)" }

$t = @(Start-Watched 'start with 55 windows' ($five + $agents)); $mine = @($t | Select-Object -First 5); $theirs = @($t | Select-Object -Skip 5)
$home1 = @(Hyprctl clients | ForEach-Object { $_ }); $away = @($home1 | Where-Object { $_.workspace.name -eq 'special:agent' })
Check "the agents' windows are on special:agent and the others on 1" ($away.Count -eq 50 -and @($away | Where-Object { $_.title -notmatch '^noren-try s\d+$' }).Count -eq 0 -and @($home1 | Where-Object { $_.workspace.name -eq '1' }).Count -eq 5) "$($away.Count) of $($home1.Count)"
$strays = @(Strays $five $from[0..4] $mine); Check 'no ordinary window is moved more than once, and each ends in a place of its own' ($strays.Count -eq 0) "$($strays -join '; ') $(($mine | ForEach-Object { "$($_.Name) $($_.Moves) of $($_.Calls)" }) -join ', ')"
$other = @($agents | Where-Object { $w = [Desk]::Describe([IntPtr]$_.Handle); $at[$_.Name] -ne "$($w.W)x$($w.H)" }).Count
# A few of them stick out at the bottom, and those are moved up in the same call that puts them out of sight.
Check "an agent's window is put out of sight with one call, and keeps its size" ((Most $theirs 'Calls') -eq 1 -and $other -eq 0) "at most $(Most $theirs 'Calls') calls each, $(@($theirs | Where-Object { $_.Moves }).Count) of $($theirs.Count) were moved as well, $other have another size"
$t | ForEach-Object { "$($_.Name) $($_.Line)" } | Set-Content "$Out\start-55.txt"

$logs = @(Get-ChildItem C:\t\home\.local\state\winmakase\logs\hypr-*.log)
function All-At-Once { @($logs | Get-Content | Where-Object { $_ -match 'noren-place .*calls=55\b' } | ForEach-Object { [int][regex]::Match($_, ' us=(\d+)').Groups[1].Value / 1000 }) }
Until 5 { (All-At-Once).Count } | Out-Null; $all = @(All-At-Once)
Check 'placing all 55 at the start is quick' ($all.Count -eq 1 -and $all[0] -lt 100) "$(($all | ForEach-Object { '{0:0}' -f $_ }) -join ', ') ms, limit 100"
$logs | Copy-Item -Destination $Out; Copy-Item C:\t\run\hypr\rig\hyprland.log $Out; Close-Apps ($five + $agents)
