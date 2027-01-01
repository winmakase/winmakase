# Windows is restarted while a session runs, and with "autostart on" it is there again in the morning, with no hand. Then a restart that an app calls off, because something in it isn't saved.
# Only on the rig's own machine, as a Sandbox is gone after a restart, and has no display after one that was called off.
# Takes long: Windows is restarted, and a second time it is stopped in the middle
# Wants a new Windows: each measurement needs an independent sign-in
# Runs 3 times: compare the median first bar frame with the three full checks on the previous build
# Must have run: winmakase-session, winmakase-hypr, quickshell
. C:\kit\rig\session-tools.ps1
. C:\t\install\session.ps1
. C:\t\install\restart.ps1
. C:\t\install\end.ps1
Add-Type -Namespace Win -Name Tell -MemberDefinition '[DllImport("user32")] public static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, IntPtr l, uint how, uint ms, out IntPtr r);'
if ($Part -eq 1) {
  try {
    Evening
    # Bare setup leaves profiling off. Opt in for the disposable guest's
    # next launch only after the ordinary evening checks have finished.
    Add-Content -LiteralPath "$data\session.toml" -Value "`r`nprofile = true" -Encoding ASCII
  } catch { Clean-Up; throw }
  Restart-Windows $keep
}
try {
  Morning; $ms = Until 120 { (Runs) -or (Message) -ne [IntPtr]::Zero }
  # Red here: somebody who asked for a start at sign-in finds plain Windows in the morning, or two of ours, or a message in the way.
  Must 'after a restart of Windows it comes up by itself' ([bool](Runs)) "$ms ms after this part began; log: $(Since-Evening 'signs out|cut off|sign-in|waited|did not answer|didn.t start')$(if ((Message) -ne [IntPtr]::Zero) { "; it says: $(Message-Text)" })"
  $line = @(Get-Content $log) -match ' Running$' | Select-Object -Last 1; if ($line -and $signIn) { Note 'from the sign-in until it runs' "$([int]([datetime]::ParseExact($line.Substring(0, 19), 'yyyy-MM-dd HH:mm:ss', $null) - $signIn).TotalSeconds) s" }
  $k = @(Ours | Where-Object { $_.ProcessName -eq 'winmakase-session' })[0]; $s = if ($k -and $signIn) { [math]::Round(($k.StartTime - $signIn).TotalSeconds, 1) }; Check 'Windows starts it with the sign-in, and not behind what stands in Run' ($null -ne $s -and $s -le 6) "$s s after it; what stands in Run came $([math]::Round(((Get-Item C:\probe\started.txt).CreationTime - $signIn).TotalSeconds, 1)) s after it"
  # Red here: a PC that loses its power later has a hidden taskbar and nobody to bring it back. Ours begins before Windows comes to RunOnce, and Windows then uses up the word that this session has left there.
  $ms = Until 20 { [bool](Get-ItemProperty $once -ErrorAction SilentlyContinue).WinmakaseTaskbar }; Check 'the word to put the taskbar back stands for the next sign-in' ($ms -ge 0) "$ms ms: $((Get-Item $once -ErrorAction SilentlyContinue).GetValueNames() -join ', ')"
  if (Test-Path C:\probe\look.txt) { Note 'how light or dark programs are was read' "$([math]::Round(((Get-Item C:\probe\look.txt).CreationTime - $signIn).TotalSeconds, 1)) s after the sign-in" }
  $r = Ranks; Check 'Windows ranks ours as what a user starts' (Are-AUsers $r) ($r -join '; '); if (-not (Are-AUsers $r)) { $ms = Until 120 { Are-AUsers (Ranks) }; Note 'and it does so later' "$ms ms on: $((Ranks) -join '; ')" }
  Check-Up 'after the restart'; Check-Hidden 'after the restart'; Check-Letters 'after the restart'; Shot 'morning'
  $n = @(Ours | Where-Object { $_.ProcessName -eq 'quickshell' }).Count; $k = @(Ours | Where-Object { $_.ProcessName -eq 'winmakase-session' }).Count; Check 'there is one of each, and no message is in the way' ($n -eq 1 -and $k -eq 1 -and (Messages) -eq 0) "$n bars, $k keepers $(if ((Messages) -gt 0) { Message-Text })"
  # Red here: whoever never asked for a start at sign-in has no taskbar after a restart of Windows, as ours was hiding it when Windows went down. What the new session found is what they would have.
  $found = @((Since-Evening 'reserved DISPLAY') -split ' / ' | Where-Object { $_ -match '\d windows' })[0]; Check 'Windows had its own taskbar again before ours began' ($found -match "reserved DISPLAY\d+ $([regex]::Escape($Kept.edges));") "$found; in the evening $($Kept.edges)"
  # Red here: whoever restarts Windows while ours runs, and never asked for a start at sign-in, has dark programs in plain Windows. As in kit ten's first signed build.
  $plain = if ("$(Get-Content C:\probe\look.txt -ErrorAction SilentlyContinue)" -match 'REG_DWORD\s+0x(\d)') { $Matches[1] } else { 'nothing there' }; Check 'and its programs were as light or dark as in the evening before ours began' ($plain -eq $Kept.look) "$plain, in the evening $($Kept.look), 0 is dark"

  # Save the sign-in launch before later starts replace shell.log and
  # removal takes the dated timings away. Keep the ordinary final logs too.
  $cold = Join-Path $Out 'sign-in'
  $null = New-Item -ItemType Directory -Force -Path $cold
  $shell = Shell-Log
  if ($shell) { Copy-Item -LiteralPath $shell.FullName -Destination "$cold\shell.log" }
  Copy-Item -LiteralPath $log -Destination "$cold\session.log"
  $profiles = @(Get-ChildItem "$data\home\.local\state\winmakase\logs\shell-*.log" -File -ErrorAction SilentlyContinue)
  foreach ($f in $profiles) { Copy-Item -LiteralPath $f.FullName -Destination $cold }
  if ($signIn) { Note 'sign-in clock' $signIn.ToString('o') }
  Note 'sign-in shell logs' "profile $($profiles.Name -join ', '), shell log $([bool]$shell)"

  # Red here: whoever stops a restart to save something is left without the window manager, the bar, or the windows of another workspace.
  Make-No; $script:mine = @(); Open-Lasting 4; $script:edges = $Kept.edges; $script:bar = $Kept.bar; $script:look = $Kept.look; $script:snaps = $Kept.snaps; Hide-One | Out-Null; $stays = 'winmakase-session|winmakase-hypr'; $was = Named-Ids $stays; $first = (Rec).shell.id
  Check 'set-up: this script is asked last of all' ([Win.Metric]::SetProcessShutdownParameters(0xFF, 0)); $no = Start-No '0x280'; $e = Restart-It
  Check 'set-up: Windows began a restart, was told no by an ordinary app, and called it off' ($e.seen -and $e.over -and @($e.heard | Where-Object what -eq 'asked').Count -ge 1 -and -not $no.HasExited) "$(@($e.heard).Count) lines"
  $now = Named-Ids $stays; $ms = Until 20 { (Phase) -eq 'running' -and (Strip) -gt 0 -and (Get-Process -Id (Rec).shell.id -ErrorAction SilentlyContinue) }
  Check 'after a restart that was called off the same window manager, keeper and bar run' ($now -eq $was -and $ms -ge 0 -and $first -and (Rec).shell.id -eq $first) "before: $was, bar $first; now: $now, bar $((Rec).shell.id) after $ms ms"
  Check-Up 'after a restart that was called off'; Check 'and nothing is said or counted against the bar' ((Message) -eq [IntPtr]::Zero -and @((Rec).restarts | Where-Object { $_ }).Count -eq 0) "restarts: $(@((Rec).restarts).Count)"; Note 'what the log says' ((Logged 'called off|started them again|back after') -join ' | ')
  $no.Kill()
  $accentKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Accent'
  $themeState = "$data\home\.local\state\winmakase"
  $accentFile = "$themeState\theme-apps\accent.json"
  function Accent-Values {
    $now = Get-ItemProperty $accentKey
    [Convert]::ToBase64String($now.AccentPalette) + '/' + $now.AccentColorMenu
  }
  $during = Get-ItemProperty $accentKey
  $savedAccent = [IO.File]::ReadAllBytes($accentFile)
  End-It 'after a restart that was called off'
  $plainAccent = Accent-Values

  # Recreate what a sign-out with an older keeper left behind, without a new session at sign-in.
  Set-ItemProperty $accentKey AccentPalette $during.AccentPalette -Type Binary
  Set-ItemProperty $accentKey AccentColorMenu $during.AccentColorMenu -Type DWord
  [IO.File]::WriteAllBytes($accentFile, $savedAccent)
  Must 'only the accent is left to restore' (!(Test-Path "$themeState\apps-look.json") -and (Accent-Values) -cne $plainAccent)
  $r = Say-To 'stop'
  Check 'stop restores the Windows accent even when the mode was already returned' ($r.code -eq 0 -and (Accent-Values) -ceq $plainAccent -and !(Test-Path $accentFile)) "exit $($r.code)"
  # Red here: whoever signs out and then removes it has dark programs for good. As Windows does it: the keeper is told, and then every program is ended. The stand-in would tidy up behind the keeper, for which a sign-out leaves it no time.
  Start-It 'before a sign-out'; Check 'set-up: programs are dark while it runs' ((Look) -eq '0' -and $look -ne '0') "$(Look), and the user has $look"; [Outside]::Hang((Named (Ours) 'winmakase-hypr').Id) | Out-Null; $heard = [IntPtr]::Zero
  Must 'the session changed the Windows accent and saved the original' ((Accent-Values) -cne $plainAccent -and (Test-Path $accentFile))
  $sentAt = Get-Date; $watch = [Diagnostics.Stopwatch]::StartNew()
  try {
    $sent = [Win.Tell]::SendMessageTimeoutW([Desk]::FindWindowW('WinmakaseKeeper', [NullString]::Value), 0x16, [IntPtr]1, [IntPtr]::Zero, 2, 8000, [ref]$heard)
    $returned = $watch.ElapsedMilliseconds
    $ms = Until 8 { (Phase) -eq 'stopped' }
    $mm = (Get-Item 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced').GetValue('MMTaskbarEnabled', 'absent')
    Check 'set-up: the keeper hears that the user signs out' ($ms -ge 0 -and (Logged 'the user signs out')) "after $ms ms: $(Phase), all displays $mm"
  } finally {
    # A failed set-up throws. Keep its deadline and result, but record a late response
    # and finish the simulated sign-out before remove tries to take away the run folder.
    try {
      if ($ms -lt 0) { $null = Until 12 { (Phase) -eq 'stopped' } }
      Note 'sign-out timing' "sent $($sentAt.ToString('HH:mm:ss.fff')), returned $sent in $returned ms, $(Phase) at $($watch.ElapsedMilliseconds) ms"
    } finally { Kill-Ours }
  }
  Check 'sign-out returned both Windows accent values before removal' ((Accent-Values) -ceq $plainAccent -and !(Test-Path $accentFile))

} finally { Close-Message; Keep-Logs; $r = Say-To 'remove'; Check 'remove, and it is not to start any more' ($r.code -eq 0 -and -not (At-SignIn)) "exit $($r.code), $(At-SignIn)"; Check 'and programs are as light or dark as in the evening once it is removed after a sign-out' ((Look) -eq $look) "$(Look), in the evening $look, 0 is dark"; Rig-Fonts -Back; Clean-Up }
