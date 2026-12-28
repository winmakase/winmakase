# A program that filled its monitor before it had a place of ours is left alone, in one sitting with two games. The first is like League: there before our session, always on top, over two windows of somebody's, and 1x1 at 0,0 when it
# loses the front (lane1, 25 December, 18:02 to 18:32), or when the space for windows on its monitor changes. While it is a dot the monitor is ours. The second minds no such change and comes while we run, is not on top and stays as big as it is; a new window opens over it, and our session ends and starts again.
# Red means: something of ours moved the game, cost it the front, lay over it or gave its monitor another space for windows; a window under it was moved; Omarchy did not hear that the monitor is full, or showed a notice; the keyboard was
# not the game's after a menu; it carried a mark of ours, or was not left alone when we started again beside it; or while it was a dot the monitor was not ours.
# Must have run: quickshell, winmakase-hypr
# Takes long: a real install, and two games
. C:\t\step4\beside.ps1
. C:\t\step4\frame.ps1
$rounds = @(); function Bad([string]$What) { @($rounds | Where-Object { $_.$What } | ForEach-Object { "round $($_.Round): $($_.$What)" }) }
try {
  Lay-Game leave; $null = Open-Tile 'one' '00B48246'; $null = Open-Tile 'two' '00008CFF'; $marks = Marks; $script:round = 'before-us'
  Play 0 (Width) 'own dot'; Must 'set-up: the game is in front, before us' (Playing) ((Told) -join ' | '); Come 'beside a game'; if (-not (Playing)) { Chord $alt, $tab; $null = Until 5 { Playing } }
  Judge-Under 'as we start' $marks; Heard-Full 'when it was there before us'; Notice-Kept 'when it was there before us'
  foreach ($n in 1..3) {
    $r = [ordered]@{ Round = $n; Ground = ''; Full = ''; Tile = ''; Came = ''; Front = ''; Over = ''; Moved = '' }; $mark = (Told).Count
    Chord $alt, $tab; $ms = Until 5 { (Of ' WENT SMALL' $mark).Count -and -not (In-Front) }; $g = Game-Win; $at = "$($g.W)x$($g.H) at $($g.X),$($g.Y)"; if ($ms -lt 0 -or $at -ne '1x1 at 0,0') { $r.Ground = "after $ms ms the game is $at, in front: $(Say-Front (Front))"; $rounds += [pscustomobject]$r; break }
    $ms = Until 8 { (Is-Tile 'one') -and (Is-Tile 'two') -and (Bar-And-Wallpaper 0 (Width)) }; if ($ms -lt 0) { $r.Tile = "$(State 'one', 'two'); $((Ours-On 0 (Width)) -join ' | ')" }; $c = Client-Of $g.Handle; if ($c.fullscreen) { $r.Full = "the dot is on $($c.workspace.id), full $($c.fullscreen)" }
    if ($n -eq 1) { $null = Open-Tile 'new' '00FACE87'; $ms = Until 8 { Is-Tile 'new' }; Shot 'dot'; if ($ms -lt 0) { $r.Tile += " a new one: $(State 'new')" }; Close-Tile 'new' }
    $now = At-Rest-State 'one', 'two'; if ($n -eq 1) { $script:was = $now; Note 'the tiles' $was } elseif ($now -ne $was) { $r.Tile += " not where they were: $now" }
    # Windows may have given it the front itself as a window closed.
    $marks = Marks; $mark = (Told).Count; if (-not (In-Front)) { Chord $alt, $tab }; $ms = Until 5 { Playing }; if ($ms -lt 0) { $r.Came = "in front: $(Say-Front (Front)); $((Told $mark) -join ' | ')" }; Still-Here
    $lost = Of ' (LOST|WENT SMALL|WAS PUT|MINDS)' $mark; if ($lost.Count -or -not (Playing)) { $r.Front = "$($lost -join ' | '), in front: $(Say-Front (Front))" }; $over = @(Over-It); if ($over.Count) { $r.Over = $over -join ' | ' }; $moved = @(Moved $marks); if ($moved.Count) { $r.Moved = $moved -join ' | ' }
    $rounds += [pscustomobject]$r; if ($n -eq 1) { Shot 'covers-again' }; if (-not (Playing)) { break }
  }
  Must 'set-up: the game goes small as League does, 1x1 at 0,0' ($rounds.Count -and -not (Bad Ground)) ((Bad Ground) -join '; '); Check 'three times away with Alt+Tab and back' ($rounds.Count -eq 3 -and -not (Bad Came)) "$($rounds.Count); $((Bad Came) -join '; ')"
  $b = Bad Full; Check 'while it is a dot Omarchy hears of no full screen' (-not $b) ($b -join '; '); $b = Bad Tile; Check 'and the monitor is ours: the bar is there and the windows are tiles, a new one too' (-not $b) ($b -join '; ')
  $b = Bad Front; Check 'it keeps the front and its size when it covers its monitor again' (-not $b) ($b -join '; '); $b = Bad Over; Check 'nothing of ours lies over it then' (-not $b) ($b -join '; '); $b = Bad Moved; Check 'and no window under it is moved then' (-not $b) ($b -join '; ')
  Menu-And-Back 'when it is a dot meanwhile'; Game-Ends 'after the first'

  $marks = Game-Comes 'while-we-run' 'none stays plain'; Judge-Covered 'as a game comes' 0 $marks; Left-To-It 'as it comes'; Heard-Full 'when it came while we run'; Notice-Kept 'when it came while we run'; Away-On-Its-Monitor
  # Compare step4-film: over a film in a tile of ours the same new window takes the full screen.
  $marks = Marks; $mark = (Told).Count; $null = Open-Tile 'new' '00FACE87'; Must 'set-up: a new window is in front of the game' ((Until 5 { (Front).Handle -eq $tiles['new'].Handle }) -ge 0) (Say-Front (Front)); Still-Here; Shot 'over-game'; $put = @((Lines $tiles['new'].File) -match 'WAS PUT')
  Check 'a new window over a game stays where its program put it' ($put.Count -eq 0) "$($put -join ' | '); $(State 'new')"; $g = Game-Win; Check 'the game is as big as before beneath it' ("$($g.W)x$($g.H) at $($g.X),$($g.Y)" -eq $full) "$($g.W)x$($g.H) at $($g.X),$($g.Y); $((Told $mark) -join ' | ')"
  Close-Tile 'new'; $ms = Until 5 { Playing }; Check 'when it closes the game has the keyboard' ($ms -ge 0) "after $ms ms, in front: $(Say-Front (Front))"; $moved = @(Moved $marks); Check 'and no window under the game was moved all the while' ($moved.Count -eq 0) ($moved -join ' | ')
  # Windows gives the front to whoever is on top when a window closes, so here only our own memory finds the game.
  $null = Open-Tile 'note' '0000D7FF' 'top'; Menu-And-Back 'with a small window over it that is always on top'; Close-Tile 'note'
  # A window that carries a mark of ours has a place of ours when we start again, so the game may have none. The tile under it shows that a mark would be seen.
  $h = (Game-Win).Handle; $tile = [Frame]::Mark($tiles['one'].Handle); Must 'set-up: a tile of ours carries our mark' ([bool]$tile) $tile; $on = [Frame]::Mark($h); Check 'the game carries no mark of ours' (-not $on) $on
  $mark = (Told).Count; $null = Say-To 'stop'; Must 'set-up: the session is over beside the game' ((Until 60 { (Phase) -eq 'stopped' }) -ge 0) (Phase); Judge 'as we go' $mark; $on = [Frame]::Mark($h); Check 'nor when we have gone' (-not $on) $on
  if (-not (Playing)) { Chord $alt, $tab; $null = Until 5 { Playing } }; Must 'set-up: the game is played before we start again' (Playing) ((Told $mark) -join ' | '); $marks = Marks; $script:round = 'again'; Come 'again beside the same game'
  Judge-Under 'as we start again' $marks; Heard-Full 'when we have started again'; $on = [Frame]::Mark($h); Check 'and the game carries no mark of ours then' (-not $on) $on; Game-Ends 'after the second'
} finally { End-All }
