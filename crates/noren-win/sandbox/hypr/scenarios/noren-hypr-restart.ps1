# The stand-in's hypr-restart with Noren in it, by scripts of our own (refuse.ps1): an app with unsaved work refuses a restart. The
# stand-in asks Windows to end it after the programs, so it should not have been asked by then: every window has to be where it was.
. C:\t\tiler\behind.ps1
. C:\t\hypr\tools.ps1; . $asNoren
. C:\t\tiler\apps.ps1
. C:\t\tiler\refuse.ps1
Open-All '280'; $was = Desk-Now; $homes = Homes; $id = (Get-Process winmakase-hypr).Id; foreach ($a in $apps) { Tell $a 'trace on' }
$ended = Refused; $now = Desk-Now; $t = @(Traces $apps)
Check 'the stand-in is still there' ($ended.Count -eq 0 -and (Get-Process -Id $id -ErrorAction SilentlyContinue)) "process $id; $($ended -join '; ')"
Check 'every window is where it was' ($now -eq $was -and (Homes) -eq $homes) "before: $was; now: $now; $(Homes)"
Note 'what was asked of them meanwhile' (($t | ForEach-Object { "$($_.Name) $($_.Calls) calls, $($_.Moves) moves" }) -join ', ')
# Over the pipe, as no key arrives here any more.
$ok = @(foreach ($n in 2, 3, 1) { Hypr-Do "hl.dsp.focus({ workspace = $n })"; $ms = Until 5 { $up = @($apps | Where-Object { -not (Covered $_.Handle) } | ForEach-Object Name); "$up" -eq "k$(2 * $n - 1) k$(2 * $n)" }; "$n after $ms ms: $up" })
Check 'workspaces still switch' (($ok -join ' ') -notmatch 'after -1') ($ok -join '; ')
Copy-Item C:\t\run\hypr\rig\hyprland.log $Out; Stop-Process -Name no -Force; Hypr-Do 'hl.dsp.exit()'; Until 8 { -not (Get-Process winmakase-hypr -ErrorAction SilentlyContinue) } | Out-Null; Close-Apps $apps
