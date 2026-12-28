# A session treated badly: its parts hang, crash or are ended while it runs, and each time somebody has a working desktop again, ours or Windows' own. Ten cases, each from a plain desktop.
# Takes long: twelve sessions, one after the other
# Must have run: winmakase-session, winmakase-hypr, quickshell
. C:\kit\rig\session-tools.ps1
. C:\t\install\session.ps1
# No limit for how fast a machine is, which is the rig's Limit: whoever waits longer than this waits for a clock of ours. Kit eight waited 5 s for the bar to pass a word on and 9 s for it to quit.
function In-Time([string]$What, [int]$Ms) { Check "$What gives plain Windows back within 6 s" ($Ms -ge 0 -and $Ms -lt 6000) "$Ms ms" }
Add-Type -Namespace Place -Name Win -MemberDefinition '[DllImport("user32")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int t, uint f);'
function Cut-Off([string]$Verb, [string]$Step) { $from = if (Test-Path $log) { (Get-Item $log).Length } else { 0 }; $p = In-Background $Verb; $ms = [Cut]::At($log, $from, $Step, $p.Id, 60); $p.WaitForExit(5000) | Out-Null; Check "set-up: a $Verb is cut off at '$Step'" ($ms -ge 0) "after $ms ms, $(Phase), $(Ids (Ours))" }
try {
  # A stand-in for a game. It fills the screen, in front of all others, and goes small when it loses the front. Built before the kit's places, where its source is, are taken away.
  New-Item -ItemType Directory -Force C:\game | Out-Null; & C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe /nologo /target:winexe /out:C:\game\game.exe C:\t\port\Game.cs | Out-Host; Must 'set-up: there is a stand-in for a game' (Test-Path C:\game\game.exe) 'C:\game\game.exe'
  Lay-Out; Open-Mine

  # Red here: every key is dead and every window of another workspace is gone, for good. As long as it hangs every chord is swallowed and nothing happens, so nobody can ask for anything.
  Case 'the window manager hangs' {
    Start-It 'to have the window manager hang'; Hide-One | Out-Null; $did = [Outside]::Hang((Named (Ours) 'winmakase-hypr').Id); Check 'set-up: the window manager hangs' ($did -eq 0) "status $did"; $ms = Until 90 { (Message) -ne [IntPtr]::Zero }; $text = Message-Text
    Check 'with a window manager that hangs, somebody is told and has plain Windows again' ($ms -ge 0 -and $text -match 'stopped answering') "after $ms ms: $text"; Come-Back 'after the window manager hung'
  }
  # Red here: the windows of the other workspaces are gone with the window manager.
  Case 'the window manager is ended' {
    Start-It 'to end the window manager'; Spread | Out-Null; Stop-Process -Id (Named (Ours) 'winmakase-hypr').Id -Force; $ms = Until 20 { (Message) -ne [IntPtr]::Zero }
    Check 'a window manager that ended is told of on the screen' ($ms -ge 0) "$ms ms: $(Message-Text)"; Come-Back 'after the window manager was ended, with windows on three workspaces'
  }
  # Red here: the message about it comes over a game, or somewhere among the windows under it, and throws the game off the screen for as long as it is there. League left for 4 s on lane1, 25 December 2026, though it was in
  # front and nobody took that from it. What it bears is a message straight behind it (message-try-1.txt of that day), so that is asked here: the stand-in for a game doesn't mind either. It is an ordinary window here, as kit eight's message lay over that one, and behind one that is always on top.
  Case 'the window manager is ended beside a game' {
    $game = Start-Process C:\game\game.exe "$Out\game.txt 0 0 $(Width) $(Height) none" -PassThru; try {
      # Windows doesn't always give the front to a program that a script starts, 1 time in 28 (session-rough-1226-183726). Then somebody clicks on it.
      $is = Until 5 { (Front).Class -eq 'GameStandIn' }; if ($is -lt 0) { Click ((Width) - 200) ([int]((Height) / 2)); $is = Until 5 { (Front).Class -eq 'GameStandIn' } }; [Place.Win]::SetWindowPos([IntPtr](Front).Handle, [IntPtr]-2, 0, 0, 0, 0, 0x13) | Out-Null
      $null = In-Background 'start'; $up = Until 60 { (Phase) -eq 'running' }; $f = Front; Must 'set-up: the session runs beside a game that is in front and fills the screen' ($is -ge 0 -and $up -ge 0 -and $f.Class -eq 'GameStandIn' -and $f.W -eq (Width) -and $f.H -eq (Height)) "game after $is ms, session after $up ms, in front $(Say-Front $f) $($f.W)x$($f.H)"
      Stop-Process -Id (Named (Ours) 'winmakase-hypr').Id -Force; $ms = Until 20 { (Message) -ne [IntPtr]::Zero }; Pause 1000 'whoever minds the message has minded it by then'; $f = Front; $at = (Message).ToInt64()
      $order = @([Desk]::Visible() | Where-Object { $_.W -gt 1 -and $_.H -gt 1 -and -not [Rough]::Cloaked($_.Handle) }); $nth = [array]::IndexOf(@($order | ForEach-Object { [long]$_.Handle }), $at)
      Check 'the message comes straight behind a game' ($ms -ge 0 -and $nth -gt 0 -and $order[$nth - 1].Class -eq 'GameStandIn') "after $ms ms; from the top down: $(@($order | Select-Object -First 8 | ForEach-Object Class) -join ', ')"
      Check 'and that one stays in front, as big as it was' ($f.Class -eq 'GameStandIn' -and $f.W -eq (Width) -and $f.H -eq (Height)) (Say-Front $f)
    } finally { $game.Kill(); $game.WaitForExit() }
    $m = [Desk]::Describe([IntPtr]$at); $ms = Until 5 { [Desk]::At($m.X + $m.W / 2, $m.Y + $m.H / 2).Handle -eq $at }; Check 'when the game has gone, the message can be read' ($ms -ge 0) "$ms ms, there is $(Say-Front ([Desk]::At($m.X + $m.W / 2, $m.Y + $m.H / 2)))"; Come-Back 'after the window manager was ended beside a game'
  }
  # Red here: one crash costs somebody their bar for the day, or a bar that can't stay comes and goes for ever. Six ends in ten minutes are one too many. Whoever asks for the bar then gets it all the same.
  Case 'the bar ends six times' {
    Start-It 'to end the bar six times'; $back = @(); $had = @(Logged 'bar and menu are back').Count
    foreach ($n in 1..6) { $id = Shell-Id; Stop-Process -Id $id -Force; if ($n -lt 6) { $back += Until 40 { (Shell-Id) -and (Shell-Id) -ne $id -and (Strip) -gt 0 -and @(Logged 'bar and menu are back').Count -ge $had + $n } } }
    Check 'a bar that ended is back, five times' (@($back | Where-Object { $_ -lt 0 }).Count -eq 0) "$($back -join ' ') ms"; $ms = Until 20 { Logged 'so they stay away' }; Pause 3000 'a seventh would be there by then'; $p = @(Ours)
    Check 'the sixth time it is left alone, the windows are still ours, and Windows'' own taskbar is there' ($ms -ge 0 -and -not (Named $p 'quickshell') -and (Named $p 'winmakase-hypr') -and (Phase) -eq 'running' -and (Taskbar-Seen)) "$(Ids $p), Windows' taskbar seen: $(Taskbar-Seen)"
    Check 'and that is said on the screen and by status' ((Message) -ne [IntPtr]::Zero -and (Say-To 'status').said -match 'no longer restarted') ''; Close-Message
    Start-Process "$app\winmakase-session.exe" restart-bar; $ms = Until 40 { (Strip) -gt 0 -and (Shell-Id) }; Check 'whoever asks for a new bar then gets one' ($ms -ge 0) "$ms ms, $(Shell-Id), strip $(Strip)"; End-It 'after six ends of the bar'
  }
  # Red here: after a start that was cut off, as when the PC loses its power, the next one doesn't clear up, and the taskbar stays gone.
  Case 'a start is cut off' { Cut-Off 'start' 'taskbar is out of the way'; Start-It 'after a start that was cut off'; Check-Up 'after a start that was cut off'; End-It 'after a start that was cut off' }

  # Red here: after a crash of Explorer Windows' taskbar lies over ours, or the bar covers windows. The terminal it was typed in is closed before it is up. Then Explorer crashes, and Windows brings it back with a taskbar.
  Case 'Explorer crashes' {
    $console = Start-Process cmd.exe "/k $cli start" -PassThru; $ms = Until 60 { Named (Ours) 'winmakase-hypr' }; $console.Refresh(); [Rough]::PostMessageW($console.MainWindowHandle, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; $shut = Until 10 { $console.HasExited }
    $up = Until 60 { (Phase) -eq 'running' }; Must 'closing the terminal in the middle of a start changes nothing' ($ms -ge 0 -and $shut -ge 0 -and $up -ge 0) "window manager after $ms ms, terminal gone after $shut ms, up $up ms later"
    Close-Message; Check-Hidden 'before Explorer crashes'; Hide-One | Out-Null; Crash-Explorer 'the one of this desktop'; Check-Hidden 'after a crash of Explorer'; Check-Up 'after a crash of Explorer'; End-It 'after a crash of Explorer'
  }

  # Red here: whoever stops Winmakase while its bar hangs is told that everything is as it was, and Windows' taskbar hides by itself from then on. Every word to Explorer goes through our shell while
  # that runs, and when nobody answers what comes back looks like a taskbar that is always there.
  Case 'the bar hangs at a stop' {
    Start-It 'to stop it with a bar that hangs'; $did = [Outside]::Hang((Shell-Id)); Check 'set-up: the bar hangs' ($did -eq 0) "status $did"; $r = Say-To 'stop'; Check 'stop with a bar that hangs' ($r.code -eq 0) "exit $($r.code)"; In-Time 'a stop with a bar that hangs' ([int]($r.seconds * 1000)); Check-Back 'with a bar that hangs'
    Check 'and the log says that the bar hung' ([bool](Logged 'did not answer for 2 s')) "$(@(Logged 'did not answer|has to wait')[-1])"
    $line = "$(@(Logged 'looked at, as')[-1])"; Check 'and says in one line what the stop looked at' ($line -match 'as it was asked to stop: programs of ours 0; taskbar always there, it was always there; room \S+ (\d+ \d+ \d+ \d+), it was \S+ \1; of \d+ windows 0 hidden or off the screen, 0 see-through') $line
  }
  # Red here: whoever wants out while the bar hangs presses the key and nothing happens, or has their windows back and no taskbar. Until 25 December 2026 that stayed so: the keeper stood still in the stop.
  foreach ($way in @{ name = 'Ctrl+Alt+Shift+Backspace'; press = 0xA2, 0xA4, 0xA0, 0x08 }, @{ name = 'Left Ctrl+Space+Escape'; press = 0xA2, 0x20, 0x1B }) {
    Case "the bar hangs, and $($way.name)" {
      Start-It "for $($way.name) with a bar that hangs"; Hide-One | Out-Null; $did = [Outside]::Hang((Shell-Id)); Check 'set-up: the bar hangs' ($did -eq 0) "status $did"; Chord $way.press; $ms = Until 30 { (Taskbar-Seen) -and (Edges) -eq $edges -and -not (Named (Ours) 'quickshell') }; In-Time "$($way.name) with a bar that hangs" $ms
      Come-Back "after $($way.name) with a bar that hangs"; Check 'and it was the key' ((Rec).why -match 'was pressed') (Rec).why
    }
  }
  # Red here: the same when it is Explorer that hangs. Then nobody can put the taskbar back, and the stop has to say so and leave it to the next one.
  Case 'Explorer hangs at a stop' {
    Start-It 'to stop it while Explorer hangs'; $id = Taskbar-Of; $did = [Outside]::HangFor($id, 90000); Check 'set-up: Explorer hangs' ($did -eq 0) "status $did"
    try { $r = Say-To 'stop' } finally { [Outside]::Wake($id) | Out-Null }
    $ms = Until 10 { [Outside]::Taskbar() -eq $bar }; Check 'a stop while Explorer hangs puts the taskbar back or says that it couldn''t' ($ms -ge 0 -or ($r.code -ne 0 -and "$((Rec).trouble)" -match 'taskbar may not be as it was')) "exit $($r.code), the setting is $([Outside]::Taskbar()) and was $bar, trouble: $((Rec).trouble)"
    End-It 'once Explorer goes on'
  }
} finally { Clean-Up }
