# Two builds of the stand-in with Noren in it, in turns over the same 55 windows: which one switches faster, on a PC whose own speed
# changes. The builds are C:\t\tiler-ab\a and b (BUILDS.txt there says which). Beside each block of 30 switches a yardstick is timed.
. C:\t\tiler\behind.ps1
. C:\t\hypr\tools.ps1; . $asNoren
$ab = 'C:\t\tiler-ab'
. C:\t\tiler-ab\timing.ps1
. C:\t\tiler-ab\apps.ps1
$env:WINMAKASE_PROFILE = '1'; $env:WINMAKASE_HYPR_TRACE = ''; $env:WINMAKASE_HOME = 'C:\t\run\winmakase'; New-Item -ItemType Directory -Force $env:WINMAKASE_HOME | Out-Null
Note 'the builds' "$((Get-Content $ab\BUILDS.txt) -join '; '). a $((Get-FileHash $ab\a\winmakase-hypr.exe).Hash.Substring(0, 12)), b $((Get-FileHash $ab\b\winmakase-hypr.exe).Hash.Substring(0, 12))"
[Desk]::SetCursorPos((Width) - 2, (Height) - 2) | Out-Null
$a = @(foreach ($n in 1..3) { Open-App "a$n" "at=$(100 + 60 * $n),$(80 + 50 * $n),800,600" }); $b = @(foreach ($n in 1..2) { Open-App "b$n" "at=$(300 + 60 * $n),$(280 + 50 * $n),800,600" })
$agents = @(foreach ($n in 1..50) { Open-App "s$n" "at=$(20 * ($n % 20)),$(12 * $n),900,500" -Agent }); Start-Sleep 2
$come, $leave = [long[]]@($a | ForEach-Object { $_.Handle }), [long[]]@($b | ForEach-Object { $_.Handle })
$rows = @(); $bad = 0; $log = { @(Get-ChildItem C:\t\home\.local\state\winmakase\logs\hypr-*.log | Get-Content) }
foreach ($build in 'a', 'b', 'a', 'b', 'a', 'b') {
  $script:hypr = "$ab\$build\winmakase-hypr.exe"; $lines = (& $log).Count; Start-Hypr; Until 20 { @(Hyprctl clients | ForEach-Object { $_ } | Where-Object { $_.workspace.name -eq 'special:agent' }).Count -eq 50 } | Out-Null; Start-Sleep 2
  foreach ($x in $b) { Sent $x '2' }; Start-Sleep 1; Go 2; $sticks = @([Yardstick]::Measure()); $all = @()
  foreach ($i in 1..30) { $x, $y = if ($i % 2) { $come, $leave } else { $leave, $come }; $r = [Timing]::Switch($(if ($i % 2) { 49 } else { 50 }), $x, $y, 400); if ($r[3] -ne $x.Count -or $r[4] -ne $y.Count) { $bad++ }; $all += , $r; Start-Sleep -Milliseconds 150 }
  $sticks += [Yardstick]::Measure(); Hypr-Do 'hl.dsp.exit()'; Until 8 { -not (Get-Process winmakase-hypr -ErrorAction SilentlyContinue) } | Out-Null; Start-Sleep 1
  $new = @(& $log | Select-Object -Skip $lines); $us = { param($What, $Field) Middle @($new | Where-Object { $_ -match $What } | ForEach-Object { $m = [regex]::Match($_, " $Field=(\d+)"); if ($m.Success) { [int]$m.Groups[1].Value } }) }
  $row = [pscustomobject]@{ Build = $build; Stick = ($sticks | Measure-Object -Average).Average; Even = (Comparable $sticks); Placed = (Middle @($all | ForEach-Object { $_[0] })); Front = (Middle @($all | ForEach-Object { $_[2] })); Free = (Middle @($all | ForEach-Object { $_[7] - $_[2] })); Calls = (& $us 'noren-place .*cause=k.*calls=5\b' 'us'); Focus = (& $us 'noren-focus .*cause=k' 'call_us'); Start = (& $us 'noren-place .*calls=55\b' 'us') }
  $rows += $row; Note "build $build" ('key to the last window in place {0:0.0} ms, to the new one in front {1:0.0}, and the keys let go {6:0.0} after that; the five calls {2} us, the focus call {3} us, all 55 at the start {4} us; {5}' -f $row.Placed, $row.Front, $row.Calls, $row.Focus, $row.Start, $row.Even, $row.Free)
}
$rows | ConvertTo-Csv -NoTypeInformation | Set-Content "$Out\builds.csv"
Check 'every switch ends with the right windows on screen' ($bad -eq 0) "$bad of 180 wrong"
Note 'all six blocks' (Comparable @($rows | ForEach-Object { $_.Stick }))
# In pieces of the yardstick, so that a slower minute of the PC counts for less.
foreach ($build in 'a', 'b') { $of = @($rows | Where-Object { $_.Build -eq $build }); Note "build $build, the middle one of three" ('in place {0:0.0} ms, {1:0.00} yardsticks; the five calls {2:0.00} yardsticks' -f (Middle @($of | ForEach-Object { $_.Placed })), (Middle @($of | ForEach-Object { $_.Placed / $_.Stick })), (Middle @($of | ForEach-Object { $_.Calls / 1000 / $_.Stick }))) }
Get-ChildItem C:\t\home\.local\state\winmakase\logs\hypr-*.log | Copy-Item -Destination $Out; Close-Apps ($a + $b + $agents)
