# A window that its own program moves along with the mouse, and one that a program makes for the mouse to carry, as when a tab is torn off. Windows
# knows of neither, only of the moving it does itself. While the button is down such a window is the user's, and when it goes up it gets its tile.
# With C:\t\tiler-hand there, first with the build from before this was so, for comparison. The checks are always made with the packed one.
$builds = @(if (Test-Path C:\t\tiler-hand\before) { 'before' }; 'packed')
. C:\t\tiler\behind.ps1
. C:\t\hypr\tools.ps1; . $asNoren
. C:\t\tiler\apps.ps1
$log = 'C:\t\run\hypr\rig\hyprland.log'
function Odd-Lines { @(Select-String -Path $log -Pattern 'what=(let-go|not-moved|moved-by-itself)' -ErrorAction SilentlyContinue | ForEach-Object { $_.Line -replace '^.*?what=', '' }) }
function At([long]$Handle) { [Desk]::Describe([IntPtr]$Handle) }
# Presses in the middle of this window, takes the mouse 400 pixels to the right in 2 s and holds it still for 1.5 s. How far the window was from where the
# mouse had it at any moment, and what was said of it, all with the button down.
function Carry($App) {
  $w = At $App.Handle; $x = $w.X + [int]($w.W / 2); $y = $w.Y + [int]($w.H / 2); [Desk]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 300
  $said = (Odd-Lines).Count; [Desk]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); $h = [long](Hear $App 'CARRIES').Split(' ')[1]; Start-Sleep -Milliseconds 100; $o = At $h; $off = 0; $moves = 0
  for ($n = 1; $n -le 40; $n++) { [Desk]::SetCursorPos($x + 10 * $n, $y + 2 * $n) | Out-Null; Start-Sleep -Milliseconds 45; $a = At $h; $d = [math]::Abs($a.X - $o.X - 10 * $n) + [math]::Abs($a.Y - $o.Y - 2 * $n); if ($d -gt 3) { $moves++; $off = [math]::Max($off, $d) } }
  Start-Sleep -Milliseconds 1500; $a = At $h; $end = [math]::Abs($a.X - $o.X - 400) + [math]::Abs($a.Y - $o.Y - 80); $odd = (Odd-Lines).Count - $said; Shot "held-$build-$($App.Name)"
  [Desk]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); $null = Hear $App 'LET GO'
  [pscustomobject]@{ Handle = $h; Off = $moves; Far = $off; End = $end; Odd = $odd; Size = "$($a.W)x$($a.H)" }
}
function Told($Carried) { "away from the mouse at $($Carried.Off) of 40 steps, by up to $($Carried.Far) pixels, and by $($Carried.End) when it was held still; $($Carried.Odd) odd lines meanwhile" }
# Every client is a tile, and no two lie over each other.
function All-Tiles([int]$Many) {
  $c = @(Hyprctl clients | ForEach-Object { $_ }); if ($c.Count -ne $Many -or @($c | Where-Object floating).Count) { return $false }
  for ($n = 0; $n -lt $Many; $n++) { for ($m = 0; $m -lt $n; $m++) { if ([math]::Min($c[$n].at[0] + $c[$n].size[0], $c[$m].at[0] + $c[$m].size[0]) -gt [math]::Max($c[$n].at[0], $c[$m].at[0]) -and [math]::Min($c[$n].at[1] + $c[$n].size[1], $c[$m].at[1] + $c[$m].size[1]) -gt [math]::Max($c[$n].at[1], $c[$m].at[1])) { return $false } } }
  $true
}
function Tiles { (Hyprctl clients | ForEach-Object { $_ } | ForEach-Object { "$($_.at -join ',') $($_.size -join 'x')$(if ($_.floating) { ' floating' })" }) -join '; ' }
foreach ($build in $builds) {
  $now = $build -eq 'packed'; $script:hypr = if ($now) { 'C:\t\tiler\winmakase-hypr.exe' } else { "C:\t\tiler-hand\$build\winmakase-hypr.exe" }
  $apps = @(Open-App 'left' 'at=100,100,700,500 carries'; Open-App 'right' 'at=900,100,700,500 tears'); Start-Hypr; Until 10 { All-Tiles 2 } | Out-Null; Start-Sleep 1; $home1 = Spot $apps[0]
  $c = Carry $apps[0]; $ms = Until 5 { (Spot $apps[0]) -eq $home1 -and (All-Tiles 2) }; $a = "$(Told $c)"; $b = "$home1 before, $(Spot $apps[0]) after $ms ms"
  $t = Carry $apps[1]; $tiled = Until 5 { All-Tiles 3 }; Start-Sleep 1; $d = "$(Told $t); $($t.Size) in the hand"; $e = "after $tiled ms: $(Tiles)"; $odd = @(Odd-Lines); Shot "after-$build"
  if ($now) {
    Check 'a tile the mouse carries stays in the hand' ($c.Off -eq 0 -and $c.End -le 3 -and $c.Odd -eq 0) $a; Check 'and is in its tile again when the button goes up' ($ms -ge 0) $b
    Check 'so does a window made for the mouse to carry' ($t.Off -eq 0 -and $t.End -le 3 -and $t.Odd -eq 0) $d; Check 'and it becomes a tile when the button goes up' ($tiled -ge 0) $e; Check 'nothing odd is said of either' ($odd.Count -eq 0) ($odd -join '; ')
  } else { Note 'before, a tile the mouse carries' "$a; $b"; Note 'before, a window made for the mouse' "$d; $e"; Note 'before, the odd lines' "$($odd.Count): $($odd -join '; ')" }
  Copy-Item $log "$Out\$build.log"; Close-Apps $apps; Hypr-Do 'hl.dsp.exit()'; Until 8 { -not (Get-Process winmakase-hypr -ErrorAction SilentlyContinue) } | Out-Null; Start-Sleep 1
}
