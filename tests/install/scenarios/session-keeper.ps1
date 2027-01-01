# The keeper looks after everything else of ours, and only the window manager looks after it. What is left when it ends, what a start then does, and which way out works without it.
# Red means: the keeper is gone, and somebody sits without a taskbar, or without the windows of another workspace, or finds a start and a stop at each other.
# Must have run: winmakase-session, winmakase-hypr, quickshell
. C:\kit\rig\session-tools.ps1
. C:\t\install\session.ps1
# What somebody has in front of them, in one line.
function What-Is-Left { "$(Ids (Ours)); bar $(Strip) px high; Windows' taskbar seen: $(Taskbar-Seen), its setting $([Outside]::Taskbar()); of $($mine.Count) windows $(@($mine | Where-Object { Is-Away $_ }).Count) out of sight; told: $((Message) -ne [IntPtr]::Zero); the record says $(Phase)" }
function Plain { -not @(Ours | Where-Object { $_.ProcessName -match '^(winmakase-hypr|quickshell)$' }) -and (Taskbar-Seen) -and (Edges) -eq $edges -and -not @($mine | Where-Object { Is-Away $_ }) }
function Taskbar-Displays {
  $advanced = Get-Item 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced' -ErrorAction Stop
  if ($advanced.GetValueNames() -notcontains 'MMTaskbarEnabled') { return 'absent' }
  "$($advanced.GetValueKind('MMTaskbarEnabled')) $($advanced.GetValue('MMTaskbarEnabled'))"
}
try {
  Lay-Out; Open-Mine
  $originalDisplays = Taskbar-Displays

  Case 'the session record cannot be read' {
    Start-It 'before holding the session record'
    $held = [IO.File]::Open($record, 'Open', 'Read', 'None')
    try { $r = Say-To 'stop' } finally { $held.Dispose() }
    Check 'stop reports that it cannot read the record' ($r.code -ne 0 -and $r.said -match 'session.json' -and $r.said -notmatch "isn't running") "exit $($r.code), $($r.said)"
    End-It 'with the record readable again'
  }

  # Red here: nobody looks after the session any more, and nothing says so.
  Case 'it ends' {
    Start-It 'to end the keeper'; $profile1 = (Get-ItemProperty 'HKCU:\Control Panel\Desktop').DockMoving; Must 'set-up: Windows snaps before we run' ($snaps -eq 1) "$snaps, in the profile '$profile1'"; Check 'Windows snaps no window while we run, and the profile does not have that' ([Outside]::Snaps() -eq 0 -and $profile1 -ne '0') "$([Outside]::Snaps()), in the profile '$profile1'"
    Check 'no second taskbars even when a display comes back later' ((Taskbar-Displays) -eq 'DWord 0') "before $originalDisplays, now $(Taskbar-Displays)"
    Spread | Out-Null; Kill-Keeper | Out-Null; $ms = Until 30 { Plain }; Limit 'plain Windows is back, with every window' $ms 3000; Until 5 { (Message) -ne [IntPtr]::Zero } | Out-Null; $text = Message-Text
    Check 'the all-displays setting survives a dead keeper' ((Taskbar-Displays) -eq $originalDisplays) "before $originalDisplays, now $(Taskbar-Displays)"
    Check 'and the screen says what happened' ($text -match '^The part of Winmakase that watches over the others ended unexpectedly, so Winmakase was stopped\.\s+winmakase start starts it again, and winmakase report collects what is needed for a bug report\.\s*\|\s*$') $text; Come-Back 'after the keeper was ended'
  }

  # Red here: whoever types "winmakase start" as soon as the keys are dead gets a session that the end of the last one takes down again, or one with "Winmakase was stopped" over it. Who comes first is another one each time.
  Case 'it ends, and somebody starts it again at once' {
    # In the middle of the race: at once and half a second later were green each time as well, 66 of 66 on 26 December 2026.
    Start-It "to end the keeper 150 ms before the next start"; Kill-Keeper | Out-Null; Pause 150 'a hand is about that fast'; $r = Say-To 'start'; $id = (Rec).keeper.id; $ms = Until 5 { (Message) -ne [IntPtr]::Zero }
    $keepers = @(Ours | Where-Object { $_.ProcessName -eq 'winmakase-session' }); Check "a start 150 ms after the keeper ended gives a whole session" ($r.code -eq 0 -and (Phase) -eq 'running' -and (Rec).keeper.id -eq $id -and (Named (Ours) 'quickshell') -and (Strip) -gt 0) "exit $($r.code) after $($r.seconds) s; $(What-Is-Left)"
    Check 'and nothing on the screen says that it was stopped' ($ms -lt 0 -and $keepers.Count -eq 1) "$($keepers.Count) keepers$(if ($ms -ge 0) { ", after $ms ms: $(Message-Text)" })"; Close-Message; End-It "after a start 150 ms behind the keeper's end"
    Check 'a restart behind a dead keeper does not adopt our zero' ((Taskbar-Displays) -eq $originalDisplays) "before $originalDisplays, now $(Taskbar-Displays)"
  }

  # Red here: with nobody left who could put anything back by itself, the way out in the Start menu doesn't do it either.
  Case 'it ends together with the window manager' {
    Start-It 'to end both'; Spread | Out-Null; $both = @(Ours | Where-Object { $_.ProcessName -match '^winmakase-(session|hypr)$' }).Id; [Outside]::EndAll([int[]]$both); Pause 3000 'whoever would still do something by itself has done it'; Note 'what is left with neither' (What-Is-Left)
    End-It 'with neither the keeper nor the window manager'
  }

  # Red here: whoever wants out while the keeper stands still has their windows back and no taskbar, and no program of ours that would bring it back. No limit for how fast a machine is, which is the rig's Limit:
  # whoever waits longer than this waits for a clock of ours. "winmakase stop" of kit eight waited 40 s for a word from a keeper that hung.
  Case 'it hangs, and Ctrl+Space+Escape' {
    Start-It 'to have the keeper hang'; Spread | Out-Null; $did = [Outside]::Hang((Rec).keeper.id); Check 'set-up: the keeper hangs' ($did -eq 0) "status $did"; Chord 0xA2, 0x20, 0x1B; $first = Until 10 { -not @($mine | Where-Object { Is-Away $_ }) }; $ms = Until 20 { Plain }
    Check 'Ctrl+Space+Escape gives plain Windows back within 8 s, beside a keeper that hangs' ($ms -ge 0 -and $first + $ms -lt 8000) "the windows after $first ms, the rest $ms ms later; $(What-Is-Left)"; Check 'and the record says that it was the key, beside a keeper that hangs' ((Rec).why -match 'was pressed') (Rec).why; if ($ms -ge 0) { Come-Back 'after the key beside a keeper that hangs' }
    Check 'the panic key restores the all-displays setting' ((Taskbar-Displays) -eq $originalDisplays) "before $originalDisplays, now $(Taskbar-Displays)"
  }
  Case 'it hangs, and a stop' {
    Start-It 'to have the keeper hang again'; Spread | Out-Null; $did = [Outside]::Hang((Rec).keeper.id); Check 'set-up: the keeper hangs again' ($did -eq 0) "status $did"; $r = Say-To 'stop'
    Check 'winmakase stop gives plain Windows back within 8 s, beside a keeper that hangs' ($r.code -eq 0 -and $r.seconds -lt 8 -and (Plain)) "exit $($r.code) after $($r.seconds) s; $(What-Is-Left)"; Check-Back 'after a stop beside a keeper that hangs'
  }

  # Red here: the program that stops the rest of the session at the key comes before a keeper that is well, which then takes the key for somebody's stop. Or it takes down the session that somebody has started meanwhile.
  Case 'the key, and a start at once' {
    Start-It 'to press the key and start again'; Chord 0xA2, 0x20, 0x1B; $null = Until 10 { (Phase) -ne 'running' }; $r = Say-To 'start'; $id = (Rec).keeper.id; Pause 4000 'whoever still stops the old one has done it by then'
    Check 'a start straight after the key gives a session that stays' ($r.code -eq 0 -and $id -and (Phase) -eq 'running' -and (Rec).keeper.id -eq $id -and (Named (Ours) 'quickshell') -and (Strip) -gt 0) "exit $($r.code) after $($r.seconds) s; $(What-Is-Left)"; $line = "$(@(Logged 'putting everything back')[-1])"; Check 'and a keeper that is well has it from the key itself' ($line -match 'was pressed') $line
    Check 'and nothing on the screen tells of a breakdown' ((Message) -eq [IntPtr]::Zero) "$(if ((Message) -ne [IntPtr]::Zero) { Message-Text })"
    # Red here: whoever wants out looks at a desktop without a taskbar until our bar has ended, 8 s on a busy PC.
    $order = @(Logged 'asked Windows to show the taskbar|ask the bar and menu to quit' | Select-Object -Last 2)
    Check 'Windows is asked to show the taskbar before our bar is asked to end' ($order.Count -eq 2 -and $order[0] -match 'show the taskbar' -and $order[1] -match 'to quit') ($order -join ' | ')
    End-It 'after a start straight behind the key'
  }
} finally { Clean-Up }
