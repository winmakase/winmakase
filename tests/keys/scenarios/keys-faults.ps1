# Five keys of Omarchy's that do something else than they say or nothing, and one that takes all the others away. Found by the walk over every key (keys-walk) on 25 December, on kit eight; Super+I by reading.
# Red means: Super+Ctrl+Return leaves a person without any key of ours, or a key says that it did something and did not.
# Must have run: quickshell, winmakase-hypr
# Takes long: it waits up to a minute for the keys to come back
# Not in the gate, as it is red until they are mended
. C:\kit\rig\ledger-keys.ps1 -JudgedBy C:\t\keys\right.ps1 -OnlyThese '^none of them$'
$super = 0x5B; $ctrl = 0xA2; $alt = 0xA4
function Three { Close-Demos; $null = Until 5 { -not (Place 'one') }; Hypr-Do 'hl.dsp.focus({ workspace = "1" })'; foreach ($d in @('one', 'SteelBlue'), @('two', 'SeaGreen'), @('three', 'IndianRed')) { Open-Demo $d[0] $d[1] | Out-Null }; $null = Until 5 { (Foreground) -eq 'three' } }
function Said { @(Fresh $dry | Where-Object { $_ -match '^notify' }) -join ' / ' }

# Tiled full screen: the window is told that it has the full screen, and stays in its tile. Windows has no word for that, so an answer that says so is right as well; to answer ok and do nothing is not.
Three; $null = Fresh $log; $script:own = ''; Chord ([int[]]@($super, $ctrl, 0x46)); $ms = Until 6 { "$((Client 'three').fullscreenClient)" -eq '2' -or ($script:own = @(Fresh $log | Where-Object { $_ -match 'not done here: dispatcher window\.fullscreen_state' }) -join ' ') }
Check 'Super+Ctrl+F: the window is told that it has the full screen, or the stand-in says that it can not' ($ms -ge 0) "fullscreenClient $((Client 'three').fullscreenClient), the log: '$script:own'. $(Say-World (World))"

# The third layout. Omarchy goes from tiles to floating to scrolling, where each window is a column of its own.
Three; $null = Said; $steps = @(foreach ($n in 1..2) { Chord ([int[]]@($super, 0x4C)); $null = Until 8 { $script:last = Said; $script:last }; $script:last }); $w = World
$columns = (Near $w.win.two.Y $w.win.three.Y) -and (Near $w.win.two.H $w.win.one.H) -and (Near $w.win.three.H $w.win.one.H) -and -not $w.client['three'].floating
$cards = "the cards: $($steps -join ' then '). $(Say-World $w)"; Shot 'scrolling'
# Scrolling is tiling here until Noren has that layout: a chosen difference, not-omarchy.md. To refuse it would be worse, as Omarchy's script then asks for it again at every press and never comes back to tiles.
if ("$($steps[1])" -match 'scrolling' -and -not $columns -and -not $w.client['three'].floating) { Note 'Super+L twice: scrolling is tiles here, which is on the list' $cards } else { Check 'Super+L twice: the windows are as the card says' ("$($steps[1])" -match 'scrolling' -and $columns) $cards }
Chord ([int[]]@($super, 0x4C)); $null = Until 8 { Said }

# One window alone, as wide as it is high.
Close-Demos; $null = Until 5 { -not (Place 'one') }; Open-Demo 'one' 'SteelBlue' | Out-Null; $null = Until 5 { (Foreground) -eq 'one' }; $null = Said; $was = World
Chord ([int[]]@($super, $ctrl, 8)); $null = Until 8 { $script:last = Said; $script:last }; $null = Until 3 { (World).win.one.W -le $was.win.one.W - 100 }; $w = World
Check 'Super+Ctrl+Backspace: the window is as the card says' ($script:last -and ($script:last -notmatch 'Enable' -or $w.win.one.W -le $was.win.one.W - 100)) "the card: $script:last. $($was.win.one.W)x$($was.win.one.H) before, $($w.win.one.W)x$($w.win.one.H) after"
Chord ([int[]]@($super, $ctrl, 8)); $null = Until 8 { Said }

# A window that is popped out goes along to every workspace.
Chord ([int[]]@($super, 0x4F)); $null = Until 6 { (Client 'one').floating }; Chord ([int[]]@($super, 0x32)); $ms = Until 3 { (Workspace) -eq 2 }; Pause 300 'the windows of the other workspace go'; $w = World
Check 'Super+O: the window is still to be seen on another workspace' ($ms -ge 0 -and $w.win.one.Shows) (Say-World $w)
Chord ([int[]]@($super, 0x31)); $null = Until 3 { (Workspace) -eq 1 }; Close-Demos

