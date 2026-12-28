# The ten keys of Omarchy's that are about a second screen: they go to the next or the last one, take a window along, or a whole workspace. Four pretend monitors, two above two.
# And two number keys pressed on the second monitor, which has ten workspaces of its own.
# Red means: with more than one monitor a key leaves the window where it is, takes it to the wrong one, or leaves the keyboard behind.
# Must have run: winmakase-hypr
# Without the shell, which these keys don't ask: Windows has one screen here and one free room for all, and the bars of the two lower monitors leave the upper two none.
# Takes long: ten keys, each with windows of its own, after a start on four monitors
# Not in the gate, as nobody has said yet that it should be
. C:\t\hypr\tools.ps1
$super = 0x5B; $ctrl = 0xA2; $alt = 0xA4; $shift = 0xA0; $tab = 9; $arrow = @{ left = 0x25; up = 0x26; right = 0x27; down = 0x28 }
$ours = 'C:\t\home\.local\state\omarchy\monitors\*'; Remove-Item $ours -Force -ErrorAction SilentlyContinue # which ten workspaces are whose, as another scenario left it
Put-Screens $(Hypr-Exe) @('1 AAA0001 One 0 0 960 540', '2 AAA0002 Two 960 0 960 540', '3 AAA0003 Three 0 540 960 540', '4 AAA0004 Four 960 540 960 540')
Start-Hypr | Out-Host; Check-Screens 4 'at the start'
function Side($X, $Y) { "$(if ($Y -lt 540) { 'top' } else { 'bottom' }) $(if ($X -lt 960) { 'left' } else { 'right' })" }
# Where a window is, by where Windows says that its middle lies.
function Lies([string]$Title) { $p = Place $Title; if ($p) { Side ($p.X + $p.W / 2) ($p.Y + $p.H / 2) } else { 'nowhere' } }
$name = @{}; foreach ($m in @(Hyprctl monitors | ForEach-Object { $_ })) { $name[(Side ($m.x + 1) ($m.y + 1))] = $m.name }
Must 'set-up: each quarter of the screen is a monitor' ($name.Count -eq 4) "$(($name.Keys | Sort-Object | ForEach-Object { "$_ is $($name[$_])" }) -join ', ')"
function Go([string]$To) { Hypr-Do "hl.dsp.focus({ monitor = '$($name[$To])' })"; $null = Until 3 { @(Hyprctl monitors | ForEach-Object { $_ } | Where-Object focused)[0].name -eq $name[$To] } }
function Two-On([string]$On) { Close-Demos; $null = Until 5 { -not (Client 'stays') -and -not (Client 'goes') }; Go $On; Open-Demo 'stays' 'SeaGreen'; Open-Demo 'goes' 'SteelBlue'; $null = Until 3 { (Foreground) -eq 'goes' -and (Lies 'goes') -eq $On }; "$(Lies 'stays') and $(Lies 'goes'), in front '$(Foreground)'" }
# Not $w: the rig's Until has one of its own, and a wait would look at that.
$ways = @('left', 'top right', 'top left'), @('right', 'top left', 'top right'), @('up', 'bottom left', 'top left'), @('down', 'top left', 'bottom left')

foreach ($way in $ways) {
  $was = Two-On $way[1]; Must "set-up: two windows are at the $($way[1])" ($was -eq "$($way[1]) and $($way[1]), in front 'goes'") $was
  Chord ([int[]]@($super, $ctrl, $shift, $arrow[$way[0]])); $ms = Until 3 { (Lies 'goes') -eq $way[2] }; Pause 300 'what comes after the move'; Shot "window-$($way[0])"
  Check "Move window to $($way[0]) monitor" ($ms -ge 0 -and (Lies 'goes') -eq $way[2] -and (Lies 'stays') -eq $way[1] -and (Foreground) -eq 'goes') "after $ms ms it is at the $(Lies 'goes'), the other at the $(Lies 'stays'), in front '$(Foreground)'"
}
foreach ($way in $ways) {
  $was = Two-On $way[1]; Must "set-up: again two windows are at the $($way[1])" ($was -eq "$($way[1]) and $($way[1]), in front 'goes'") $was
  Chord ([int[]]@($super, $alt, $shift, $arrow[$way[0]])); $ms = Until 3 { (Lies 'goes') -eq $way[2] -and (Lies 'stays') -eq $way[2] }; Pause 300 'what comes after the move'; Shot "workspace-$($way[0])"
  Check "Move workspace to $($way[0]) monitor" ($ms -ge 0 -and (Lies 'goes') -eq $way[2] -and (Lies 'stays') -eq $way[2] -and (Foreground) -eq 'goes') "after $ms ms they are at the $(Lies 'goes') and the $(Lies 'stays'), in front '$(Foreground)'"
}

