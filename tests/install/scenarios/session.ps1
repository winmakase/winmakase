# winmakase start, status and stop on a machine with nothing but Windows, in the user's own folder: what a person would do in
# an ordinary day, and a shell that crashes.# Red means: the plain ordinary day doesn't work: check, start, the keys, an app from the menu, stop, and Windows as it was.
# Must have run: winmakase-session, winmakase-hypr, quickshell
. C:\kit\rig\session-tools.ps1
. C:\t\install\session.ps1
try {
  $ownBefore = Own-Places; Lay-Out; Open-Mine

  # The word that Noren wants on a real desktop. Without it here, every start below would be red.
  $r = As-Typed "$app\hypr\winmakase-hypr.exe"; Check 'this desktop counts as a real one, where Noren starts for nobody who does not say so' ($r.code -ne 0 -and $r.said -match 'moves every window') "exit $($r.code): $($r.said.Trim())"

  # Looking changes nothing.
  $r = Say-To 'check'; $noes = '(?m)^  NO  '; Check 'check says yes, and which sudo a script would find' ($r.code -eq 0 -and $r.said -notmatch $noes -and $r.said -match 'asks for sudo') (($r.said -split [char]10 | Where-Object { $_ -match '^  (NO|note)|sudo' }) -join ' ')
  $all = $r.said -match "note  $runsAsAdmin"; Check 'and whether this user''s programs all run as administrator, as in the Sandbox they do and at a person''s desk they do not' ($all -ne $isPerson) (($r.said -split [char]10 | Where-Object { $_ -match 'administrator' }) -join ' ')
  $s = Say-To 'status'; $t = Say-To 'stop'; Check 'status and stop before the first start find nothing' ($s.said -match 'not running' -and $t.code -eq 0 -and $t.said -match "isn't running" -and @(Ours).Count -eq 0 -and (Edges) -eq $edges) "$($s.code) $($t.code)"

  # Setup gives our commands their names. Without those nobody can ask the bar anything, and on a laptop a copy that was started like that waited
  # for a minute with the taskbar gone. Lay-Out makes them too, so one is taken away here.
  $ask = "$app\cmds\omarchy-shell.exe"; Rename-Item $ask 'away.exe'; $no = Say-To 'check'; $r = Say-To 'start'; Rename-Item "$app\cmds\away.exe" 'omarchy-shell.exe'
  Check 'and check says no to such a copy, in the way that was not there before' ($no.code -ne 0 -and $no.said -match "$noes.*is not set up") "exit $($no.code): $(($no.said -split [char]10 | Where-Object { $_ -match $noes }) -join ' ')"
  Check 'a copy that is not set up is refused at once, with what to type, and nothing is touched' ($r.code -ne 0 -and $r.said -match 'is not set up. Type this first' -and $r.seconds -lt 10 -and @(Ours).Count -eq 0 -and (Edges) -eq $edges -and [Outside]::Taskbar() -eq $bar) "exit $($r.code) after $($r.seconds) s"

  Start-It 'the first one'; Check-Up 'after start'; Shot 'started'
  Check 'set-up: programs were light before' ($look -ne '0') "$look"; Check 'Windows'' programs are dark, as the theme is' ((Look) -eq '0') "$(Look)"
  $r = Say-To 'status'; Check 'status names the three parts' ($r.said -match 'running since' -and $r.said -match 'keeper \d+' -and $r.said -match 'window manager \d+' -and $r.said -match 'bar and menu \d+' -and $r.said -notmatch 'NOT RUNNING') ''
  $r = Say-To 'monitors'; Check 'monitors names the one there is, and the line that has it left alone' ($r.code -eq 0 -and $r.said -match "$(Width)x$(Height) at 0,0" -and $r.said -match 'output = "desc:.+", disabled = true') ($r.said -replace '\s+', ' ')
  # Its own three programs. What the shell starts for a moment, such as bash, comes and goes.
  $three = { Ids (@(Ours) | Where-Object { $_.Name -match '^(winmakase-(session|hypr)|quickshell)$' }) }; $ids = & $three; $r = Say-To 'start'; Check 'start again finds it running and leaves it' ($r.code -eq 0 -and $r.said -match 'running already' -and (& $three) -eq $ids) "$ids, then $(& $three)"
  Check 'a window can be put away' (Hide-One); Give-Title 'from the start on'

  # What a person opens is their own, so it gets the environment of their sign-in and nothing of ours. The same program started
  # straight from the session shows that the difference can be seen.
  [Desk]::Request($hyprPipe, 'dispatch exec C:/probe/session.exe') | Out-Host; Until 10 { Probed 'session' } | Out-Null; $p = Probed 'session'
  Check 'a program started from the session itself sees the session' ($p -and $p.theirs.Count -ge 8 -and -not $p.path) $p.said
  Chord $super, 0x0D; Until 15 { Probed 'terminal' } | Out-Null; $p = Probed 'terminal'
  Check 'the terminal, by Super+Enter, sees only what a sign-in gives' ($p -and $p.theirs.Count -eq 0 -and $p.path) $p.said
  # Whether Ctrl+C is switched off is handed on from program to program, so one that ignores it shows that somebody above did that.
  Add-Type -OutputAssembly C:\probe\press.exe -OutputType ConsoleApplication -TypeDefinition 'using System.IO; class P { [System.Runtime.InteropServices.DllImport("kernel32")] static extern bool GenerateConsoleCtrlEvent(uint e, uint g); static void Main() { File.WriteAllText(@"C:\probe\pressed.txt", ""); GenerateConsoleCtrlEvent(0, 0); System.Threading.Thread.Sleep(3000); File.WriteAllText(@"C:\probe\ignored.txt", ""); } }'
  [Desk]::Request($hyprPipe, 'dispatch hl.dsp.exec_cmd(''C:/probe/press.exe'')') | Out-Null; $ms = Until 15 { Test-Path C:\probe\pressed.txt }; $end = Until 10 { -not (Get-Process press -ErrorAction SilentlyContinue) }; $ignored = Test-Path C:\probe\ignored.txt; $said = "started after $ms ms, ended after $end, ignored: $ignored"
  # The way the rig's -Person starts a program switches it off as well, before anything of ours has begun. Then there is nothing here to judge.
  Remove-Item C:\probe\pressed.txt, C:\probe\ignored.txt -ErrorAction SilentlyContinue; if ($isPerson) { As-Typed C:\probe\press.exe | Out-Null }
  if (Test-Path C:\probe\ignored.txt) { Note 'Ctrl+C is not judged' "it is off already in what the rig starts as this person; in what the session starts: $said" } else { Check 'Ctrl+C works in what the session starts' ($ms -ge 0 -and $end -ge 0 -and -not $ignored) $said }
  $done = [Threading.EventWaitHandle]::new($false, 'ManualReset', 'Local\WinmakaseMenuProbeDone')
  Opens 'the menu' { Chord $super, 0x20 }; Opens 'the list of apps' { Keys '{ENTER}' } # its first entry
  Keys 'environment probe'; Pause 500 'a person reads the line that is left'; Shot 'menu-app'; Keys '{ENTER}'; Until 10 { Probed 'menuapp' } | Out-Null
  $p = Probed 'menuapp'; Check 'an app from the menu sees only what a sign-in gives' ($p -and $p.theirs.Count -eq 0 -and $p.path) "$($p.said)"
  $menuPid = (Get-Process menuapp -ErrorAction SilentlyContinue).Id
  function Still-Open([string]$When) {
    Check "the app opened from the menu survives $When" ($menuPid -and (Get-Process menuapp -ErrorAction SilentlyContinue).Id -eq $menuPid) "process $menuPid"
  }
  Check-Icons

  # The shell dies in a crash, and the keeper brings it back.
  $id = Shell-Id; $ms = Till-Back { [Rough]::Crash($id) }
  Note 'a dump in this folder is meant to be there' "the scenario crashed the shell itself, process $id, to see it restarted"
  Check 'the shell crashes and returns with its strip' ($ms -ge 0 -and (Shell-Id) -and (Shell-Id) -ne $id -and (Strip) -gt 0) "back after $ms ms as $(Shell-Id), it was $id, strip $(Strip)"
  $line = @(Logged "ended, process $id") -join ' '; $dump = if ($line -match 'crash dump (.+?\.dmp)') { Get-Item $Matches[1] -ErrorAction SilentlyContinue }; Check 'the log has its exit code, and the dump that it names is there' ($line -match '0xC0000005' -and $dump.Length -gt 0) "$line, $($dump.Length) bytes"

  Still-Open 'a crash of the bar'
  # Omarchy's own way to restart it, which ends in good order.
  $id = Shell-Id; $ms = Till-Back { [Desk]::Request($hyprPipe, 'dispatch exec omarchy-restart-shell') }
  Check 'Omarchy''s command has the keeper do it, and there is one shell' ($ms -ge 0 -and (Logged 'somebody asked for a new bar') -and (Shell-Id) -ne $id -and @(Ours | Where-Object { $_.ProcessName -eq 'quickshell' }).Count -eq 1 -and @((Rec).restarts).Count -eq 1) "$ms ms, $(Ids (Ours)), restarts counted: $(@((Rec).restarts).Count)"
  # The shell's detailed log had every title and every notification in it. By now it has been started, started again after an end, and once more for Omarchy's command.
  Check-Untold 'with the shell that the keeper started again, and the one that Omarchy did'; Give-Title 'under the shell that Omarchy started'; Check-Untold 'under that one'
  $card = 'Zx odd card 4712'; [Desk]::Request($hyprPipe, "dispatch exec omarchy-notification-send '$card' 'and its text'") | Out-Null; Until 10 { [Holds]::In($data, $card) } | Out-Null; Note 'the text of a notification is in' ((@([Holds]::In($data, $card)) | Select-Object -First 8) -join ' | ')

  Still-Open 'a restart of the bar'
  $r = Say-To 'stop'; Check 'stop' ($r.code -eq 0) "exit $($r.code) after $($r.seconds) s"; Check-Back 'after stop'; Shot 'stopped'
  Still-Open 'a stop'
  $done.Set() | Out-Null
  $r = Say-To 'stop'; Check 'stop again finds nothing to do' ($r.code -eq 0 -and $r.said -match "isn't running") "exit $($r.code) after $($r.seconds) s"

  # The full log, which only somebody's own hand turns on. It also shows that the search above can see: there the title is in a file.
  Add-Content "$data\session.toml" 'full_logs = true'; Start-It 'with full logs'; Give-Title 'with full logs'
  Till-Back { [Desk]::Request($hyprPipe, 'dispatch exec omarchy-restart-shell') } | Out-Null; Give-Title 'with full logs, under the shell that Omarchy started'; $in = @([Holds]::In($data, $odd)); $r = Say-To 'status'; Check 'with full logs the title is in the log of either shell, and status says where' (@($in | Where-Object { $_ -match '^run\\quickshell\\.*log\.qslog$' }).Count -eq 2 -and $r.said -match 'full_logs is on.*run\\quickshell') "$($in -join ' | ')"
  # What somebody hands on to have a fault looked at, made while the logs beside it have the title in them.
  $r = Say-To 'report --yes'; Get-Item "$data\winmakase-report-*.zip" | Select-Object -Last 1 | ForEach-Object { Expand-Archive $_.FullName "$Out\report" -Force }; $has = @([Holds]::In("$Out\report", $odd)); Check 'a report has no title of a window in it' ($r.code -eq 0 -and (Test-Path "$Out\report\about.txt") -and $has.Count -eq 0) "$(@(Get-ChildItem "$Out\report" -Recurse -File).Count) files, in: $($has -join ' | ')"
  Check 'an opted-in report includes timings' ($r.said -notmatch 'Timing log is off' -and (Test-Path "$Out\report\shell-*.log") -and (Test-Path "$Out\report\hypr-*.log")) 'expected shell and hypr timing logs with profile = true in session.toml'
  $r = Say-To 'stop'; [IO.File]::WriteAllText("$data\session.toml", ([IO.File]::ReadAllText("$data\session.toml") -replace 'full_logs = true\s*')); Start-It 'without them again'; Check-Untold 'once the full logs are off again'; End-It 'without full logs'

  # The taskbar, hidden for as long as the session lasts.
  $once = { (Get-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\RunOnce -ErrorAction SilentlyContinue).WinmakaseTaskbar }
  $tray = { $h = Tray; if ($h) { [Desk]::Screen()[0].B - [Desk]::Describe($h).Y } else { 'no taskbar, so no' } }; $high = & $tray
  Start-It 'with the taskbar hidden'; Shot 'taskbar-hidden'
  # What counts is what a person sees: a window that is hidden before Windows has slid it down keeps the height it had.
  Until 5 { -not (Taskbar-Seen) } | Out-Null; Check 'the taskbar is out of the way, with a way back written down' (([Outside]::Taskbar() -band 1) -eq 1 -and -not (Taskbar-Seen) -and (Rec).taskbar -eq $bar -and (& $once) -match 'put-back') "state $([Outside]::Taskbar()), seen: $(Taskbar-Seen), before: $((Rec).taskbar), RunOnce: $(& $once)"
  End-It 'with the taskbar hidden'; Check 'the taskbar shows again' ((Until 5 { (Taskbar-Seen) -and (& $tray) -eq $high }) -ge 0 -and -not (& $once)) "seen: $(Taskbar-Seen), $(& $tray) of $high px, RunOnce: $(& $once)"
  Start-It 'to sign out with the taskbar hidden'; $line = & $once; Kill-Ours; Check 'the taskbar is still hidden when everything dies' (([Outside]::Taskbar() -band 1) -eq 1) "state $([Outside]::Taskbar())"
  Remove-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\RunOnce WinmakaseTaskbar -ErrorAction SilentlyContinue; Run-Line $line; $ms = Until 10 { [Outside]::Taskbar() -eq $bar }
  Check 'what Windows runs at the next sign-in brings it back' ($ms -ge 0) "$ms ms, state $([Outside]::Taskbar()), before $bar"
  # As long as that one is at work, status says so.
  $ms = Until 5 { $script:r = Say-To 'status'; $r.said -match 'cut off while it was running' }; Check 'status says that it was cut off' ($ms -ge 0) "after $ms ms: $(($r.said -split [char]10)[0])"; End-It 'after a sign-out'

  $omarchyFiles = @{}; foreach ($l in [IO.File]::ReadAllLines("$app\files.sha256")) { $f = $l.Substring(66).Replace('\', '/'); if ($f.StartsWith('omarchy/')) { $omarchyFiles[$f.Substring(8)] = $l.Substring(0, 64).ToUpperInvariant() } } # as they were packed
  $now = [Desk]::Hashes("$app\omarchy"); $bad = @($omarchyFiles.Keys | Where-Object { $now[$_] -ne $omarchyFiles[$_] }) + @($now.Keys | Where-Object { -not $omarchyFiles.ContainsKey($_) })
  Check "omarchy's files are unchanged" ($omarchyFiles.Count -gt 1000 -and $bad.Count -eq 0) "$($omarchyFiles.Count) files, $($bad.Count) differ $(($bad | Select-Object -First 5) -join ', ')"
  $new = @(Own-Places | Where-Object { $_ -notin $ownBefore -and $_ -notlike "$app*" -and $_ -notlike "$data*" }); [IO.File]::WriteAllLines("$Out\own-places.txt", $new); Note "new in the user's own folders and registry" "$($new.Count): $(($new | Select-Object -First 15) -join ' ')"
  $said = @(Get-Content $log | Where-Object { $_ -match 'Character Map|charmap|environment probe|C:/probe' }); Check 'no window title, key or argument is in the log' ($said.Count -eq 0) ($said -join ' | ')
} finally {
  if ($done) { $done.Set() | Out-Null; $done.Dispose() }
  Clean-Up
}
