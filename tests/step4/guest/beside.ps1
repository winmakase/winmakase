# What the scenarios share that are about a program which fills a monitor beside our session: the port's stand-in game with all that its scenarios have (tests/port/guest/game.ps1), and beside it windows of somebody's
# (Tile.cs), which write down when somebody moves them. What the window manager says of each is asked of its pipe.
. C:\t\port\game.ps1
. C:\t\step4\tiles.ps1
$f11 = 0x7A; $escape = 0x1B; $space = 0x20; $sent = 0
function Start-Ours { $null = In-Background 'start'; Must 'set-up: the session runs' ((Until 100 { (Phase) -eq 'running' }) -ge 0) (Phase) }
# Our session, with its bar, and that many tiles.
function Begin([string[]]$Names) {
  if ((Phase) -ne 'running') { Start-Ours }; $ms = Until 30 { Bar-And-Wallpaper 0 (Width) }; Must 'set-up: with its bar and its wallpaper' ($ms -ge 0) "after $ms ms: $((Ours-On 0 (Width)) -join ' | ')"
  # What Omarchy puts off (shell.qml, deferredStartupTimer) is loaded in one go once its start picture has gone, and the shell stands still for it: 1.2 to 4.1 s in a machine that reads it all
  # from the disk for the first time, and on a real PC with three monitors 9 to 11 s in its first 14 (27 December, five starts of five, much of it before this). Its bar cannot make room for a film in that time (step4-film-1227-112514).
  # That is a fault of its own, and monitors-away says how long it is. It is not asked here, where a film in the first seconds after a start would only sometimes see it.
  $ms = Until 60 { $l = Shell-Log; $l -and (Select-String -LiteralPath $l.FullName -Pattern 'omarchy idle \S+ service-ready' -Quiet) }; Must 'set-up: and with the services that Omarchy puts off' ($ms -ge 0) "after $ms ms"
  $colours = '00B48246', '00008CFF', '00578B2E'; $n = 0; foreach ($name in $Names) { $null = Open-Tile $name $colours[$n++]; $ms = Until 10 { Is-Tile $name }; Must "set-up: '$name' is a tile" ($ms -ge 0) "after $ms ms: $(State $name)" }
  $script:was = At-Rest-State $Names; Note 'the tiles' $was | Out-Host
}
# Until nothing of ours on the game's monitor, no window and nothing that the game was told has changed for two seconds.
function Still-Here { $s = @{ last = ''; since = [Diagnostics.Stopwatch]::StartNew() }; $null = Until 12 { $now = "$((Ours-On $gx $gw) -join ' | ') $((Told).Count) $(@(foreach ($n in $tiles.Keys) { @(Lines $tiles[$n].File).Count }) -join ' ')"; if ($now -ne $s.last) { $s.last = $now; $s.since.Restart() }; $s.since.ElapsedMilliseconds -ge 2000 } }
# The game comes to a session that runs, started from the window 'two' that somebody sits in, as by a launcher. Windows does not let one come to the front that a program in the background has started: it lay behind everything once
# (step4-game-1226-042214) and had written down that it has the front.
function Game-Comes([string]$Name, [string]$Kind) {
  $script:round = $Name; $script:told = "$Out\game-$Name.txt"; $script:gx = 0; $script:gw = Width; $script:full = "$(Width)x$(Height) at 0,0"; $t = $tiles['two']; $w = [Desk]::Describe([IntPtr]$t.Handle); Click ([int]($w.X + $w.W * 3 / 4)) ([int]($w.Y + $w.H / 2))
  Must "set-up: the window that starts the game is in front, $Name" ((Until 5 { (Front).Handle -eq $t.Handle }) -ge 0) (Say-Front (Front)) | Out-Host; $script:logged = @(Noren).Count; $marks = Marks
  Set-Content "$($t.File).start" "C:\game\game.exe $told 0 0 $(Width) $(Height) $Kind" -Encoding ASCII; Chord 0x74; $ms = Until 10 { Playing }; $g = @([Desk]::Visible() | Where-Object { $_.Class -eq 'GameStandIn' })[0]; if ($g) { $script:game = [pscustomobject]@{ Id = [int]$g.Process } }
  Must "set-up: the game is in front, $Name" ($ms -ge 0) "after $ms ms, in front: $(Say-Front (Front)); $((Told) -join ' | ')" | Out-Host; Still-Here; Shot "playing-$Name" | Out-Host; $marks
}
# What has to hold while it covers its monitor.
function Judge-Covered([string]$When, [int]$Since, $Marks) {
  Judge $When $Since; $room = Of ' ON ITS OWN MONITOR ' $Since; Check "the space for windows on its monitor stays the same $When" ($room.Count -eq 0) ($room -join ' | '); Judge-Under $When $Marks
}
function Judge-Under([string]$When, $Marks) { $over = @(Over-It); Check "nothing of ours lies over it $When" ($over.Count -eq 0) ($over -join ' | '); $moved = @(Moved $Marks); Check "and no window under it is moved $When" ($moved.Count -eq 0) ($moved -join ' | ') }
# Omarchy asks two things before it keeps a notice back, makes the bar deaf and hides the dock: whether the workspace that is shown has a full screen, and whether a window on it says that it is full (shell/plugins/notifications/Service.qml,
# fullscreenOn). So the game is listed as on Hyprland, though the window manager has no place for it.
function Heard-Full([string]$When) {
  $g = (Game-Win).Handle; $is = @{ Said = '' }
  $ms = Until 3 { $c = Client-Of $g; $m = @(Hyprctl 'monitors' | ForEach-Object { $_ })[0]; $on = @(Hyprctl 'workspaces' | ForEach-Object { $_ } | Where-Object { $c -and $_.id -eq $c.workspace.id })[0]
    $is.Said = if ($c) { "on $($c.workspace.id), and $($m.activeWorkspace.id) is shown, which has a full screen: $($on.hasfullscreen); full $($c.fullscreen), floating $($c.floating), pinned $($c.pinned), at $($c.at -join ',') $($c.size -join 'x')" } else { 'it is not listed' }
    $c -and ($c.fullscreen -band 2) -and $c.workspace.id -eq $m.activeWorkspace.id -and $on.hasfullscreen -and "$($c.size -join 'x') at $($c.at -join ',')" -eq $full }
  Check "Omarchy hears that a program fills this monitor $When" ($ms -ge 0) $is.Said
}
# Sent as any program's. The shell writes one that it keeps back into its history, and one that it shows into those on screen.
function Notice-Kept([string]$When) {
  $script:sent++; $words = "NotNow$sent"; $at = "$data\home\.local\state\omarchy\notifications"; $in = { param($File) try { [IO.File]::ReadAllText("$at\$File") -match $words } catch { $false } }; $is = @{ Kept = $false; Shown = $false }
  [Desk]::Request($hyprPipe, "dispatch hl.dsp.exec_cmd('omarchy-notification-send --app-name Another $words')") | Out-Null; $ms = Until 30 { $is.Kept = & $in 'history.json'; $is.Shown = & $in 'live.json'; $is.Kept -or $is.Shown }
  Shot "notice-$sent"; Check "a notice goes to the history and is not shown $When" ($is.Kept -and -not $is.Shown) "after $ms ms, in the history: $($is.Kept), on screen: $($is.Shown)"; if ($is.Shown) { [Desk]::Request($hyprPipe, "dispatch hl.dsp.exec_cmd('omarchy-shell notifications dismissAll')") | Out-Null }
}
# Super+Space opens our menu over the game and Escape closes it: the keyboard is the game's again, and a letter goes to it.
function Menu-And-Back([string]$When) {
  if (-not (Playing)) { if (-not (In-Front)) { Click 400 400 }; $null = Until 5 { Playing } }; Must "set-up: the game is played before a menu opens $When" (Playing) "in front: $(Say-Front (Front)); $((Told) -join ' | ')"
  $mark = (Told).Count; $ids = @(Ours | ForEach-Object Id); Chord $super, $space; $up = Until 8 { $f = Front; $f -and [int]$f.Process -in $ids }; Must "set-up: the menu has the keyboard $When" ($up -ge 0) (Say-Front (Front)); Shot "menu-$round"; Chord $escape; $back = Until 5 { Playing }; $who = Say-Front (Front); Chord 0x47; $heard = Until 2 { (Of ' hears key 71' $mark).Count }
  Check "a menu closed with Escape gives the keyboard back to the game $When" ($back -ge 0 -and $heard -ge 0 -and -not (Down)) "the game after $back ms, in front: $who, the letter after $heard ms, down: $(Down); $((Told $mark) -join ' | ')"
}
# Somebody goes from the game to a window on the same monitor, and the game stays as big as it is behind it. Whose the monitor is then is a question for a real game and for a person (the design session, 26 December), so all but the
# game's own place are notes: what lies over the game, what Omarchy hears, where a new window comes and whether our key goes from one window to the next.
function Away-On-Its-Monitor {
  $g = (Game-Win).Handle; $mark = (Told).Count; Chord $alt, $tab; $null = Until 5 { -not (In-Front) }; if ((Front).Handle -ne $tiles['two'].Handle) { [Desk]::Request($hyprPipe, "dispatch hl.dsp.focus({ window = 'address:0x$('{0:x}' -f $tiles['two'].Handle)' })") | Out-Null; $null = Until 5 { (Front).Handle -eq $tiles['two'].Handle } }
  Must 'set-up: a tile on its monitor is in front of the game' ((Front).Handle -eq $tiles['two'].Handle) (Say-Front (Front)); Still-Here; Shot 'away-on-its-monitor'; $c = Client-Of $g; $on = @(Hyprctl 'workspaces' | ForEach-Object { $_ } | Where-Object { $c -and $_.id -eq $c.workspace.id })[0]
  Note 'away from the game on its own monitor, what of ours lies over it' ((@(Over-It)) -join ' | '); Note 'and Omarchy hears' "the game full $($c.fullscreen) on $($c.workspace.id), which has a full screen: $($on.hasfullscreen)"
  $marks = Marks; $null = Open-Tile 'beside' '00FACE87'; $null = At-Rest-State 'beside'; Shot 'beside-it'; Note 'and a new window there' "$(State 'one', 'two', 'beside'); it was put $(@((Lines $tiles['beside'].File) -match 'WAS PUT').Count) times, and the others: $((Moved $marks) -join ' | ')"
  $from = Say-Front (Front); foreach ($key in 0x25, 0x27) { $was0 = (Front).Handle; Chord $super, $key; $ms = Until 2 { (Front).Handle -ne $was0 }; Note "and $(if ($key -eq 0x25) { 'main key and Left' } else { 'main key and Right' })" "after $ms ms from '$(Name-Of $was0)' to '$(Name-Of (Front).Handle)'" }; Close-Tile 'beside'
  $n = Game-Win; Check 'the game stays as big as it is while somebody is at a window on its monitor' ("$($n.W)x$($n.H) at $($n.X),$($n.Y)" -eq $full -and -not (Of ' (WENT SMALL|WAS PUT)' $mark).Count) "$($n.W)x$($n.H) at $($n.X),$($n.Y); $((Told $mark) -join ' | ')"
  if (-not (Playing)) { [Desk]::Request($hyprPipe, "dispatch hl.dsp.focus({ window = 'address:0x$('{0:x}' -f $g)' })") | Out-Null }; $ms = Until 5 { Playing }; Check 'and a request for the game brings it back to the front' ($ms -ge 0) "after $ms ms, in front: $(Say-Front (Front))"; Still-Here
}
function Name-Of([long]$Handle) { foreach ($n in $tiles.Keys) { if ($tiles[$n].Handle -eq $Handle) { return $n } }; (Say-Front ([Desk]::Describe([IntPtr]$Handle))) }
function Left-To-It([string]$When) { $left = @(@(Noren | Select-Object -Skip $logged) -match 'what=left-to-program .*class=game '); Check "the window manager leaves the game its monitor $When" ($left.Count -eq 1) "$($left.Count) times: $($left -join ' | ')" }
# Where the tiles are from side to side and down to, by what State says, and where each begins at the top.
function Tiles-In([string]$Said) { [regex]::Matches($Said, '(\w+) on (\d+) at (\d+),(\d+) (\d+)x(\d+)') | ForEach-Object { $g = $_.Groups; [pscustomobject]@{ Across = "$($g[1].Value) on $($g[2].Value) from $($g[3].Value), $($g[5].Value) wide, down to $([int]$g[4].Value + [int]$g[6].Value)"; Top = [int]$g[4].Value } } }
# At 100% the two-pixel frame extends one pixel outside the client bounds.
# The foreground window after a game can be a floating window. Only it has a
# separate ring window. Read the two painted rows on each tile, including the
# inactive ones sharing a surface, between the wallpaper and the title bar.
function Tile-Edge([string]$Name, [int]$Edge) {
  $w = [Desk]::Describe([IntPtr]$tiles[$Name].Handle)
  if (-not $w -or $w.Y -ne $Edge + 1) { return $false }
  foreach ($quarter in 2, 1, 3) {
    $x = $w.X + [int]($w.W * $quarter / 4)
    $above = [Desk]::Pixel($x, $Edge - 1)
    $a = [Desk]::Pixel($x, $Edge)
    $b = [Desk]::Pixel($x, $Edge + 1)
    $below = [Desk]::Pixel($x, $Edge + 2)
    # The inactive stroke is translucent. Allow a small change in the paper
    # behind it, and try another column if the colours happen to coincide.
    $top = $bottom = $within = 0
    foreach ($i in 0..2) {
      $top += [math]::Abs($a[$i] - $above[$i])
      $bottom += [math]::Abs($b[$i] - $below[$i])
      $within += [math]::Abs($b[$i] - $a[$i])
    }
    if ($top -gt 24 -and $bottom -gt 24 -and $within -lt 16) { return $true }
  }
  return $false
}
function Game-Ends([string]$When) {
  Stop-Process -Id $game.Id -Force -ErrorAction SilentlyContinue; $to = @(Tiles-In $was | ForEach-Object Across) -join '; '
  $ms = Until 15 {
    $t = @(Tiles-In (State 'one', 'two'))
    $stripHeight = Strip
    $edge = $stripHeight + 10
    $t.Count -eq 2 -and ($t.Across -join '; ') -eq $to -and $stripHeight -gt 0 -and
      -not @($t | Where-Object { $_.Top -ne $edge + 1 }).Count -and
      (Tile-Edge 'one' $edge) -and (Tile-Edge 'two' $edge) -and
      (Bar-And-Wallpaper 0 (Width))
  }
  Shot "over-$round"; Check "when the game ends the tiles are where they were, under the bar, $When" ($ms -ge 0) "after $ms ms: $(State 'one', 'two'), and it was $was; the strip: $(Strip)"
}
# Our session ends as a user ends it, for the clean-up only stops its programs: the taskbar stayed hidden for the next scenario (step4-bare-1226-082431).
function End-All { if ((Phase) -eq 'running') { $null = Say-To 'stop' }; foreach ($n in @($tiles.Keys)) { Close-Tile $n }; End-Game }
