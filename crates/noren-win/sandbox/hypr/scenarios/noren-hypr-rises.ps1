# Always on top. Some programs bring their window up by turning that on and off again at once. A look that falls between the two would take a hidden window off
# its workspace, and the next one would put it on the workspace that is shown. Noren waited 100 ms for the second half. Now it asks the window for an answer,
# which it gives when it is through with what it is doing. So a window here is as long about it as it likes, twice the old wait. One that really turns it on
# is left alone as soon as it answers, and one that opens like that is so from the start. The windows are noren-try's of the same commit.
. C:\t\tiler\behind.ps1
. C:\t\hypr\tools.ps1; . $asNoren
. C:\t\tiler\apps.ps1
$env:WINMAKASE_PROFILE = '1'; $env:WINMAKASE_HYPR_TRACE = ''; $apps = @()
function Client-Of($App) { Hyprctl clients | ForEach-Object { $_ } | Where-Object { [Convert]::ToInt64($_.address, 16) -eq $App.Handle } }
function Where-Is($App) { $c = Client-Of $App; "workspace $($c.workspace.name), pinned $($c.pinned), at $($c.at -join ',') $($c.size -join 'x')" }
try {
  Start-Hypr | Out-Host; $a = Open-App 'shown'; $apps += $a; $h = Open-App 'hidden'; $apps += $h; Until 5 { @(Hyprctl clients | ForEach-Object { $_ }).Count -eq 2 } | Out-Null
  Sent $h '2'; $there = Until 5 { (Client-Of $h).workspace.name -eq '2' }; Start-Sleep 1; $hid = Where-Is $h; $was = Where-Is $a; Check 'set-up: one is shown and one is on workspace 2' ($there -ge 0) "$was; $hid"
  foreach ($long in 0, 30, 200) {
    $wrong = @(); foreach ($i in 1..8) { Tell $h "flip $long"; Start-Sleep -Milliseconds 400; $now = Where-Is $h; if ($now -ne $hid) { $wrong += "time $($i): $now" }; $top = [Desk]::Describe([IntPtr]$h.Handle); if ($top.Topmost) { $wrong += "time $($i): still on top" } }
    Check "a hidden window that is on top for $long ms stays on its workspace" (-not $wrong) "$hid; $($wrong -join '; ')"
    $p = [Desk]::Visible() | Where-Object { $_.Handle -in $a.Handle, $h.Handle } | Select-Object -First 1; Check "and is under the shown one again after $long ms" ($p.Handle -eq $a.Handle) "first from the top: $($p.Title)"
  }
  Check 'the shown one has not moved for it' ((Where-Is $a) -eq $was) (Where-Is $a)
  Tell $h 'topmost on'; $ms = Until 5 { (Client-Of $h).pinned }; Check 'a hidden one that turns it on for good is on every workspace, and soon' ($ms -ge 0 -and $ms -lt 100) "after $ms ms; $(Where-Is $h)"
  Tell $h 'topmost off'; $ms = Until 5 { -not (Client-Of $h).pinned }; Check 'and a tile again when it turns it off' ($ms -ge 0) "after $ms ms; $(Where-Is $h)"
  $t = Open-App 'opens' 'topmost at=300,300,400,300'; $apps += $t; $ms = Until 5 { (Client-Of $t).pinned }; Check 'one that opens on top is so from the start' ($ms -ge 0) "after $ms ms; $(Where-Is $t)"
} finally { Copy-Item C:\t\run\hypr\rig\hyprland.log, C:\t\home\.local\state\winmakase\logs\hypr-*.log $Out -ErrorAction SilentlyContinue; Close-Apps $apps }
