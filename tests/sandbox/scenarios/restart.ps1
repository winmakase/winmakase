# A scenario that goes on after a restart of Windows, as the rig offers it. No shell is needed.
# Not in the gate, as it judges the rig and no kit. publish.ps1 lets no rig out without a green one since tests/sandbox last changed.
# Must have run: nothing of the kit, it judges the rig itself
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'; $boot = { (Get-CimInstance Win32_OperatingSystem).LastBootUpTime }
if ($Part -eq 1) {
  [IO.File]::WriteAllText('C:\t\run\before.txt', 'written before'); $null = New-ItemProperty $key 'rig restart' -Value 'charmap.exe' -Force; Start-Process notepad.exe
  $ms = Until 15 { Get-Process notepad -ErrorAction SilentlyContinue }; Check 'set-up: a program runs, and another one starts with Windows from now on' ($ms -ge 0) "$ms ms"
  Check 'a check from before the restart counts' $true 'part 1'; $ranks = [Rank]::Of((Get-Process notepad)[0].Id)
  Start-Load; Pause 3000 'so long it is measured'; Stop-Load
  Restart-Windows @{ boot = (& $boot).ToString('o'); word = 'kept'; rank = $ranks }
}
Check 'what started with Windows is not ended by the rig' ([bool](Until 40 { Get-Process charmap -ErrorAction SilentlyContinue })) ''
$since = & $boot; Check 'Windows was restarted' ($since -gt ([datetime]::Parse($Kept.boot)).AddSeconds(20)) "it runs since $($since.ToString('HH:mm:ss')), before since $(([datetime]::Parse($Kept.boot)).ToString('HH:mm:ss'))"
Check 'what the scenario gave along is there' ($Kept.word -eq 'kept') $Kept.word
Check 'its checks from before are there, once' (@($checks | Where-Object { $_.name -like 'a check from before*' }).Count -eq 1) "$($checks.Count) checks so far"
Check 'a file from before is there, and the session is not a fresh one' ((Get-Content C:\t\run\before.txt -ErrorAction SilentlyContinue) -eq 'written before') ''
Check 'the program from before is gone' (-not (Get-Process notepad -ErrorAction SilentlyContinue)) ''
$ms = Until 40 { Get-Process charmap -ErrorAction SilentlyContinue }; $p = @(Get-Process charmap -ErrorAction SilentlyContinue)[0]
Check 'what starts with Windows has started, and when is known' ($p -and $signIn -and $p.StartTime -gt $signIn) "$(if ($p) { "$([math]::Round(($p.StartTime - $signIn).TotalSeconds, 1)) s after the sign-in, which was $([math]::Round(($signIn - $since).TotalSeconds, 1)) s after the start" })"
# What Windows itself starts at a sign-in is the measure.
$its = [Rank]::Of($p.Id); $q = Start-Process notepad.exe -PassThru; $ours = [Rank]::Of($q.Id); Check 'what a scenario starts ranks as what a user starts, before the restart and after it' ($its -eq $ours -and $its -eq $Kept.rank) "started by Windows: $its; by the scenario before: $($Kept.rank), after: $ours. The rig came with $rankWas"
$q, $p | Stop-Process -Force; Remove-ItemProperty $key 'rig restart'
Start-Load; Pause 3000 'so long it is measured'; Stop-Load; Check 'a load can be had before the restart and after it' (@($checks | Where-Object { $_.name -eq 'the load held' }).Count -eq 2) "$(@($checks | Where-Object { $_.name -eq 'the load held' }).Count) loads were measured, of 2"
