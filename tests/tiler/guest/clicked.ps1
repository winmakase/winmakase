# The first click on a window that has never been in front: agents open windows in the background all day. Does Noren know by then who is in
# front, and does the key that closes "the active window" close that one? noren-hypr-clicked says how a window is opened, whom Noren has in
# front, and how the key is pressed.
#
# Windows tells nobody when the window that comes to the front is the active one of its own thread already. So there are three kinds:
# "quiet" opens and does nothing else, "focuses" sets the focus inside itself, and "calls" is an ordinary one that asks for the front,
# which Windows refuses a program that nobody uses. Each opens above a tile, so that the click changes nobody's place in the order.
# Somebody else's little window is in front meanwhile, as a menu would be, or Noren would give the new one the focus at once. $Quick is the same key as numbers, for clicked.exe to press by itself.
#
# The key comes in two ways: when Noren has the window in front, for the kinds in $Waits, and as soon as Windows has it, for those in $Hurries. Noren hears of such a click
# only some milliseconds later, as Windows tells of it late or not at all, and the key is about the window that was clicked all the same. The signed kit ten closed nothing
# with the second, 36 times of 36 (noren-hypr-clicked-1226-015756). In both real reds all kinds went red together, so not every kind is asked in every way.
#
# Not every machine refuses: the one on lane1 gave all 36 of them the front (noren-hypr-clicked-1225-222738), and then the click is no first one.
# So the front is locked while they open. Windows lets the same programs lock it that it would give it to, and a click lifts that again. On lane1's virtual machine
# that is no help either (noren-hypr-clicked-1225-231138), so the gate has it on the two Sandboxes only.
Add-Type 'using System; using System.Runtime.InteropServices; public static class Lock1 { [DllImport("user32")] public static extern bool LockSetForegroundWindow(uint c); [DllImport("user32")] static extern bool SystemParametersInfoW(uint a, uint p, out uint v, uint f); public static uint Wait() { uint v; SystemParametersInfoW(0x2000, 0, out v, 0); return v; } }'
function First-Clicks([string]$Who, [string[]]$Waits, [string[]]$Hurries, [int]$Rounds, [scriptblock]$Open, [scriptblock]$Whom, [scriptblock]$Key, [scriptblock]$Settled, [string]$Quick) {
  $i = New-Object Diagnostics.ProcessStartInfo 'C:\t\tiler\clicked.exe'; $i.UseShellExecute = $false; $i.CreateNoWindow = $true; $i.RedirectStandardInput = $true; $i.RedirectStandardOutput = $true; $i.WorkingDirectory = 'C:\Windows'
  $mouse = [Diagnostics.Process]::Start($i); $say = { param($Line) $mouse.StandardInput.WriteLine($Line); $r = $mouse.StandardOutput.ReadLineAsync(); if (-not $r.Wait(5000)) { throw "the mouse gives no answer to $Line" }; $r.Result }
  if ($mouse.StandardOutput.ReadLine() -ne 'ok') { throw 'no mouse' }; $n = 0
  $there = { param($H) [bool]([Desk]::Visible() | Where-Object { $_.Handle -eq $H }) }
  $mid = { param($V) $s = @($V | Sort-Object); if (-not $s) { 'none' } else { 'p50 {0:0.0}, max {1:0.0}' -f $s[[int][math]::Floor(($s.Count - 1) / 2)], $s[-1] } }
  $begin = { $script:know = @(); $script:came = @(); $script:events = @{}; $script:right = 0; $script:wrong = @(); $script:unheard = 0; $script:before = 0; $script:already = 0; $script:deaf = 0; $script:tried = 0 }
  # Presses, and waits until the stand-in is through with the key. By then it has asked the window that it closes, or it has said that it closed nothing.
  $log = 'C:\t\run\hypr\rig\hyprland.log'; $presses = { param([scriptblock]$How) if ((Once $How 'key SUPER+W took' 3 -In $log) -lt 0) { $script:unheard++ } }
  # The click, what came of it, and the key.
  $turn = { param([long]$It, [long]$Base)
    $script:tried++; $p = [Desk]::Describe([IntPtr]$It); if ((& $Whom) -eq $It) { $script:already++ }
    $mouse.StandardInput.WriteLine("click $($p.X + 60) $($p.Y + $p.H - 60) $It"); $since = [Diagnostics.Stopwatch]::StartNew(); $ms = -1
    while ($since.ElapsedMilliseconds -lt 600) { if ((& $Whom) -eq $It) { $ms = $since.Elapsed.TotalMilliseconds; break } }
    $r = $mouse.StandardOutput.ReadLineAsync(); if (-not $r.Wait(5000)) { throw 'the mouse gives no answer to a click' }; $words = $r.Result.Split(' ')
    if ($words[1] -ne 'ever=0') { $script:before++ }; $f = [double]$words[3].Substring(6); if ($f -ge 0) { $script:came += $f }; if ($ms -lt 0) { $script:deaf++ } else { $script:know += $ms }
    foreach ($e in $words | Select-Object -Skip 4 | Where-Object { $_ }) { $k, $v = $e -split '='; if (-not $script:events[$k]) { $script:events[$k] = @() }; $script:events[$k] += [double]$v }
    & $presses $Key; & $judge $It $Base
  }
  # As that, for somebody who does not wait: the key comes as soon as Windows has the window in front, which is before the window has done
  # anything about the click, and before anybody was told.
  $hasty = { param([long]$It, [long]$Base)
    $script:tried++; $p = [Desk]::Describe([IntPtr]$It); & $presses { if ((& $say ("quick $($p.X + 60) $($p.Y + $p.H - 60) $It $Quick")) -ne 'ok') { throw 'the click did not bring the window to the front' } }
    & $judge $It $Base
  }
  $judge = { param([long]$It, [long]$Base)
    # Nothing goes any more once the stand-in has said so, in the line above the key's.
    $lines = @(Get-Content $log -Tail 40); $none = $false; for ($n = 1; $n -lt $lines.Count; $n++) { if ($lines[$n] -like '*key SUPER+W took*') { $none = $lines[$n - 1] -like '*nothing was*' } }
    Until $(if ($none) { 0.3 } else { 2 }) { -not (& $there $It) -or -not (& $there $Base) } | Out-Null; $stays = & $there $It; $kept = & $there $Base
    if (-not $stays -and $kept) { $script:right++ } else { $script:wrong += "$($script:tried): it is $(if ($stays) { 'still there' } else { 'gone' }), the one before $(if ($kept) { 'still there' } else { 'gone' })" }
    if (& $there $It) { & $say "close $It" | Out-Null }; & $Settled
  }
  $tell = { param([string]$What)
    $t = $script:tried; $e = $script:events
    Note "$Who, $($What): what Windows tells" "$(if ($e['foreground:it']) { "the foreground event $($e['foreground:it'].Count)" } else { 'NO foreground event, 0' }) of $t; $(@($e.Keys | Sort-Object | ForEach-Object { "$_ $($e[$_].Count) ($(& $mid $e[$_]) ms)" }) -join ', ')"
    Note "$Who, $($What): who is in front" "in Windows' eyes after $(& $mid $script:came) ms, in Noren's by itself after $(& $mid $script:know) ms, not within 600 ms $($script:deaf) of $t times; Noren had put it there before the click $($script:already) times"
    Note "$($Who): Windows' word on who may take the front" "locked $($script:locked) of $($script:n) times so far; without a lock anybody may $([Lock1]::Wait()) ms after the last input"
    Check "set-up: $Who, $($What): none had ever been in front before the click" ($script:before -eq 0) "$($script:before) of $t"
    Check "$Who, $($What): the key closes the window that was clicked" ($script:right -eq $t -and $t) "$($script:right) of $t. $($script:wrong -join '; ')"
  }
  $background = { param([string]$Kind, [string]$More, [long]$Base)
    if ((& $say 'away') -ne 'ok') { throw 'the little window did not come to the front' }; if ([Lock1]::LockSetForegroundWindow(1)) { $script:locked++ }; Start-Sleep -Milliseconds 40; $script:n++; & $Open "$Who$($script:n)" "$Kind $More"; & $Settled
  }
  $script:n = 0; $script:locked = 0
  try {
    $base = [long](& $Open "tile$Who" 'at=100,100,900,600'); & $Settled
    foreach ($kind in $Waits) {
      & $begin
      foreach ($round in 1..$Rounds) {
        if (-not (& $there $base)) { $base = [long](& $Open "again$Who$($script:n)" 'at=100,100,900,600'); & $Settled }
        $it = & $background $kind 'fixed at=400,300,700,500'; & $turn $it $base
      }
      & $tell $kind
    }
    foreach ($kind in $Hurries) {
      & $begin
      foreach ($round in 1..$Rounds) {
        if (-not (& $there $base)) { $base = [long](& $Open "again$Who$($script:n)" 'at=100,100,900,600'); & $Settled }
        $it = & $background $kind 'fixed at=400,300,700,500'; & $hasty $it $base
      }
      Check "set-up: $Who, $($kind): Noren heard the key right after the click" ($script:unheard -eq 0) "not $($script:unheard) of $($script:tried) times"
      Check "$Who, $($kind): the key right after the click closes the window that was clicked" ($script:right -eq $Rounds) "$($script:right) of $($script:tried). $($script:wrong -join '; ')"
    }
    & $say "close $base" | Out-Null; & $Settled
  } finally { $mouse.StandardInput.Close(); if (-not $mouse.WaitForExit(3000)) { $mouse.Kill() } }
}
