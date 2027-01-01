# A game that comes as League does (lane1, 31 December, both matches): first as a small window without a frame, which has a place of ours like any other, then as large as its monitor, and 1.5 s later on top of all. From that last moment
# on it was a floating window for Omarchy, whose notices came up over the match, and the window they come in lay over it to the end. step4-game has the two that fill their monitor from their first moment.
# Red means: Omarchy did not hear that the monitor is full; a notice of a program came up over the game or did not go to the history; something of ours lay over the game or moved a window under it; a chord of ours was not heard or left
# a key down; or the monitor was not ours again while the game was a dot, or when it had ended.
# Must have run: quickshell, winmakase-hypr
# Takes long: a real install
. C:\t\step4\beside.ps1
. C:\t\install\banners.ps1
# In the shell's own files: what it has kept back, and what is on screen.
function Kept-Back([string]$Words) { $is = { param($File) try { (Lines "$data\home\.local\state\omarchy\notifications\$File") -match $Words } catch { $false } }; [bool](& $is 'history.json') -and -not (& $is 'live.json') }
function Heard-Beside([string]$When) {
  # Win+Ctrl+Right, Omarchy's "Move grouped window focus right": without a group of windows it does nothing.
  $was = @(Noren).Count; $before = Down; Chord 0x5B, 0xA2, 0x27; $ms = Until 5 { @(Noren | Select-Object -Skip $was) -match ' hypr chord name=' }; Pause 500 'all of it is over'
  Check "a chord of ours is heard beside the game and leaves no key down, $When" ($ms -ge 0 -and -not (Down) -and (Playing)) "heard after $ms ms, down: $(Down), and before it: $before; in front: $(Say-Front (Front))"
}
try {
  Lay-Game leave; Begin 'one', 'two'
  $r = Send-One 'before the game'; Must 'set-up: without a game a notice has its card' $r.Card $r.Said
  [Desk]::Request($hyprPipe, "dispatch hl.dsp.exec_cmd('omarchy-shell notifications dismissAll')") | Out-Null; Pause 1500 'the card is gone'; $beside = (Ours-On 0 (Width) | Sort-Object) -join ' | '

  $marks = Game-Comes 'grows' 'none dot grows'
  $steps = @(Of ' (FILLS its|GOES ON TOP of)' 0); $let = @(@(Noren | Select-Object -Skip $logged) -match ' name=Admit .*class=game as=float')
  Must 'set-up: it was let in as a floating window, filled its monitor and went on top' ($steps.Count -eq 2 -and $let.Count -eq 1) "$($steps -join ' | '); $($let -join ' | ')"
  Heard-Full 'once it lies over all'; Judge-Under 'once it lies over all' $marks; Notice-Kept 'once it lies over all'
  $r = Send-One 'over the game'; Check 'a notice of a program has no card over the game and is in the history' (-not $r.Card -and (Kept-Back "Notice $sent\b")) $r.Said; Judge-Under 'after two notices' $marks; Heard-Beside 'once it lies over all'

  $mark = (Told).Count; Chord $alt, $tab; $ms = Until 8 { (Of ' WENT SMALL' $mark).Count -and (Is-Tile 'one') -and (Is-Tile 'two') -and (Bar-And-Wallpaper 0 (Width)) }; Shot 'dot'; $c = Client-Of (Game-Win).Handle
  Check 'while it is a dot the monitor is ours, and Omarchy hears of no full screen' ($ms -ge 0 -and -not $c.fullscreen) "after $ms ms, full $($c.fullscreen): $(State 'one', 'two'); $((Ours-On 0 (Width)) -join ' | ')"
  $null = At-Rest-State 'one', 'two'; $marks = Marks; Chord $alt, $tab; $ms = Until 5 { Playing }; Must 'set-up: Alt+Tab brings the game back' ($ms -ge 0) "in front: $(Say-Front (Front)); $((Told $mark) -join ' | ')"; Still-Here
  Heard-Full 'when it is back'; Judge-Under 'when it is back' $marks; Notice-Kept 'when it is back'

  Game-Ends 'after it'; $is = @{ now = '' }; $ms = Until 10 { $is.now = (Ours-On 0 (Width) | Sort-Object) -join ' | '; $is.now -eq $beside }; Check 'and the bar, the dock and all else of ours are as before it' ($ms -ge 0) "after $ms ms: $($is.now), and it was $beside"
  $r = Send-One 'after the game'; Check 'and a notice has its card again' $r.Card $r.Said
} finally { End-All }
