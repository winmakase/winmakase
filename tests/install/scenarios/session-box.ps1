# Explorer waits in a box of its taskbar, which we have hidden, and nobody can close it. Monitors that come back one after another bring it: "A toolbar is already hidden on this side of your screen" (lane1, 27 December, 09:31, 10:22, 14:39, 17:14).
# Red means: somebody's monitors come back and no program gets room on the screen any more, our bar neither, until Explorer is ended; or another box of Explorer's that they opened themselves is gone.
# Must have run: winmakase-session, winmakase-hypr, quickshell
. C:\kit\rig\session-tools.ps1
. C:\t\install\session.ps1
. C:\t\install\box.ps1
function Closed { @(Logged 'in a box of its hidden taskbar').Count }
# Two that people open themselves. Explorer has both, and they are of the same kind of window.
function Check-Others([string]$When) {
  foreach ($o in @('Run', 'FileRun'), @('Shut Down Windows', 'ShutdownWindows')) {
    $n = Closed; $before = @(Boxes); $null = (New-Object -ComObject Shell.Application).($o[1])(); $ms = Until 8 { Boxes | Where-Object { $_ -notin $before } }; $is = @(Boxes | Where-Object { $_ -notin $before }); if ($ms -lt 0) { Note "$($o[0]) $When" 'Explorer opened no box of its own for it'; continue }
    Start-Sleep 3; Check "$($o[0]) stays open $When" ($is -and (Boxes) -contains $is[0] -and (Closed) -eq $n) "opened after $ms ms, of $($is -join ', '); 3 s later: $((Boxes) -join ', ')"; Close-Boxes; $null = Until 5 { -not (Boxes) }
  }
}
try {
  Lay-Out; Open-Mine; $was = [Box]::Ask(4, 0)
  $held = Hold-Edge; $null = [Box]::Ask(10, 1); $ms = Until 8 { Boxes }; Start-Sleep 3; Must 'set-up: without us Explorer opens the box, and it stays' ($ms -ge 0 -and (Boxes)) "the edge was given: $held; after $ms ms, of $((Boxes) -join ', '); the setting $([Box]::Ask(4, 0))"
  Close-Boxes; $null = Until 5 { -not (Boxes) }

  # One that is open before the start. The other program keeps the edge all the time, so Explorer asks once more when it is told once more.
  $null = [Box]::Ask(10, 1); $ms = Until 8 { Boxes }; Must 'set-up: the box is open before the start' ($ms -ge 0) "after $ms ms"
  Start-It 'with the box open'; $ms = Until 10 { -not (Boxes) }; Check 'a start closes the box that was there' ($ms -ge 0) "after $ms ms: $((Boxes) -join ', ')"
  Start-Sleep 4; $n = Closed; Start-Sleep 4; Check 'and there is no circle of asking and closing' ((Closed) -eq $n -and -not (Boxes) -and @(Logged 'something else hides at the same edge').Count -eq 1) "$n closed, 4 s later $(Closed); open: $((Boxes) -join ', ')"
  Check-Others 'while the setting is gone'

  Free-Edge; $null = [Box]::Ask(10, 1); Start-Sleep 1; Check 'set-up: with the edge free Explorer has the setting' (([Box]::Ask(4, 0) -band 1) -eq 1) "$([Box]::Ask(4, 0))"; Check-Others 'while the taskbar hides'
  # The same in the middle of a session.
  $n = Closed; $held = Hold-Edge; $null = [Box]::Ask(10, 1); $ms = Until 10 { (Closed) -gt $n -and -not (Boxes) }; Check 'one that comes while it runs is closed' ($ms -ge 0) "the edge was given: $held; after $ms ms, $((Closed) - $n) closed; open: $((Boxes) -join ', ')"
  Free-Edge; End-It 'after the boxes'; Check 'and Explorer has the setting from before' ([Box]::Ask(4, 0) -eq $was) "$([Box]::Ask(4, 0)), before $was"
} finally { Free-Edge; Close-Boxes; Clean-Up }
