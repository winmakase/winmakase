# The ledger, part six: where Omarchy's logo shows, when the shell starts, restarts and stops and when the session ends.
# Not in the gate, as the whole walk takes an evening. The rig's builder runs it once on kit seven; then it is a test of the keyboard's owner, or it goes.
. C:\kit\rig\ledger.ps1
Check-Omarchy 'before'
Open-Ledger; & C:\t\cmds\omarchy-theme-set.exe tokyo-night 2>&1 | Out-Null; Plain-Wallpaper; Start-Hypr
if (Test-Path C:\t\cmds\winmakase-omarchy.exe) { & C:\t\cmds\winmakase-omarchy.exe build-menu 2>&1 | Out-Null }
# Pictures of the whole screen, half size, about ten a second, until the condition holds or time is up.
function Film([double]$Seconds, [scriptblock]$Over = { $false }) {
  $w = [Diagnostics.Stopwatch]::StartNew(); $s = New-Object Drawing.Bitmap (Width), (Height); $g = [Drawing.Graphics]::FromImage($s); $end = $Seconds
  while ($w.Elapsed.TotalSeconds -lt $end) {
    $at = [int]$w.ElapsedMilliseconds; try { $g.CopyFromScreen(0, 0, 0, 0, $s.Size); [pscustomobject]@{ ms = $at; picture = New-Object Drawing.Bitmap $s, ([int]($s.Width / 2)), ([int]($s.Height / 2)) } } catch { }
    if ($end -eq $Seconds -and (& $Over)) { $end = [math]::Min($Seconds, $w.Elapsed.TotalSeconds + 1) }; Start-Sleep -Milliseconds 40
  }
  $g.Dispose(); $s.Dispose()
}
# A cover with something in the middle: one dark colour in all four corners, and pixels of another in the centre.
function Has-Logo($Picture) {
  $x = $Picture.Width; $y = $Picture.Height; $c = @($Picture.GetPixel(4, 4), $Picture.GetPixel($x - 5, 4), $Picture.GetPixel(4, $y - 5), $Picture.GetPixel($x - 5, $y - 5))
  foreach ($p in $c) { if ([math]::Abs($p.R - $c[0].R) + [math]::Abs($p.G - $c[0].G) + [math]::Abs($p.B - $c[0].B) -gt 12 -or $p.R + $p.G + $p.B -gt 200) { return $false } }
  $n = 0; for ($i = [int]($x * 0.3); $i -lt $x * 0.7; $i += 4) { for ($j = [int]($y * 0.3); $j -lt $y * 0.7; $j += 4) { $p = $Picture.GetPixel($i, $j); if ([math]::Abs($p.R - $c[0].R) + [math]::Abs($p.G - $c[0].G) + [math]::Abs($p.B - $c[0].B) -gt 60) { $n++ } } }; $n -gt 20
}
function Judge-Film([string]$Name, [string]$Action, $Frames, [string]$Extra = '') {
  $f = @($Frames); $with = @($f | Where-Object { Has-Logo $_.picture }); $shot = ("logo $Name" -replace '[^\w]+', '-').ToLower()
  $keep = if ($with) { $with[[int][math]::Floor($with.Count / 2)] } elseif ($f) { $f[[int][math]::Floor($f.Count / 3)] }; if ($keep) { $keep.picture.Save("$Out\$shot.png") }
  # A strip of frames, for whoever wants to see how it goes.
  $some = @(0..11 | ForEach-Object { [int]($_ * ($f.Count - 1) / 11) } | Select-Object -Unique); $sheet = New-Object Drawing.Bitmap 1280, 540; $g = [Drawing.Graphics]::FromImage($sheet); $font = New-Object Drawing.Font 'Consolas', 9; $n = 0
  foreach ($k in $some) { $g.DrawImage($f[$k].picture, ($n % 4) * 320, [math]::Floor($n / 4) * 180, 318, 177); $g.DrawString("$($f[$k].ms) ms", $font, [Drawing.Brushes]::Yellow, ($n % 4) * 320 + 4, [math]::Floor($n / 4) * 180 + 2); $n++ }; $g.Dispose(); $sheet.Save("$Out\$shot-film.png"); $sheet.Dispose()
  Record "logo, $Name" $Action $(if ($with) { 'works' } else { 'not there' }) "$(if ($with) { "it shows from $($with[0].ms) to $($with[-1].ms) ms" } else { 'the logo does not show' }), in $($f.Count) pictures over $(if ($f) { $f[-1].ms }) ms$(if ($Extra) { ". $Extra" })" @{ shot = $shot }
  foreach ($p in $f) { $p.picture.Dispose() }
}
function Begin-Shell { $script:shell = Start-Process C:\t\qs\bin\quickshell.exe -ArgumentList '--no-color -n -p /t/omarchy/shell' -PassThru -NoNewWindow -RedirectStandardOutput "$Out\shell.txt" -RedirectStandardError "$Out\shell.err.txt"; $null = [Desk]::Keep($script:shell) }
$shown = { Select-String -Path "$Out\shell.txt" -Pattern 'startup-reveal-done' -Quiet -ErrorAction SilentlyContinue }
function Quit-Shell { & C:\t\qs\bin\qs.exe --no-color kill -p /t/omarchy/shell --any-display 2>&1 | Out-Null }