# One window on each, so that Windows says which monitor has the keyboard.
Close-Demos; $null = Until 5 { -not (Client 'goes') }; foreach ($s in 'top left', 'top right', 'bottom left', 'bottom right') { Go $s; Open-Demo ($s -replace ' ', '-') 'SteelBlue' }
Go 'top left'; $null = Until 3 { (Foreground) -eq 'top-left' }
function Round([int[]]$Keys) { @(Foreground) + @(foreach ($n in 1..4) { $from = Foreground; Chord $Keys; $null = Until 2 { (Foreground) -ne $from }; Foreground }) }
$on = Round @($ctrl, $alt, $tab); $back = Round @($ctrl, $alt, $shift, $tab); $turned = @($on); [array]::Reverse($turned)
Check 'Focus on next monitor' ($on[0] -eq $on[4] -and @($on | Select-Object -Unique).Count -eq 4) "$($on -join ' > ')"
Check 'Focus on previous monitor' (($back -join ', ') -eq ($turned -join ', ') -and @($back | Select-Object -Unique).Count -eq 4) "$($back -join ' > ')"

# Each monitor has ten workspaces of its own, so the same number key means another one there: 12 on the second monitor, where the first has 2. Which window shows is read off the screen, by its colour in the middle of each monitor.
Add-Type -AssemblyName System.Drawing; $colours = @{ stays = 'Lime'; here = 'Cyan'; goes = 'Yellow' }
function Shows([int]$X, [int]$Y) { $i = New-Object Drawing.Bitmap 1, 1; $g = [Drawing.Graphics]::FromImage($i); try { $g.CopyFromScreen($X, $Y, 0, 0, $i.Size); $p = $i.GetPixel(0, 0) } finally { $g.Dispose(); $i.Dispose() }
  foreach ($t in $colours.Keys) { $c = [Drawing.Color]::FromName($colours[$t]); if ([math]::Abs($p.R - $c.R) + [math]::Abs($p.G - $c.G) + [math]::Abs($p.B - $c.B) -lt 120) { return $t } }; 'none of them' }
function Seen { "$(Shows 480 300) at the top left, $(Shows 1440 300) at the top right" }
Close-Demos; $null = Until 5 { -not (Client 'top-left') }; Go 'top left'; Open-Demo 'stays' $colours.stays; Go 'top right'; Open-Demo 'here' $colours.here; Open-Demo 'goes' $colours.goes; Pause 300 'both have their place'
$there = @(Hyprctl monitors | ForEach-Object { $_ } | Where-Object { $_.name -eq $name['top right'] })[0].activeWorkspace.id; Must 'set-up: the top right monitor does not have the first ten' ($there -gt 10 -and $there % 10 -eq 1) "it shows workspace $there"
Chord ([int[]]@($super, $shift, 0x32)); $want = 'stays at the top left, goes at the top right'; $ms = Until 3 { (Seen) -eq $want }; Shot 'its-own-second' # workspace 2 itself would look the same, as it opens where the window is
Check 'Move window to workspace 2 goes to that of its own monitor' ($ms -ge 0 -and (Client 'goes').workspace.id -eq $there + 1 -and (Foreground) -eq 'goes' -and (Lies 'goes') -eq 'top right') "after $ms ms: $(Seen), in front '$(Foreground)', workspace $((Client 'goes').workspace.id)"
Chord ([int[]]@($super, 0x31)); $want = 'stays at the top left, here at the top right'; $ms = Until 3 { (Seen) -eq $want }; Shot 'its-own-first'
Check 'Switch to workspace 1 goes to that of the monitor one is on' ($ms -ge 0 -and (Foreground) -eq 'here') "after $ms ms: $(Seen), in front '$(Foreground)', workspace $(Workspace)"
Remove-Item $ours -Force -ErrorAction SilentlyContinue
Close-Demos; [IO.File]::Delete('C:\screens\screens.txt'); $null = Until 3 { -not @([Desk]::Held()).Count }; Check 'no key stays down' (-not @([Desk]::Held()).Count) "held: $([Desk]::Held() -join ' ')"
