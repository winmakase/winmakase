# The monitors go and come back, as with a KVM or a wake, and Windows puts the mouse into the middle of the main one. No hand has moved it, so you go on where you were typing: new windows and Super with a number stay on the monitor of
# the window that has the keyboard (lane1, 31 December, 17:43: Super+Shift+9 sent the window to the main monitor while the shell showed the one on the right as the active one). Pretend monitors, and the test puts the mouse there as Windows did.
# Windows tells of the mouse once more when a new window goes from under it. So one opens there.
# Red means: a new window or Super+Shift and a number went to the monitor of the mouse, or a mouse that a hand moves did not make its monitor the active one.
# Must have run: winmakase-session, winmakase-hypr, quickshell
# Takes long: a real install
. C:\kit\rig\session-tools.ps1
. C:\t\install\session.ps1
. C:\t\install\monitors.ps1
. C:\t\step4\tiles.ps1
$three = '2 DEL40A3 Panel_0001 0 0 640 1066', '1 GSM7714 Panel_00002+ 640 0 640 1066', '3 GSM5B09 Panel_03 1280 0 638 1066'; $kvm = , '1 TXD0001 HDMI 0 0 1918 1066'; $x = 960; $y = 533
function Noren-Says([string]$What, [int]$After) { @(Get-ChildItem "$data\home\.local\state\winmakase\logs\hypr-*.log" -ErrorAction SilentlyContinue | Sort-Object CreationTime | ForEach-Object { Lines $_.FullName } | Select-Object -Skip $After | Where-Object { $_ -match $What }) }
function Screens-By-Place { @(Hyprctl 'monitors' | ForEach-Object { $_ } | Sort-Object x) }
function Active { $s = Screens-By-Place; 0..2 | Where-Object { $s[$_].focused } | ForEach-Object { 'left', 'middle', 'right' | Select-Object -Index $_ } }
function On-Which([string]$Name) { $c = Client-Of $tiles[$Name].Handle; $w = [Desk]::Describe([IntPtr]$tiles[$Name].Handle); "$('left', 'middle', 'right' | Select-Object -Index ([math]::Floor(($w.X + $w.W / 2) / 640))), workspace $($c.workspace.id)" }
function Mouse { $c = Hyprctl 'cursorpos'; "$($c.x),$($c.y)" }
try {
  # His config says of the KVM's own screen that it is none.
  Lay-Out; Use-Screens $three; Start-It 'with three'; Prove-Screens 3; [IO.File]::AppendAllText("$data\home\.config\hypr\monitors.lua", "`nhl.monitor({ output = `"desc:HDMI`", disabled = true })`n")
  Require-Timing hypr "$data\home\.local\state"
  $s = Screens-By-Place; $right = [int]$s[2].activeWorkspace.id; $ninth = 10 * [math]::Floor(($right - 1) / 10) + 9
  [Desk]::Request($hyprPipe, "dispatch hl.dsp.focus({ monitor = '$($s[2].name)' })") | Out-Null; $null = Until 5 { (Active) -eq 'right' }
  $null = Open-Tile 'kept' '00B48246'; $ms = Until 10 { Is-Tile 'kept' }; $null = At-Rest-State 'kept'
  Must 'set-up: a window on the right has the keyboard' ($ms -ge 0 -and (On-Which 'kept') -eq "right, workspace $right" -and (Front).Handle -eq $tiles['kept'].Handle -and (Active) -eq 'right') "$(On-Which 'kept'); in front: $(Say-Front (Front)); active: $(Active)"

  $said = @(Noren-Says '.').Count; Set-Monitors $kvm; $ms = Until 25 { (Noren-Says 'noren-monitors .*count=0 ' $said).Count }; Must 'set-up: Noren has seen them go' ($ms -ge 0) "after $ms ms"
  $null = [Desk]::SetCursorPos($x, $y); Set-Monitors $three; $ms = Until 20 { (Noren-Says 'noren-monitors .*count=3 ' $said).Count -and @(Bars).Count -eq 3 }; $now = At-Rest-State 'kept'
  Must 'set-up: they are back, the mouse lies on the middle one and nobody has touched it' ($ms -ge 0 -and (Mouse) -eq "$x,$y") "after $ms ms, mouse at $(Mouse); $now"
  Check 'the monitor of the window that has the keyboard is the active one' ((Active) -eq 'right' -and (Front).Handle -eq $tiles['kept'].Handle) "$(Active); in front: $(Say-Front (Front))"

  $null = Open-Tile 'new' '00008CFF'; $ms = Until 10 { Is-Tile 'new' }; $null = At-Rest-State 'kept', 'new'; $opened = (Lines $tiles['new'].File)[0]; Must 'set-up: it opened under the mouse' ($ms -ge 0 -and $opened -match 'opens at 900x600 at 300,200') $opened
  Check 'a new window opens on that monitor, and it stays the active one' ((On-Which 'new') -eq "right, workspace $right" -and (Active) -eq 'right') "$(On-Which 'new'); active: $(Active); mouse at $(Mouse)"
  Must 'set-up: the new window has the keyboard' ((Front).Handle -eq $tiles['new'].Handle) (Say-Front (Front))
  Chord 0x5B, 0xA0, 0x39; $ms = Until 5 { (Client-Of $tiles['new'].Handle).workspace.id -ne $right }; $null = At-Rest-State 'kept', 'new'
  Check 'Super+Shift+9 takes it to the ninth workspace of the same monitor' ($ms -ge 0 -and (On-Which 'new') -eq "right, workspace $ninth") "$(On-Which 'new'), expected workspace $ninth; mouse at $(Mouse)"
  Shot 'after the chord'

  # From then on it is a hand again. Our chord has taken the mouse along to the window, and now it goes back to where no window is.
  $null = [Desk]::SetCursorPos($x, $y); [Desk]::mouse_event(1, 1, 0, 0, [UIntPtr]::Zero); $ms = Until 5 { (Active) -eq 'middle' }
  Check 'a mouse that a hand moves makes its monitor the active one' ($ms -ge 0) "$(Active) after $ms ms, mouse at $(Mouse)"
} finally {
  $null = Say-To 'stop'
  foreach ($n in @($tiles.Keys)) { Close-Tile $n }; Copy-Item "$data\home\.local\state\winmakase\logs" "$Out\profile" -Recurse -ErrorAction SilentlyContinue; Remove-Item C:\screens\screens.txt -Force -ErrorAction SilentlyContinue; Clean-Up
}
