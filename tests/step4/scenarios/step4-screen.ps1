# The monitor of this lane gets smaller for a while, as when somebody comes to the PC from another one. A window that floats, and would not be on the smaller screen, is brought onto it and goes back to its place; so do the tiles, and the
# keyboard is where it was. That the display itself goes and comes back is noren-hypr-display's, and a monitor that the config switches off is session-switches'.
# Red means: a floating window was out of sight on the smaller screen, or a window or the keyboard was not where it was afterwards.
# Must have run: quickshell, winmakase-hypr
# Takes long: the screen changes its size twice, and the rig judges nothing within ten seconds of that
# Not in the gate, as it is red on kit nine: it is what the code of step four has to make green.
. C:\t\tiler\behind.ps1
. C:\t\step4\tiles.ps1
function Float-At([string]$Name, [int]$X, [int]$Y) { $a = "window = 'address:0x$('{0:x}' -f $tiles[$Name].Handle)'"; foreach ($d in "hl.dsp.window.float({ $a })", "hl.dsp.window.move({ x = $X, y = $Y, $a })") { [Desk]::Request($hyprPipe, "dispatch $d") | Out-Null } }
$size = "$(Width) $(Height)"; Limit 'shell answers' (Start-Shell) 30000; $names = 'one', 'two', 'far'
foreach ($n in $names) { $null = Open-Tile $n @{ one = '00B48246'; two = '00008CFF'; far = '00578B2E' }[$n]; Must "set-up: '$n' is a tile" ((Until 10 { Is-Tile $n }) -ge 0) (State $n) }
Float-At 'far' 1000 440; Must 'set-up: one floats at the far corner' ((Until 5 { $c = Client-Of $tiles['far'].Handle; $c.floating -and $c.at[0] -eq 1000 -and $c.at[1] -eq 440 }) -ge 0) (State 'far')
[Desk]::Request($hyprPipe, "dispatch hl.dsp.focus({ window = 'address:0x$('{0:x}' -f $tiles['one'].Handle)' })") | Out-Null; Must 'set-up: the first one has the keyboard' ((Until 5 { (Front).Handle -eq $tiles['one'].Handle }) -ge 0) (Say-Front (Front)); $was = At-Rest-State $names; Note 'before' $was

Ask-Host 'resize 1280 800'; Must 'set-up: the screen is smaller' ((Until 20 { (Width) -eq 1280 }) -ge 0) (Width); $small = At-Rest-State $names; Shot 'small'; $far = [Desk]::Describe([IntPtr]$tiles['far'].Handle)
Ask-Host "resize $size"; Must 'set-up: the screen has its size again' ((Until 20 { "$(Width) $(Height)" -eq $size }) -ge 0) "$(Width) $(Height)"; $null = Until 10 { (State $names) -eq $was }; $now = At-Rest-State $names; $keys = Front; Shot 'big'
Pause 11000 'the rig judges nothing within ten seconds of a change of the screen'; Must 'set-up: nothing changes any more' ((State $names) -eq $now) (State $names)
Check 'all of the floating window was on the smaller screen' ($far.X -ge -10 -and $far.Y -ge -10 -and $far.X + $far.W -le 1290 -and $far.Y + $far.H -le 810) $small; Check 'every window is back in its place' ($now -eq $was) "$now, and it was $was"; Check 'and the same one has the keyboard' ($keys.Handle -eq $tiles['one'].Handle) (Say-Front $keys)
foreach ($n in @($tiles.Keys)) { Close-Tile $n }
