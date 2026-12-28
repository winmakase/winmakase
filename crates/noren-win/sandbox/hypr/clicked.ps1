# The first click on a window that has never been in front: agents open windows in the background all day. Does Noren know by then who is in
# front, and does the key that closes "the active window" close that one? For noren-try alone (the part "clicked") and for the stand-in with
# Noren behind it (noren-hypr-clicked), which say how a window is opened, whom Noren has in front, and how the key is pressed.
#
# Windows tells nobody when the window that comes to the front is the active one of its own thread already. So there are three kinds:
# "quiet" opens and does nothing else, "focuses" sets the focus inside itself, and "calls" is an ordinary one that asks for the front,
# which Windows refuses a program that nobody uses. Each opens above a tile, so that the click changes nobody's place in the order, and
# as a tile with a floating window above it. Somebody else's little window is in front meanwhile, as a menu would be, or Noren would give
# the new one the focus at once. That is what it does when the empty desktop is in front, which comes last. $Quick is the key for
# clicked.exe to press by itself, as numbers.
function First-Clicks([string]$Who, [int]$Rounds, [scriptblock]$Open, [scriptblock]$Whom, [scriptblock]$Key, [scriptblock]$Settled, [string]$Quick) {
  $i = New-Object Diagnostics.ProcessStartInfo 'C:\t\tiler\clicked.exe'; $i.UseShellExecute = $false; $i.CreateNoWindow = $true; $i.RedirectStandardInput = $true; $i.RedirectStandardOutput = $true; $i.WorkingDirectory = 'C:\Windows'
  $mouse = [Diagnostics.Process]::Start($i); $say = { param($Line) $mouse.StandardInput.WriteLine($Line); $r = $mouse.StandardOutput.ReadLineAsync(); if (-not $r.Wait(5000)) { throw "the mouse gives no answer to $Line" }; $r.Result }
  if ($mouse.StandardOutput.ReadLine() -ne 'ok') { throw 'no mouse' }; $n = 0
  $there = { param($H) [bool]([Desk]::Visible() | Where-Object { $_.Handle -eq $H }) }
  $mid = { param($V) $s = @($V | Sort-Object); if (-not $s) { 'none' } else { 'p50 {0:0.0}, max {1:0.0}' -f $s[[int][math]::Floor(($s.Count - 1) / 2)], $s[-1] } }
  $begin = { $script:know = @(); $script:came = @(); $script:events = @{}; $script:right = 0; $script:wrong = @(); $script:before = 0; $script:already = 0; $script:deaf = 0; $script:tried = 0 }
  # The click, what came of it, and the key.
  $turn = { param([long]$It, [long]$Base)
    $script:tried++; $p = [Desk]::Describe([IntPtr]$It); if ((& $Whom) -eq $It) { $script:already++ }
    $mouse.StandardInput.WriteLine("click $($p.X + 60) $($p.Y + $p.H - 60) $It"); $since = [Diagnostics.Stopwatch]::StartNew(); $ms = -1
    while ($since.ElapsedMilliseconds -lt 600) { if ((& $Whom) -eq $It) { $ms = $since.Elapsed.TotalMilliseconds; break } }
    $r = $mouse.StandardOutput.ReadLineAsync(); if (-not $r.Wait(5000)) { throw 'the mouse gives no answer to a click' }; $words = $r.Result.Split(' ')
    if ($words[1] -ne 'ever=0') { $script:before++ }; $f = [double]$words[3].Substring(6); if ($f -ge 0) { $script:came += $f }; if ($ms -lt 0) { $script:deaf++ } else { $script:know += $ms }
    foreach ($e in $words | Select-Object -Skip 4 | Where-Object { $_ }) { $k, $v = $e -split '='; if (-not $script:events[$k]) { $script:events[$k] = @() }; $script:events[$k] += [double]$v }
    & $Key; & $judge $It $Base
  }
  # As that, for somebody who does not wait: the key comes as soon as Windows has the window in front, which is before the window has done
  # anything about the click, and before anybody was told.
  $hasty = { param([long]$It, [long]$Base)
    $script:tried++; $p = [Desk]::Describe([IntPtr]$It); if ((& $say ("quick $($p.X + 60) $($p.Y + $p.H - 60) $It $Quick".Trim())) -ne 'ok') { throw 'the click did not bring the window to the front' }
    if (-not $Quick) { & $Key }; & $judge $It $Base
  }
  $judge = { param([long]$It, [long]$Base)
    $gone = Until 2 { -not (& $there $It) }
    if ($gone -ge 0 -and (& $there $Base)) { $script:right++ } else { $script:wrong += "$($script:tried): it is $(if (& $there $It) { 'still there' } else { 'gone' }), the one before $(if (& $there $Base) { 'still there' } else { 'gone' })" }
    if (& $there $It) { & $say "close $It" | Out-Null }; & $Settled
  }
  $tell = { param([string]$What, [bool]$New)
    $t = $script:tried; $e = $script:events
    Note "$Who, $($What): what Windows tells" "$(if ($e['foreground:it']) { "the foreground event $($e['foreground:it'].Count)" } else { 'NO foreground event, 0' }) of $t; $(@($e.Keys | Sort-Object | ForEach-Object { "$_ $($e[$_].Count) ($(& $mid $e[$_]) ms)" }) -join ', ')"
    Note "$Who, $($What): who is in front" "in Windows' eyes after $(& $mid $script:came) ms, in Noren's by itself after $(& $mid $script:know) ms, not within 600 ms $($script:deaf) of $t times; Noren had put it there before the click $($script:already) times"
    if ($New) { Check "$Who, $($What): none had ever been in front before the click" ($script:before -eq 0) "$($script:before) of $t" }
    Check "$Who, $($What): the key closes the window that was clicked" ($script:right -eq $t -and $t) "$($script:right) of $t. $($script:wrong -join '; ')"
  }
  $background = { param([string]$Kind, [string]$More, [long]$Base)
    if ((& $say 'away') -ne 'ok') { throw 'the little window did not come to the front' }; Start-Sleep -Milliseconds 40; $script:n++; & $Open "$Who$($script:n)" "$Kind $More"; & $Settled
  }
  $script:n = 0
  try {
    $base = [long](& $Open "tile$Who" 'at=100,100,900,600'); & $Settled
    foreach ($place in 'on top', 'under') {
      if ($place -eq 'under') { $old = $base; $base = [long](& $Open "float$Who" 'fixed at=700,250,700,500'); & $Settled; & $say "close $old" | Out-Null; & $Settled }
      foreach ($kind in 'quiet', 'focuses', 'calls') {
        & $begin
        foreach ($round in 1..$(if ($place -eq 'on top') { $Rounds } else { [int]($Rounds / 2) })) {
          if (-not (& $there $base)) { $base = [long](& $Open "again$Who$($script:n)" $(if ($place -eq 'under') { 'fixed at=700,250,700,500' } else { 'at=100,100,900,600' })); & $Settled }
          $it = & $background $kind $(if ($place -eq 'on top') { 'fixed at=400,300,700,500' } else { 'at=100,100,900,600' }); & $turn $it $base
        }
        & $tell "$kind, $place" $true
      }
    }
    foreach ($kind in 'quiet', 'focuses', 'calls') {
      & $begin
      foreach ($round in 1..$Rounds) {
        if (-not (& $there $base)) { $base = [long](& $Open "again$Who$($script:n)" 'at=100,100,900,600'); & $Settled }
        $it = & $background $kind 'fixed at=400,300,700,500'; & $hasty $it $base
      }
      $said = "$($script:right) of $($script:tried). $($script:wrong -join '; ')"
      Check "$Who, $($kind): the key right after the click closes the window that was clicked" ($script:right -eq $Rounds) $said
    }
    & $begin; foreach ($round in 1..5) { $on = & $say 'bare 60 1000'; $script:n++; $it = [long](& $Open "$Who$($script:n)" 'calls at=100,100,900,600'); & $Settled; & $turn $it $base }
    & $tell "calls, over the desktop ($on)" $false; & $say "close $base" | Out-Null; & $Settled
  } finally { $mouse.StandardInput.Close(); if (-not $mouse.WaitForExit(3000)) { $mouse.Kill() } }
}
