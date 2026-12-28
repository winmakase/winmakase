# One of three tiles fills the monitor by itself, as a browser does for F11 and for a video: it is ours all the while and comes back to its tile, also after another workspace, and when a neighbour has closed. A new window over it takes the
# full screen, as on Hyprland, and when that closes the first has its tile again (tests/hyprkey/fixtures/0.57.2-11cbc6c5/full/tile.txt and covers.txt). Compare step4-game: over a game the same new window is left where it is.
# First the other half of the same rule: is a maximised window without a title bar taken for a game? A program that fills its monitor without a title bar and without a border to resize by as it is first seen is left to itself, and Windows
# makes such a window as big as the whole monitor when it is maximised. WinForms and WPF make that kind (step4-bare-1226-045901, with the first rule for games: such a window kept the whole monitor from us), and of 23 programs of
# Windows' own none does. Our session starts beside one, 'bare', and one with an ordinary frame, both maximised. Then 'bare' opens maximised while it runs. One that keeps to the space for windows and those with a border to
# resize by were never red and are not asked. Not judged is what each is with us: as kit ten has it floating, and full when it covers the whole monitor.
# Red means: the window did not fill the monitor or did not stay so, or fell back into its tile because its program was busy for a moment, a neighbour moved, it came back to another place than its tile, or a new window did not get the screen. Or one that was maximised at our start, or opened maximised, was
# left to its program as a game is, or carried no mark of ours, or it kept the one with a frame beside it from being a tile.
# Must have run: quickshell, winmakase-hypr
# Takes long: a real install
. C:\t\step4\beside.ps1
. C:\t\step4\frame.ps1
$three = 'one', 'two', 'three'; function Is-Full([string]$Name) { $c = Client-Of $tiles[$Name].Handle; $c -and $c.workspace.id -eq 1 -and $c.fullscreen -eq 2 -and [Frame]::Covers($tiles[$Name].Handle) }
function Press-F11 { $mark = @(Lines $tiles['two'].File).Count; Chord $f11; if ((Until 5 { (Lines $tiles['two'].File $mark) -match '(fills its monitor|goes back)' }) -lt 0) { throw "NOT A RESULT: 'two' does not hear F11, in front: $(Say-Front (Front))" } }
function Shown { (Hyprctl 'activeworkspace').id }
# Where they are for the window manager alone: a film's program still thinks that it fills the screen and has no frame, so its window is that much smaller for Windows.
function Tiles-Are([string]$Said) { $Said -replace ', for Windows \S+ at \S+?(?=;|$)' }
function Come-Full([string]$When) {
  $m = Marks; Press-F11; $ms = Until 5 { Is-Full 'two' }; $null = At-Rest-State 'two'; Check "it fills the monitor and stays so, on its workspace, $When" ($ms -ge 0 -and (Is-Full 'two')) (State 'two')
  $over = [Desk]::At(20, 10); $m.Remove('two'); $moved = @(Moved $m); Check "our bar does not lie over it and no neighbour has moved, $When" ($over.Process -eq $tiles['two'].Id -and $moved.Count -eq 0) "$(Say-Front $over); $($moved -join ' | ')"
}
# What it is with us, and that it is ours at all: no word that it is left to its program, and a mark of ours on it.
function Judge-Ours([string]$Kind, [string]$When, [int]$Since) {
  $h = $tiles[$Kind].Handle; $c = Client-Of $h; $left = @(@(Noren | Select-Object -Skip $Since) -match 'what=left-to-program ') -join ' | '; $what = if (-not $c) { 'not listed' } elseif ($c.fullscreen) { 'full' } elseif ($c.floating) { 'floating' } else { 'a tile' }
  Check "'$Kind', $When, is ours" ([bool]$c -and [bool][Frame]::Mark($h) -and -not $left) "$what; $(State $Kind); $([Frame]::Of($h)); mark: $([Frame]::Mark($h)); $left"
}
function Open-Max([string]$Kind) {
  $null = Open-Tile $Kind '00B48246' $(if ($Kind -eq 'framed') { 'max' } else { "$Kind max" }); $h = $tiles[$Kind].Handle; $ms = Until 5 { [Frame]::Zoomed($h) }; $is = [Frame]::Framed($h)
  Must "set-up: '$Kind' is maximised, $(if ($Kind -eq 'framed') { 'and has a border' } else { 'and has none' })" ($ms -ge 0 -and $is -eq ($Kind -eq 'framed')) ([Frame]::Of($h)) | Out-Host
}
function Goes-Back([string]$When) { Press-F11; $ms = Until 5 { (State $three) -eq $was }; $now = At-Rest-State $three; Check "it goes back to its tile, $When" ($now -eq $was) "after $ms ms: $now, and it was $was" }
try {
  Lay-Game leave; Stop-Process -Id $other.Id -Force; Open-Max 'framed'; Open-Max 'bare'; $logged = @(Noren).Count; Start-Ours; $h = $tiles['framed'].Handle; $ms = Until 10 { (Is-Tile 'framed') -and -not [Frame]::Zoomed($h) }
  $null = At-Rest-State 'framed', 'bare'; Shot 'start-bare'; Judge-Ours 'bare' 'maximised at our start' $logged; Check 'and the one with a frame that was maximised beside it is a tile' ($ms -ge 0 -and (Is-Tile 'framed') -and -not [Frame]::Zoomed($h)) "$(State 'framed'); $([Frame]::Of($h))"
  Close-Tile 'framed'; Close-Tile 'bare'; $logged = @(Noren).Count; Open-Max 'bare'; $null = Until 10 { Client-Of $tiles['bare'].Handle }; $null = At-Rest-State 'bare'; Shot 'opened-bare'; Judge-Ours 'bare' 'opened maximised while we run' $logged; Close-Tile 'bare'

  Begin $three
  $w = [Desk]::Describe([IntPtr]$tiles['two'].Handle); $x = [int]($w.X + $w.W / 2); $y = [int]($w.Y + $w.H / 2)
  # Omarchy's start picture lies over everything until the desktop is ready, and nobody clicks what he can't see. On a cold start it took a click (step4-film-1226-162023).
  $ms = Until 60 { [Desk]::At($x, $y).Process -eq $tiles['two'].Id }; Must 'set-up: the start picture has gone and the second tile is seen' ($ms -ge 0) "after $ms ms, there: $(Say-Front ([Desk]::At($x, $y)))"; Click $x $y; Must 'set-up: the second tile has the keyboard' ((Until 5 { (Front).Handle -eq $tiles['two'].Handle }) -ge 0) (Say-Front (Front))
  Come-Full 'before another workspace'; Shot 'full'; Chord $super, 0x32; $to = Until 5 { (Shown) -eq 2 }; Chord $super, 0x31; $from = Until 5 { (Shown) -eq 1 -and (Front).Handle -eq $tiles['two'].Handle }; Must 'to workspace 2 and back, and it has the keyboard' ($to -ge 0 -and $from -ge 0) "$to and $from ms, in front: $(Say-Front (Front))"
  $ms = Until 3 { Is-Full 'two' }; Check 'it fills the monitor still' ($ms -ge 0) (State 'two'); Goes-Back 'after another workspace'

  Come-Full 'before a new window'; $null = Open-Tile 'new' '00FACE87'; $ms = Until 8 { Is-Full 'new' }; Shot 'over-film'; Check 'a new window over a film has the full screen' ($ms -ge 0) "after $ms ms: $(State 'two', 'new')"
  $c = Client-Of $tiles['two'].Handle; Check 'and the film is a tile beneath it' ($c -and $c.fullscreen -eq 0 -and -not $c.floating) (State 'two'); Close-Tile 'new'; $ms = Until 8 { (Tiles-Are (State $three)) -eq (Tiles-Are $was) }; Check 'when it closes the film has its tile again' ($ms -ge 0) "after $ms ms: $(State $three), and it was $was"
  # Its program still thinks that it fills the screen.
  if ((Front).Handle -ne $tiles['two'].Handle) { Click ([int]($w.X + $w.W / 2)) ([int]($w.Y + $w.H / 2)) }; Goes-Back 'when its program ends the film'

  # A program takes its frame off first and fills the monitor then. In between Noren took it for a tile that had moved and put it back, and its place came last (step4-film-1226-225100, once in some fifty). With 3 ms between the two that was 8 of 8
  # (tmp-film-gap-1226-225406).
  [IO.File]::WriteAllText("$($tiles['two'].File).busy", '10'); $high = (Client-Of $tiles['two'].Handle).size[1]; Come-Full 'though its program is busy after taking its frame off'; Close-Tile 'three'; $null = At-Rest-State 'one', 'two'; Check 'it fills the monitor when a neighbour has closed' (Is-Full 'two') (State 'two'); Press-F11; $null = At-Rest-State 'one', 'two'; $c = Client-Of $tiles['two'].Handle
  Check 'and comes back as a tile into the room that is there then' ($c -and -not $c.fullscreen -and -not $c.floating -and $c.size[1] -gt 1.5 * $high) "$(State 'one', 'two'); it was $high high"; Shot 'end'
} finally { End-All }
