# A plugin that somebody has added, and that ends the bar as it is loaded. It may never stand between them and their desktop: it is switched off, they are told which, and the rest of their settings stays.
# Must have run: winmakase-session, winmakase-hypr, quickshell
. C:\kit\rig\session-tools.ps1
. C:\t\install\session.ps1
. C:\t\install\plugins.ps1
function Ends { @(Logged 'the bar and menu ended').Count }
try {
  Lay-Out; Open-Mine; $r = Say-To 'setup'; Check 'setup' ($r.code -eq 0) "exit $($r.code)"; New-Item -ItemType Directory -Force $config | Out-Null
  Make-Plugin 'test.good' 'Does Nothing' ''; Make-Plugin 'test.once' 'Ends At Once' 'Component.onCompleted: Qt.exit(3)' 'omarchy.background'

  Case 'a frozen first bar is gone before the retry without plugins' {
    Switch-On 'test.good'
    $start = In-Background 'start'
    $null = $start.Handle # Keep the exit code available in Windows PowerShell after the process ends.
    $ms = Until 60 { (Phase) -eq 'starting' -and (Rec).shell.id -and (Shell-Id) }
    $before = Rec
    Must 'the first bar is still starting' ($ms -ge 0 -and [Outside]::Hang($before.shell.id) -eq 0) "after $ms ms, bar $($before.shell.id)"
    $finished = $start.WaitForExit(210000)
    $after = Rec
    $code = if ($finished) { $start.ExitCode }
    $retry = [bool](Logged 'once more without the plugins')
    $hung = [bool](Logged 'bar was still there after 10 s')
    $detail = "start finished $finished, exit $(if ($null -eq $code) { 'missing' } else { $code }), keeper $($before.keeper.id) -> $($after.keeper.id), manager $($before.hypr.id) -> $($after.hypr.id), retry logged $retry, hung bar logged $hung"
    Check 'the same keeper and manager finish starting without the plugin' ($finished -and $code -eq 0 -and $before.keeper.id -eq $after.keeper.id -and $before.hypr.id -eq $after.hypr.id -and $retry -and $hung) "$detail, $(Ids (Ours))"
    Check 'only the replacement bar runs' (@(Shell-Id).Count -eq 1 -and (Shell-Id) -eq $after.shell.id -and $after.shell.id -ne $before.shell.id) "before $($before.shell.id), now $(Shell-Id)"
    Check-Off 'after the frozen first bar'
    Check-Up 'after the frozen first bar'
    End-It 'after the retry without plugins'
  }

  # Red here: one bad plugin leaves somebody without a bar and menu at every start, and nothing says which one it was.
  Case 'a plugin that ends the bar at once' {
    Switch-On 'test.good', 'test.once'; $r = Say-To 'start'; $first = $r.said -match 'once more without the plugins you added: '; $ms = Until 90 { (Logged 'without the plugins') -match 'Ends At Once' -and (Shell-Id) }
    Check 'a plugin that ends the bar at once does not keep the desktop away' ($r.code -eq 0 -and $ms -ge 0) "exit $($r.code) after $($r.seconds) s, $(if ($first) { 'in the first start' } else { "by the keeper after another $ms ms" })"
    Check 'and it is named' (@(Logged 'without the plugins' | Where-Object { $_ -match 'Does Nothing, Ends At Once|Ends At Once, Does Nothing' }).Count -eq 1) "$(@(Logged 'without the plugins')[-1])"
    $id = Shell-Id; $e = Ends; Pause 5000 'one that ends at once has ended by then'; Check 'and then the bar stays' ($id -and (Shell-Id) -eq $id -and (Ends) -eq $e) "$id, then $(Shell-Id)"; Check-Up 'after a plugin that ends it at once'; Check-Off 'after it'; End-It 'after a plugin that ends it at once'
  }
} finally { Keep-Logs; $r = Say-To 'remove'; Note 'remove at the end' "exit $($r.code)"; Clean-Up }
