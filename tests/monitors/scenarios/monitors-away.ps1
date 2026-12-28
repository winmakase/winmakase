# A KVM switch puts all monitors but one to the other PC, and our session ends and starts meanwhile, as an update does it. Windows minimises what lay on those that went, and the first time leaves it down when they are back.
# They are monitors for Windows, made by the driver of tests/monitors, so Windows does here itself what step4-start-away and noren-hypr-again have a test do. The screen that is left is none by its user's config, as the switch's own is.
# Kits up to fourteen took what Windows had minimised for minimised by its user, and it stayed down. Fifteen's first sets brought up what its user had minimised; since 27 December every minimised window comes up, and what its user puts away lies in the dock. On lane1 both were seen with real monitors (monitors/1227-0525-soft-lost1).
# Red means: after the KVM a window is still down or elsewhere, a monitor shows another workspace or has no bar, the keyboard is elsewhere, or a window that its user had put into the dock has come out.
# Must have run: winmakase-session, winmakase-hypr, quickshell
# Takes long: a real install and three starts
. C:\kit\rig\session-tools.ps1
. C:\t\install\session.ps1
. C:\t\install\monitors.ps1
. C:\t\step4\tiles.ps1
. C:\t\monitors\Monitors.ps1
function Hypr-Do([string]$What) { [Desk]::Request($hyprPipe, "dispatch $What") | Out-Null }
function Its-Address([string]$Name) { "address:0x$('{0:x}' -f $tiles[$Name].Handle)" }
function Shows { @(Hyprctl 'monitors' | ForEach-Object { $_ } | Sort-Object x | ForEach-Object { "$($_.activeWorkspace.id) at $($_.x),$($_.y)" }) -join ' ; ' }
function Keys-On { $h = (Front).Handle; $n = @($tiles.Keys | Where-Object { $tiles[$_].Handle -eq $h })[0]; if ($n) { $n } else { Say-Front (Front) } }
function To-The-Dock { Hypr-Do "hl.dsp.window.move({ window = '$(Its-Address 'dock')', workspace = 'special:minimized', follow = false })"; Must 'set-up: its user has put one into the dock' ((Until 10 { In-The-Dock }) -ge 0) (Client-Of $tiles['dock'].Handle).workspace.name }
function In-The-Dock { (Client-Of $tiles['dock'].Handle).workspace.name -like 'special:minimized*' }
function Down { @($tiles.Keys | Where-Object { [Mon]::IsIconic([IntPtr]$tiles[$_].Handle) } | Sort-Object) -join ' ' }
function Noren-Says([string]$What, [int]$After) { @(Get-ChildItem "$data\home\.local\state\winmakase\logs\hypr-*.log" -ErrorAction SilentlyContinue | Sort-Object CreationTime | ForEach-Object { Lines $_.FullName } | Select-Object -Skip $After | Where-Object { $_ -match $What }) }
# How long the shell stood still in the first 20 s after each start, by its own log. Said and not judged yet: on a real PC with three monitors it was 9 to 11 s, 5 starts of 5 (27 December, shells 740ff6b2 to 24dc115), here 3.6 to 6 s on d92a3d9b
# and with one monitor 1 to 2.7. A bar that stands still answers nobody. It becomes a limit once the shell is quicker.
function Stood-Still {
  Require-Timing shell "$data\home\.local\state"
  Require-Timing hypr "$data\home\.local\state"
  $starts = @(); foreach ($l in @(Get-ChildItem "$data\home\.local\state\winmakase\logs\shell-*.log" -ErrorAction SilentlyContinue | Sort-Object CreationTime | ForEach-Object { Lines $_.FullName })) {
    if ($l -notmatch '^(\S{23}) \d+ shell (start version=|stall ms=(\d+) )') { continue }; $at = [datetime]$Matches[1]; $ms = [int]$Matches[3]
    if ($Matches[2] -like 'start*') { $starts += @{ at = $at; times = 0; sum = 0; most = 0 } } elseif ($starts.Count -and ($at - $starts[-1].at).TotalSeconds -le 20) { $s = $starts[-1]; $s.times++; $s.sum += $ms; $s.most = [math]::Max($s.most, $ms) }
  }
  if (-not $starts) { Check 'the shell recorded its starts' $false 'shell timing log off or unreadable, expected profile = true in session.toml'; return }
  Note 'after each start the shell stood still, in its first 20 s' (@($starts | ForEach-Object { "$($_.at.ToString('HH:mm:ss')) $($_.sum) ms in $($_.times) times, the longest $($_.most)" }) -join ' ; ')
}
function Rules([string[]]$Of, [string]$Off) { @($Of | ForEach-Object { "hl.monitor({ output = `"desc:$_`", disabled = $Off })" }) -join '; ' }
function To-The-Other-PC([string]$Which) { $said = Monitors-Set 4; $ms = Until 30 { [Mon]::Now() -match 'RIG1003' -and [Mon]::Now() -notmatch 'RIG100[12]' }; [Desk]::OwnChange(); Must "set-up: $($Which): of the three only the right one is left" ($ms -ge 0) "$said; after $ms ms: $([Mon]::Now())" }
function Back-Again([string]$Which) { $said = Monitors-Set 7; $ms = Until 30 { [Mon]::Now() -eq $desk }; [Desk]::OwnChange(); Must "set-up: $($Which): the three are back as they were" ($ms -ge 0) "$said; after $ms ms: $([Mon]::Now())" }
function Judge-It([string]$Which, [int]$Since) {
  $ms = Until 25 { @(Bars).Count -eq 3 -and (State $names) -eq $was }; $now = At-Rest-State $names; Shot-All "back-$Which"
  Check "$($Which): every window is up, on its monitor, its workspace and its place" ($now -eq $was) "after $ms ms: $now, and it was $was"; Check "$($Which): what its user had put into the dock is still there" (In-The-Dock) (Client-Of $tiles['dock'].Handle).workspace.name; Check "$($Which): no other window is minimised" (-not @((Down) -split ' ' | Where-Object { $_ -and $_ -notin 'dock', 'hidden' }).Count) (Down)
  Check "$($Which): each monitor shows the workspace that it showed" ((Shows) -eq $shown) "$(Shows), and it was $shown"; Check "$($Which): the same window has the keyboard" ((Keys-On) -eq 'left1') (Keys-On); Check "$($Which): each monitor has its bar" (@(Bars).Count -eq 3) @(Bars).Count
  # One on a workspace that nobody looks at may lie minimised until somebody goes there: on lane1 it was in its place 18 ms after that (1227-0529-soft-long1, w13), and a person sees no more of it.
  Hypr-Do "hl.dsp.focus({ workspace = '$($on.hidden)' })"; $ms = Until 5 { (State 'hidden') -eq $hid -and (Shows) -like "$($on.hidden) at 0,0*" }; Check "$($Which): the one on the workspace that nobody saw is in its place when somebody goes there" ($ms -ge 0) "after $ms ms: $(State 'hidden'), and it was $hid"
  Hypr-Do "hl.dsp.focus({ workspace = '$($on.left1)' })"; $null = Until 5 { (Shows) -eq $shown }
  Note "$($Which): what the window manager counted" ((Noren-Says 'noren-monitors ' $Since | ForEach-Object { if ($_ -match 'T(\S+) .* count=(\d+) ') { "$($Matches[1]) $($Matches[2])" } }) -join ' | ')
}
try {
  Monitors-Make; Monitors-Desk 1920 1080; $desk = [Mon]::Now()
  # Nothing shows Windows beforehand what is left when they go. The first time that it sees a set of monitors it leaves down what it minimised, and every later time it brings that up again in 20 to 70 ms (monitors-why-1227-071330).
  Lay-Out; Start-It 'with three monitors'; Must 'set-up: a bar on each of the three' ((Until 60 { @(Bars).Count -eq 3 }) -ge 0) @(Bars).Count; $lua = "$data\home\.config\hypr\monitors.lua"; Must 'set-up: the user has a file for monitors' (Test-Path $lua) $lua
  $m = @(Hyprctl 'monitors' | ForEach-Object { $_ } | Sort-Object x); $called = @($m | ForEach-Object { $_.description }); Must 'set-up: each monitor has a name of its own' (@($called | Where-Object { $_ } | Select-Object -Unique).Count -eq 3) ($called -join ' ; ')
  $m0 = @($m | ForEach-Object { $_.activeWorkspace.id }); $on = [ordered]@{ left1 = $m0[0]; left2 = $m0[0]; hidden = $m0[0] + 1; middle1 = $m0[1]; dock = $m0[1]; right = $m0[2] }; $colours = '00B48246', '00FACE87', '00CBC0FF', '0000A5FF', '00578B2E', '00008CFF'; $i = 0 # hidden: on a workspace that its monitor does not show, as one of lane1's was (1227-0529-soft-long1, w13)
  foreach ($n in $on.Keys) { $null = Open-Tile $n $colours[$i++]; $null = Until 10 { Client-Of $tiles[$n].Handle }; $w = $on[$n]; Hypr-Do "hl.dsp.window.move({ window = '$(Its-Address $n)', workspace = '$w', follow = false })"; Must "set-up: '$n' is on workspace $w" ((Until 10 { (Client-Of $tiles[$n].Handle).workspace.id -eq $w }) -ge 0) (State $n) }
  To-The-Dock
  foreach ($n in 'right', 'middle1', 'left1') { Hypr-Do "hl.dsp.focus({ window = '$(Its-Address $n)' })"; Must "set-up: '$n' has the keyboard" ((Until 5 { (Keys-On) -eq $n }) -ge 0) (Keys-On) }
  $names = 'left1', 'left2', 'middle1', 'right'; $hid = At-Rest-State 'hidden'; $was = At-Rest-State $names; $shown = Shows; Note 'before' "$was; showing $shown"; Shot-All 'before'; Pause 4000 'for the first seconds of a session its start lies over every window (monitors-away-1227-070720)'; Shot-All 'before-4-s-later'

  # Twice our session is ended and started while they are away, as an update does it. First it is over before they go: Windows alone minimises what lay on them, and thirteen and fourteen left that down (monitors-away-1227-072826, -073000).
  # Then it sees them go, as at the KVM round on lane1: fifteen's first sets brought up what its user had put away (monitors-away-1227-070709). There Windows minimises some, or none, as Noren places windows at the same moment.
  foreach ($which in 'over before they went', 'ended while they were away') {
    $since = @(Noren-Says '.').Count
    if ($which -like 'over*') {
      $null = Say-To 'stop'; Must "$($which): the session is over" ((Until 60 { (Phase) -eq 'stopped' }) -ge 0) (Phase); Pause 2000 'Windows writes down where windows lie some time after they were moved'
      To-The-Other-PC $which; $ms = Until 10 { (Down) -match 'left2' -and (Down) -match 'middle1' }; Must "set-up: $($which): Windows has minimised what lay on the two that went" ($ms -ge 0) "after $ms ms: $(Down)"; Pause 1000 'whether it is all of them or, with the window that had the keyboard left up, all but one (monitors-away-1227-072151)'
    } else {
      To-The-Other-PC $which; $ms = Until 10 { $m = @(Hyprctl 'monitors' | ForEach-Object { $_ }); $m.Count -and -not @($m | Where-Object { $_.description -match 'LEFT|MIDDLE' }) }; Must "$($which): the session has seen them go" ($ms -ge 0) "after $ms ms"; Pause 4000 'as long as at the round on lane1'
      Note "$($which): down with the old session" (Down); $null = Say-To 'stop'; Must "$($which): the session is over" ((Until 60 { (Phase) -eq 'stopped' }) -ge 0) (Phase)
    }
    # The switch's own screen is none by its user's config: here the right one and the test machine's own, which is there when the others are not. A rule without a name reaches the shell's side only and not Noren (monitors-away-1227-072427).
    $gone = Down; $kept = [IO.File]::ReadAllBytes($lua); [IO.File]::AppendAllText($lua, "`n$(Rules $called[2], 'MSH HyperVMonitor' 'true')`n"); $new = @(Noren-Says '.').Count; Start-It 'while they are away'; Must "$($which): the screens that are left count for none" ((Until 30 { @(Noren-Says 'noren-monitors .*count=0 ' $new).Count }) -ge 0) (Shows)
    Pause 3000 'somebody is at the other PC for longer than a start takes'; Check "$($which): the new session leaves them as they are while there is no monitor" ((Down) -eq $gone) "$(Down), and it was $gone"; Back-Again $which; [IO.File]::WriteAllBytes($lua, $kept)
    if ((Until 10 { @(Hyprctl 'monitors' | ForEach-Object { $_ }).Count -eq 3 }) -lt 0) { Note "$($which): the file alone does not bring the third back" ([Desk]::Request($hyprPipe, "eval $(Rules $called[2] 'false')")) }; Judge-It $which $since
    if ($which -notlike 'over*') { break }
    # For the next round the desk is laid out by hand where this one left it otherwise.
    foreach ($n in $names) { if ([Mon]::IsIconic([IntPtr]$tiles[$n].Handle)) { $null = [Mon]::ShowWindow([IntPtr]$tiles[$n].Handle, 9) } }; foreach ($n in @($on.Keys | Where-Object { $_ -ne 'dock' -and -not [Mon]::IsIconic([IntPtr]$tiles[$_].Handle) })) { $w = $on[$n]; Hypr-Do "hl.dsp.window.move({ window = '$(Its-Address $n)', workspace = '$w', follow = false })" }
    To-The-Dock
    foreach ($n in 'right', 'middle1', 'left1') { Hypr-Do "hl.dsp.focus({ window = '$(Its-Address $n)' })"; $null = Until 5 { (Keys-On) -eq $n } }; $was = At-Rest-State $names; $shown = Shows; Note "after '$which', laid out for the next" "$was; showing $shown"
  }
} finally {
  $null = Say-To 'stop'; foreach ($n in @($tiles.Keys)) { Close-Tile $n }; try { Stood-Still } catch { "$_" }; Copy-Item "$data\home\.local\state\winmakase\logs" "$Out\profile" -Recurse -ErrorAction SilentlyContinue; Clean-Up
}
