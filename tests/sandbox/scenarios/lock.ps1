# Somebody locks the PC with Win+L and signs in again: once as most do it, and once with the Windows key held down until the lock screen is up, and let go there. Our hook hears nothing on the lock screen, so it never hears that key go up.
# The keys for it come from the machine's own keyboard, from outside (Hand). Until 27 December only a person's own hand could try this, and it stood open on the list of every kit.
# It alone catches anything of ours that does not live through a lock screen: the bar, its room, the hook, or a key that counts as held afterwards. session-away and noren-hypr-win go to another desktop, which only stands for it.
# Red means: after the lock screen the bar or its room is gone, a window is elsewhere or has lost the keyboard, our keys do nothing, or the Windows key still counts as held, so that a plain 2 goes to the second workspace.
# Must have run: winmakase-session, winmakase-hypr, quickshell
# Takes long: a real install, and two sign-ins
. C:\kit\rig\session-tools.ps1
. C:\t\install\session.ps1
. C:\t\install\monitors.ps1
. C:\t\step4\tiles.ps1
function Keys-On { $h = (Front).Handle; $n = @($tiles.Keys | Where-Object { $tiles[$_].Handle -eq $h })[0]; if ($n) { $n } else { Say-Front (Front) } }
function Shown { (Hyprctl 'activeworkspace').id }
function Bar-Now { "$(@(Bars).Count) bar, $(Strip) px for it" }
function Lives { (Phase) -eq 'running' -and [bool][Desk]::Request($hyprPipe, 'j/monitors') -and @(Shell-Windows).Count -gt 0 }
function In-Ours { $f = Front; $f -and [int]$f.Process -in @(Ours | ForEach-Object Id) -and $f.Class -like 'Qt*' }
$names = 'one', 'two'
try {
  Lay-Out; Start-It 'before the lock screen'; Must 'set-up: the bar and its room' ((Until 60 { (Bar-Now) -eq '1 bar, 26 px for it' }) -ge 0) (Bar-Now)
  $ms = Until 60 { $l = Shell-Log; $l -and (Select-String -LiteralPath $l.FullName -Pattern 'omarchy idle \S+ service-ready' -Quiet) }; Must 'set-up: the shell has loaded all that it puts off' ($ms -ge 0) "after $ms ms"
  $null = Open-Tile 'one' '00B48246'; $null = Until 10 { Is-Tile 'one' }; $null = Open-Tile 'two' '00008CFF'; Must 'set-up: two tiles, and the second has the keyboard' ((Until 10 { (Is-Tile 'one') -and (Is-Tile 'two') -and (Keys-On) -eq 'two' }) -ge 0) "$(State $names); in front: $(Keys-On)"
  $was = At-Rest-State $names; Must 'set-up: on the first workspace' ((Shown) -eq 1) (Shown); Must 'set-up: no key is down' (-not @([Desk]::Held()).Count) (@([Desk]::Held()) -join ' ')

  foreach ($which in 'Win+L', 'Win+L, with the Windows key held into the lock screen') {
    if ($which -eq 'Win+L') { Hand 'lock' } else { Hand 'lock and hold'; Pause 1500 'a hand that is slow to let go'; Hand 'let go' }
    Pause 3000 'somebody is away for a moment'; Hand 'sign in'
    # Without it nothing below can be asked, and a session that did not live through the lock screen is what this is for.
    $ms = Until 10 { Lives }; Check "$($which): our session lives" ($ms -ge 0) "after $ms ms, $(Phase)"; if ($ms -lt 0) { break }
    $ms = Until 15 { (Bar-Now) -eq '1 bar, 26 px for it' -and (State $names) -eq $was -and (Keys-On) -eq 'two' }; $now = At-Rest-State $names; Shot "back-$(if ($which -eq 'Win+L') { 1 } else { 2 })"
    Check "$($which): the bar is there and has its room" ((Bar-Now) -eq '1 bar, 26 px for it') (Bar-Now); Check "$($which): both windows are where they were" ($now -eq $was) "after $ms ms: $now, and it was $was"; Check "$($which): the same window has the keyboard" ((Keys-On) -eq 'two') (Keys-On)
    Check "$($which): Windows counts no key as held" (-not @([Desk]::Held()).Count) (@([Desk]::Held()) -join ' ')
    # Ours keeps its own account of the Windows key. One that it still takes for held makes a chord of the next plain key.
    Chord 0x32; $ms = Until 2 { (Shown) -ne 1 }; Check "$($which): a plain 2 is a plain 2" ($ms -lt 0) "workspace $(Shown)"; if ((Shown) -ne 1) { [Desk]::Request($hyprPipe, "dispatch hl.dsp.focus({ workspace = '1' })") | Out-Null; $null = Until 5 { (Shown) -eq 1 } }
    Chord $super, 0x32; $there = Until 5 { (Shown) -eq 2 }; Chord $super, 0x31; $back = Until 5 { (Shown) -eq 1 -and (Keys-On) -eq 'two' }; Check "$($which): main key and 2, and 1 again" ($there -ge 0 -and $back -ge 0) "there after $there ms, back after $back ms, workspace $(Shown), in front: $(Keys-On)"
    Chord $super, 0x20; $up = Until 8 { In-Ours }; Shot "menu-$(if ($which -eq 'Win+L') { 1 } else { 2 })"; Chord 0x1B; $back = Until 5 { (Keys-On) -eq 'two' }; Check "$($which): the menu opens by its keys, and Escape gives the keyboard back" ($up -ge 0 -and $back -ge 0) "open after $up ms, back after $back ms, in front: $(Keys-On)"
  }
} finally {
  $null = Say-To 'stop'; foreach ($n in @($tiles.Keys)) { Close-Tile $n }; Copy-Item "$data\home\.local\state\winmakase\logs" "$Out\profile" -Recurse -ErrorAction SilentlyContinue; Clean-Up
}