# Another keyboard layout. Omarchy goes round the layouts of the PC with it, also without Fcitx. The lane has one, so a second is loaded and taken out again; that the stand-in can switch at all is seen first.
Add-Type 'using System; using System.Runtime.InteropServices; public static class Lay { [DllImport("user32", CharSet = CharSet.Unicode)] public static extern IntPtr LoadKeyboardLayoutW(string id, uint how); [DllImport("user32")] public static extern bool UnloadKeyboardLayout(IntPtr l); [DllImport("user32")] static extern IntPtr GetKeyboardLayout(uint thread); [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr w, IntPtr p); [DllImport("user32")] static extern IntPtr GetForegroundWindow(); public static long Front() { return GetKeyboardLayout(GetWindowThreadProcessId(GetForegroundWindow(), IntPtr.Zero)).ToInt64(); } }'
Close-Demos; $null = Until 5 { -not (Place 'one') }; Open-Demo 'one' 'SteelBlue' | Out-Null; $null = Until 5 { (Foreground) -eq 'one' }; $plain = [Lay]::Front(); $german = [Lay]::LoadKeyboardLayoutW('00000407', 0x80)
try {
  Pause 2500 'the stand-in looks every two seconds whether a layout was added'; $null = [Desk]::Request($hyprPipe, 'switchxkblayout keyboard next'); $can = Until 3 { [Lay]::Front() -ne $plain }
  $null = [Desk]::Request($hyprPipe, 'switchxkblayout keyboard prev'); $null = Until 3 { [Lay]::Front() -eq $plain }
  if ($can -lt 0 -or [Lay]::Front() -ne $plain) { Note 'Super+I was not judged' "the stand-in itself did not switch to a second layout and back: $('{0:x}' -f [Lay]::Front()), first $('{0:x}' -f $plain)" }
  else { Chord ([int[]]@($super, 0x49)); $ms = Until 8 { [Lay]::Front() -ne $plain }; Check 'Super+I: the next keyboard layout is on' ($ms -ge 0) "$('{0:x}' -f [Lay]::Front()) after $ms ms, first $('{0:x}' -f $plain); asked itself, the stand-in switched after $can ms" }
} finally { if ([Lay]::Front() -ne $plain) { $null = [Desk]::Request($hyprPipe, 'switchxkblayout keyboard prev'); $null = Until 3 { [Lay]::Front() -eq $plain } }; if ($german -ne [IntPtr]::Zero) { $null = [Lay]::UnloadKeyboardLayout($german) } }
Close-Demos

# Omarchy's key for Herdr. Windows has Narrator on it, and Narrator listens to the keyboard as well.
Must 'Super and a number changes the workspace before' ((& { Chord ([int[]]@($super, 0x32)); Until 3 { (Workspace) -eq 2 } }) -ge 0) "workspace $(Workspace)"; Chord ([int[]]@($super, 0x31)); $null = Until 3 { (Workspace) -eq 1 }
Chord ([int[]]@($super, $ctrl, 13)); $came = Until 10 { Get-Process Narrator -ErrorAction SilentlyContinue }; Pause 3000 'Narrator says nowhere when it hears the keys'
$t = [Diagnostics.Stopwatch]::StartNew(); $back = -1; $tries = 0; while ($t.Elapsed.TotalSeconds -lt 60) { $tries++; $to = if ((Workspace) -eq 2) { 0x31 } else { 0x32 }; $at = Workspace; Chord ([int[]]@($super, $to)); if ((Until 2 { (Workspace) -ne $at }) -ge 0) { $back = [int]$t.Elapsed.TotalSeconds; break } }
Check 'Super+Ctrl+Return: our other keys still work after it' ($tries -eq 1 -and $back -ge 0) "Narrator started after $came ms; $(if ($back -ge 0) { "Super and a number worked at try $tries, after $back s" } else { "Super and a number did nothing in $tries tries over 60 s" }); in front: $(Say-Front (Front))"; Shot 'narrator'
Get-Process Narrator -ErrorAction SilentlyContinue | Stop-Process -Force; $null = Until 3 { -not @([Desk]::Held()).Count }; Check 'no key stays down' (-not @([Desk]::Held()).Count) "held: $([Desk]::Held() -join ' ')"