$env:OMARCHY_SESSION_ID = 'first'; Begin-Shell; Judge-Film 'when the shell starts as the trial starts it' 'OMARCHY_STARTUP_NO_INTRO=1' (Film 25 $shown)
$null = Until 20 { (Ipc shell ping) -match 'ok|pong' }; Start-Sleep 4; Shot 'desktop'
$w = [Diagnostics.Stopwatch]::StartNew(); Quit-Shell; $f = @(Film 10 { $shell.HasExited }); Judge-Film 'when the shell is asked to quit' 'qs kill' $f "The shell $(if ($shell.HasExited) { "ended, code $($shell.ExitCode)" } else { 'was still running after 10 s' })"
if (-not $shell.HasExited) { Stop-Process -Id $shell.Id -Force; Start-Sleep 1 }
Copy-Item "$Out\shell.txt" "$Out\shell-first.txt"

Remove-Item env:OMARCHY_STARTUP_NO_INTRO; $env:OMARCHY_SESSION_ID = 'second'; Begin-Shell; Judge-Film 'when the shell starts with the intro allowed' 'without OMARCHY_STARTUP_NO_INTRO' (Film 25 $shown); $env:OMARCHY_STARTUP_NO_INTRO = '1'
$null = Until 20 { (Ipc shell ping) -match 'ok|pong' }; Start-Sleep 4
$null = Ipc shell showShutdownCover; $f = @(Film 3); $null = Ipc shell hideShutdownCover; Judge-Film 'before a shutdown, restart or logout' 'shell showShutdownCover, which omarchy-system asks for' $f
# This one has to start something for real, so it doesn't get to see that nothing should.
Start-Sleep 1; $old = $shell.Id; Remove-Item env:WINMAKASE_OMARCHY_DRY_RUN; Start-Process C:\t\cmds\omarchy-restart-shell.exe -WindowStyle Hidden
$f = @(Film 25 { $p = Get-Process quickshell -ErrorAction SilentlyContinue | Where-Object { $_.Id -ne $old }; $p -and (Ipc shell ping) -match 'ok|pong' }); $new = Get-Process quickshell -ErrorAction SilentlyContinue | Where-Object { $_.Id -ne $old } | Select-Object -First 1
Judge-Film 'when the shell is restarted' 'omarchy-restart-shell' $f $(if ($new) { 'A new shell runs' } else { 'No new shell runs' })
Get-Process quickshell -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1
# The small program Omarchy starts ahead of the shell at sign-in. Nothing here starts it by itself.
$env:OMARCHY_SESSION_ID = 'third'; $p = Start-Process C:\t\qs\bin\quickshell.exe -ArgumentList '--no-color -n -p /t/omarchy/shell/startup-cover.qml' -PassThru -NoNewWindow -RedirectStandardOutput "$Out\cover.txt" -RedirectStandardError "$Out\cover.err.txt"; $null = [Desk]::Keep($p)
Judge-Film 'the start-up cover by itself' 'startup-cover.qml, which nothing here starts' (Film 13 { $p.HasExited }) "It $(if ($p.HasExited) { "ended by itself, code $($p.ExitCode)" } else { 'was still there after 13 s' })"; if (-not $p.HasExited) { $p.Kill() }
Check 'the walk got to its end' ($items.Count -eq 6) "$($items.Count) things"
Check-Omarchy 'after'
