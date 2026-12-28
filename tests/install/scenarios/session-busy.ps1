# Every processor is wanted all the time, as while something is built or a PC installs its updates: a start, a new bar, both keys that are a way out, and a stop. What each takes then, and that
# nothing of ours takes a slow answer for a dead program.
# Red means: on a busy PC a start gives up, a bar that is well is ended and started again, or whoever wants out waits and presses once more.
# Not in the gate, as it asks how long things take on a PC that is kept busy. Run it when the keeper's patience, the start or the stop change.
# Must have run: winmakase-session, winmakase-hypr, quickshell
. C:\kit\rig\session-tools.ps1
. C:\t\install\session.ps1
$gaveUp = 'did not come up|didn.t start|that failed|have not answered|started them again|bar and menu ended|did not answer|does not finish|it does not listen|TROUBLE|cut off|which is still there|has to wait'
function Lines { @(Get-Content $log).Count }
function Said-Since([int]$From) { @(Get-Content $log | Select-Object -Skip $From) -match $gaveUp }
function Start-Timed([string]$When, [int]$Max) { $r = Say-To 'start'; Must "it starts $When" ($r.code -eq 0) "exit $($r.code) after $($r.seconds) s"; Limit "a start $When" ([int]($r.seconds * 1000)) $Max }
# From the key until the taskbar is there and no program of ours is.
function Out-By([string]$Which, [int[]]$Keys, [string]$When) {
  # The taskbar is what somebody waits for. It has its room again when the lowest edge is what it was.
  Chord $Keys; $w = [Diagnostics.Stopwatch]::StartNew(); $first = Until 60 { (Taskbar-Seen) -and ((Edges) -split ' ')[3] -eq ($edges -split ' ')[3] }; $ours = [bool](Named (Ours) 'quickshell'); $ms = Until 60 { (Phase) -eq 'stopped' -and (Taskbar-Seen) -and (Edges) -eq $edges }; if ($ms -ge 0) { $ms = [int]$w.ElapsedMilliseconds }
  Check "Windows' taskbar is back before our bar has ended, after $Which $When" ($first -ge 0 -and $ours) "after $first ms, our bar still there: $ours"; Limit "$Which $When, until Windows is plain again" $ms 3000; Come-Back "after $Which $When"; Check 'and it was the key' ((Rec).why -match 'was pressed') (Rec).why
}
try {
  Lay-Out; Open-Mine; Start-Timed 'with nothing else to do' 8000; Check-Up 'with nothing else to do'; End-It 'with nothing else to do'
  Start-Load; $since = Lines
  Start-Timed 'on a busy PC' 8000; Check-Up 'on a busy PC'; Check-Hidden 'on a busy PC'; Spread | Out-Null; $was = Main-Ids
  # The keeper ends a bar that has not answered for 30 s, and stops when the window manager has not for 40.
  foreach ($n in 1, 2) { Check-Keys "on a busy PC, look $n"; Pause 22000 'the keeper looks once a second, and a bar that is taken for dead for 30 looks is ended' }
  Check 'after a minute of it the same programs run' ((Main-Ids) -eq $was) "$was; now $(Main-Ids)"
  End-It 'on a busy PC'; Check 'and nothing gave up or was ended' (-not (Said-Since $since)) ((Said-Since $since) -join ' | ')
  Start-It 'for Ctrl+Alt+Shift+Backspace on a busy PC'; Hide-One | Out-Null; Out-By 'Ctrl+Alt+Shift+Backspace' (0xA2, 0xA4, 0xA0, 0x08) 'on a busy PC'
  Start-It 'for Left Ctrl+Space+Escape on a busy PC'; Hide-One | Out-Null; Out-By 'Left Ctrl+Space+Escape' (0xA2, 0x20, 0x1B) 'on a busy PC'
  Stop-Load
} finally { Clean-Up }
