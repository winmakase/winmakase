# Not in the gate, as it has to end without a result. The rig's builder runs it before a change of what guest/rig.ps1 or run.ps1 make of the ground goes out.
# Shows that the rig sees a wrong ground: another program lies where the kit's hyprctl.exe was, and is run. All its checks are green, and still this has to end NOT A RESULT, "ground:",
# exit code 3. The program is gone again before the end, and the kit's file back, so only a look at the moment of its start can know.
$exe = (Get-Command hyprctl.exe)[0].Source; Check 'the kit''s hyprctl is there' (Test-Path $exe); $kept = [IO.File]::ReadAllBytes($exe); $when = [IO.File]::GetLastWriteTimeUtc($exe)
Copy-Item C:\Windows\System32\whoami.exe $exe -Force; & $exe | Out-Null; Check 'another program ran under its name' ($LASTEXITCODE -eq 0) "exit $LASTEXITCODE"
$w = [Diagnostics.Stopwatch]::StartNew(); $ms = Until 20 { @(Get-WinEvent -FilterHashtable @{ LogName = 'Security'; Id = 4688; StartTime = (Get-Date).AddMinutes(-2) } -ErrorAction SilentlyContinue | Where-Object { $_.Properties[5].Value -eq $exe }).Count }; Note 'Windows wrote it down' "after $ms ms, of $(@(Get-WinEvent -FilterHashtable @{ LogName = 'Security'; Id = 4688 } -ErrorAction SilentlyContinue).Count) starts in all"
Start-Sleep 1; [IO.File]::WriteAllBytes($exe, $kept); [IO.File]::SetLastWriteTimeUtc($exe, $when)
