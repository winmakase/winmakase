# Stop ends what the session started, and only that. Somebody may use the bash or the shell in our folder for themselves, before a session
# or during one, and those are theirs. What the session's own bash started has to go, though nobody is above it any more. Whose one is, the program above it says: a
# terminal of the user's stays open with what runs in it, also one that the session opened.
# Other builds: the glazewm.exe in it is a copy of sleep.exe, which only its name matters of.
# Red means: a stop ends a program that somebody runs for themselves, with what they had in it, or leaves something of ours running.
# Must have run: winmakase-session, winmakase-hypr, quickshell
. C:\kit\rig\session-tools.ps1
. C:\t\install\session.ps1
# The rig's own folder for what runs is in C:\t, which is away here. The user's shell would make it anew, with links in it that Clean-Up can't delete, and the kit would
# stay away, so that nobody could say whose keeper ran (session-theirs-1225-165415). Theirs is among their own things.
$env:XDG_RUNTIME_DIR = '/theirs/run'
$theirs = [Collections.ArrayList]@(); $sleep = 'git\usr\bin\sleep.exe'
# As from Explorer or a terminal: with this program's environment, which is the user's. No folder of ours is on its PATH, so a bash finds sleep only by its whole
# name: without it, bash says "command not found" and has ended before anything of ours was started (session-theirs-1224-222754).
function Take([string]$Program, [string]$Line) { $p = Start-Process $(if (Split-Path $Program -IsAbsolute) { $Program } else { "$app\$Program" }) $Line -PassThru -WindowStyle Hidden; $null = $p.Handle; $theirs.Add([pscustomobject]@{ name = "$(Split-Path $Program -Leaf) $($p.Id)"; process = $p }) | Out-Null }
function Check-Theirs([string]$When) { Pause 1000 'whatever would end them has done so by then'; $dead = @($theirs | Where-Object { $_.process.HasExited } | ForEach-Object name); Check "what the user started from our folder still runs $When, and what that started" ($theirs.Count -gt 0 -and $dead.Count -eq 0 -and (Sleeps 3003).Count -eq 1) "$($theirs.Count) started, ended: $($dead -join ', '), child of their bash: $((Sleeps 3003).Count)" }
function Own { $not = @($theirs | ForEach-Object { $_.process.Id }) + @(Sleeps 3003) + @(Sleeps 3005); @(Ours | Where-Object { $_.Id -notin $not }) }
# Their ids. What CIM gives has no Count in 5.1 when it is one alone, so "exactly one" was never true (session-theirs-1224-234042).
function Sleeps([int]$Seconds) { Get-CimInstance Win32_Process -Filter "Name='sleep.exe'" | Where-Object { $_.CommandLine -match "\b$Seconds\b" } | ForEach-Object { [int]$_.ProcessId } }
function Run-Long([int]$Long) {
  [Desk]::Request($hyprPipe, "dispatch hl.dsp.exec_cmd('bash -c `"sleep $Long; true`" & sleep $Long')") | Out-Null; $ms = Until 15 { (Sleeps $Long).Count -eq 2 }; $own = @(Own); $names = @($own | ForEach-Object ProcessName)
  Check "two programs that the session's own bash started run ($Long)" ($ms -ge 0) "$((Sleeps $Long).Count) after $ms ms"
  Check 'set-up: they count as the session''s own, like the keeper, the window manager and the shell' (@($own | Where-Object { $_.Id -in @(Sleeps $Long) }).Count -eq 2 -and 'winmakase-session' -in $names -and 'winmakase-hypr' -in $names -and 'quickshell' -in $names) (Ids $own)
}
# Stop promises that nothing of ours is left. Check-Back counts by folder, so the user's own would be in it.
function Check-Ended([string]$When, [int]$Seconds) { $ms = Until 5 { @(Own).Count -eq 0 }; Check "nothing of the session is left $When" ($ms -ge 0 -and (Sleeps $Seconds).Count -eq 0 -and [Outside]::Taskbar() -eq $bar) "$(Ids (Own)), taskbar $([Outside]::Taskbar()), before $bar" }
try {
  Lay-Out; Open-Mine; New-Item -ItemType Directory -Force C:\theirs | Out-Null
  [IO.File]::WriteAllText('C:\theirs\shell.qml', "import Quickshell`nShellRoot { }`n")
  # Setup writes down which folders bash sees, before anybody can run it. Every bash of ours that starts while one from before that runs would miss them.
  Start-It 'so that bash has its folders'; End-It 'before anybody uses it'; Take $sleep '3001'; Take 'git\usr\bin\bash.exe' '-c "/usr/bin/sleep 3003"'; Take 'qs\bin\quickshell.exe' '-p C:\theirs\shell.qml'; Until 10 { (Sleeps 3003).Count -eq 1 } | Out-Null; Check-Theirs 'before we start'
  Start-It 'with programs of the user''s from our folder'; Check-Theirs 'after the start'; Take $sleep '3002'; Take 'qs\bin\quickshell.exe' '-p C:\theirs\shell.qml'
  # As a terminal that the menu opens: a program of Windows' own, and in it one of ours.
  [IO.File]::WriteAllText('C:\theirs\terminal.cmd', "@cd > C:\theirs\where.txt`r`n@`"$app\$sleep`" 3005`r`n"); [Desk]::Request($hyprPipe, "dispatch hl.dsp.exec_cmd('C:/theirs/terminal.cmd')") | Out-Null; $ms = Until 15 { (Sleeps 3005).Count -eq 1 }; Must 'a program of ours runs in a terminal that the session opened' ($ms -ge 0) "$ms ms"
  Run-Long 2901; $r = Say-To 'stop'; Check 'stop' ($r.code -eq 0) "exit $($r.code): $($r.said -replace '\s+', ' ')"; Check-Ended 'after stop' 2901; Check-Theirs 'after stop'
  Check 'and the terminal goes on, with what runs in it' ((Sleeps 3005).Count -eq 1) "$((Sleeps 3005).Count)"
  # In a folder of ours it would keep the version on the disk for as long as it is open.
  $sits = "$(Get-Content C:\theirs\where.txt)".Trim(); Check 'in the user''s own folder, as in Omarchy' ($sits.TrimEnd('\') -eq $env:USERPROFILE) $sits; Sleeps 3005 | ForEach-Object { Stop-Process -Id $_ -Force }

  # Everything that could know what the session started is gone. Only the two are left, and stop still finds them.
  Start-It 'to be killed'; Run-Long 2902; $kill = @(Own | Where-Object { $_.ProcessName -match '^(winmakase|quickshell|bash)' } | ForEach-Object Id); [Outside]::EndAll([int[]]$kill); Until 5 { @(Own).Count -eq 2 } | Out-Null
  Check 'the two outlive the kill' ((Sleeps 2902).Count -eq 2) "$((Sleeps 2902).Count)"; $r = Say-To 'stop'; Check 'stop after the kill' ($r.code -eq 0) "exit $($r.code): $($r.said -replace '\s+', ' ')"; Check-Ended 'after the kill' 2902; Check-Theirs 'after the kill'

  # Two tilers would fight, so one of the user's own is a reason not to start. It isn't ended for that either.
  # It is known by its name, so anything that runs on will do.
  Copy-Item "$app\$sleep" C:\theirs\glazewm.exe; Copy-Item "$app\git\usr\bin\msys-*.dll" C:\theirs; Take 'C:\theirs\glazewm.exe' '3004'; Check-Theirs 'with a GlazeWM of the user''s'; $r = Say-To 'start'; Check 'it does not start beside a GlazeWM of the user''s' ($r.code -ne 0 -and $r.said -match 'GlazeWM is running') "exit $($r.code)"; Check-Theirs 'after that start'
} finally { (Sleeps 3003), (Sleeps 3005) | ForEach-Object { $_ } | ForEach-Object { Stop-Process -Id $_ -Force }; $theirs | ForEach-Object { try { $_.process.Kill() } catch { } }; Clean-Up }
