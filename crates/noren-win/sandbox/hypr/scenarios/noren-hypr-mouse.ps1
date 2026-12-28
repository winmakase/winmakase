# What a focus change costs that the mouse brings under the stand-in with Noren in it, as no chord is behind it: how often Windows refuses
# the plain call, and how long the way with our own key then takes. The stand-in has a keyboard hook itself; then with that of another
# program besides, which hears each key first and passes it on, and with one that is slow to. noren-focus has the same for Noren alone.
. C:\t\tiler\behind.ps1
. C:\t\hypr\tools.ps1; . $asNoren
. C:\t\tiler\apps.ps1
$env:WINMAKASE_PROFILE = '1'; Start-Hypr
$apps = @(foreach ($n in 'a', 'b') { Open-App $n }); Until 5 { @(Hyprctl clients | ForEach-Object { $_ }).Count -eq 2 } | Out-Null; Start-Sleep 1
$to = @(Place 'noren-try b'; Place 'noren-try a'); $script:read = 0; $script:never = 0
# What the profile log has gained, a moment after the last of it.
function News { Start-Sleep 2; $l = @(Get-ChildItem C:\t\home\.local\state\winmakase\logs\hypr-*.log | Sort-Object Name | Get-Content | Where-Object { $_ -match ' noren-focus ' }); $new = @($l | Select-Object -Skip $script:read); $script:read = $l.Count; $new }
function Stats($Lines, [string]$Field) {
  $s = @($Lines | ForEach-Object { if ($_ -match "\b$Field=(\d+)") { [int]$Matches[1] / 1000 } } | Sort-Object); if (-not $s) { return 'none' }
  'p50 {0:0.0}, p95 {1:0.0}, max {2:0.0}' -f $s[[int][math]::Ceiling(0.5 * $s.Count) - 1], $s[[int][math]::Ceiling(0.95 * $s.Count) - 1], $s[-1]
}
# Not in $w: the rig's Until has a stopwatch of that name, which is the one its block would see.
foreach ($other in -1, 0, 15) {
  $hook = $null; $who = switch ($other) { -1 { 'only the stand-in hears the keys' } 0 { 'another program hears each key first' } default { "one that takes $other ms for each" } }
  if ($other -ge 0) {
    $i = New-Object Diagnostics.ProcessStartInfo 'C:\t\tiler\keys.exe', "hook $other"; $i.UseShellExecute = $false; $i.CreateNoWindow = $true; $i.RedirectStandardInput = $true; $i.RedirectStandardOutput = $true; $i.WorkingDirectory = 'C:\Windows'
    $hook = [Diagnostics.Process]::Start($i); if ($hook.StandardOutput.ReadLine() -ne 'ok') { throw 'no second keyboard hook' }
  }
  foreach ($before in 'nothing', 'a key', 'a click') {
    News | Out-Null
    foreach ($i in 0..39) {
      $goal = $to[$i % 2]; switch ($before) { 'a key' { [Hyp]::Key(74, $true); [Hyp]::Key(74, $false) } 'a click' { [Desk]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [Desk]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero) } }; Start-Sleep -Milliseconds 80
      [Desk]::SetCursorPos($goal.X + [int]($goal.W / 2), $goal.Y + [int]($goal.H / 2)) | Out-Null; [Desk]::mouse_event(1, 3, 3, 0, [UIntPtr]::Zero)
      if ((Until 1 { [long][Desk]::GetForegroundWindow() -eq [long]$goal.Handle }) -lt 0) { $script:never++ }; Start-Sleep -Milliseconds 60
    }
    $f = @(News); $k = @($f | Where-Object { $_ -notmatch ' key=no\b' }); $n = @($f | Where-Object { $_ -match ' key=no\b' })
    Note "$who, after $($before)" ("our key needed $($k.Count) of $($f.Count) times; the plain call, ms: $(Stats $f 'call_us'); there without the key, ms: $(Stats $n 'us'); " +
      "with it: $(Stats $k 'us'), of which the key was on its way $(Stats $k 'key_us') and the second call took $(Stats $k 'again_us')")
  }
  if ($hook) { $hook.StandardInput.Close(); if (-not $hook.WaitForExit(5000)) { $hook.Kill() } }
}
Check 'the mouse always brings the focus' ($script:never -eq 0) "$($script:never) of 360 times it did not"
Copy-Item C:\t\home\.local\state\winmakase\logs\hypr-*.log $Out; Hypr-Do 'hl.dsp.exit()'; Until 8 { -not (Get-Process winmakase-hypr -ErrorAction SilentlyContinue) } | Out-Null; Close-Apps $apps
