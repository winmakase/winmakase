# What the shell keeps on the disk: no window title, no word of a notification, no argument of a command, unless --detailed-logs asks for it. A small config does what
# the shell warns of while a window and a toast come, each with a word of its own. With --detailed-logs the same search must find some of them, or it sees nothing.
# It alone catches a window title, the words of a notice or the arguments of a command on the disk.
# Must have run: quickshell, winmakase-hypr
. C:\t\port\Signals.ps1; Add-Type -Path C:\t\port\Keyboard.cs
End-All quickshell; Start-Hypr | Out-Host
New-Item -ItemType Directory -Force C:\t\run\private | Out-Null; Copy-Item C:\t\port\private\shell C:\t\run\private -Recurse -Force; $env:WINMAKASE_PROFILE = '1'; $env:XDG_STATE_HOME = 'C:\t\run\state-private'; $path = $env:OMARCHY_PATH; $env:OMARCHY_PATH = '/t/run/private'
[void][Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]; [void][Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime]
$from = '{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe'; function Toast { $x = New-Object Windows.Data.Xml.Dom.XmlDocument; $x.LoadXml('<toast launch="zw7launch"><visual><binding template="ToastGeneric"><text>zw7toast</text></binding></visual></toast>'); [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($from).Show((New-Object Windows.UI.Notifications.ToastNotification $x)) }
$secret = 'zw7title', 'zw7toast', 'zw7launch', 'zw7argument', 'zw7call', 'zw7dispatch'; $asked = 'zw7-no-program', 'zw7-no-target', 'zw7-no-dispatcher'
# Every file of the shell's, also one that is still open, as bytes of both kinds of text.
function Texts($Files) { foreach ($f in $Files) { $s = [IO.File]::Open($f, 'Open', 'Read', 'ReadWrite, Delete'); $b = New-Object byte[] $s.Length; $null = $s.Read($b, 0, $b.Length); $s.Dispose(); if ($b.Length) { [pscustomobject]@{ Name = [IO.Path]::GetFileName($f); Text = [Text.Encoding]::UTF8.GetString($b) + [Text.Encoding]::Unicode.GetString($b) } } } }
function Logs { @(Get-ChildItem C:\t\run\quickshell\by-id, C:\t\run\state-private -Recurse -File -ErrorAction SilentlyContinue | Where-Object { $_.Name -match '\.(log|qslog)$' } | ForEach-Object FullName) }
$r = @{}; foreach ($way in 'detailed', 'plain', 'both') {
  $flag = @{ 'detailed' = '--detailed-logs'; 'plain' = ''; 'both' = '--no-detailed-logs=false' }[$way]
  $before = Logs; $p = Start-Process C:\t\qs\bin\quickshell.exe -ArgumentList "--no-color $flag -n -p C:/t/run/private/shell" -PassThru -NoNewWindow -RedirectStandardOutput "$Out\$way.txt" -RedirectStandardError "$Out\$way.err.txt"; $null = [Desk]::Keep($p)
  $up = Until 20 { Select-String "$Out\$way.txt" -Pattern 'Configuration Loaded' -Quiet }; $window = Start-Process cmd.exe -ArgumentList '/c title zw7title& ping -n 9 127.0.0.1 >nul' -PassThru; try { Toast } catch { "no toast: $_" | Out-Host }
  $done = Until 20 { Select-String "$Out\$way.txt" -Pattern ' asked$' -Quiet }; $null = Until 15 { $s = [IO.File]::Open("$Out\$way.txt", 'Open', 'Read', 'ReadWrite'); $all = (New-Object IO.StreamReader $s).ReadToEnd(); $s.Dispose(); @($asked | Where-Object { -not $all.Contains($_) }).Count -eq 0 -and $all.Contains('a toast came') }; if ($way -eq 'both') { $shown = [Keyboard]::Notices() -join ' ; ' }; Shot $way
  # The profile log is one file a day, for all three. Only when the shell has ended is all of it written. A folder's listing isn't asked for sizes or times: of a file that is open it says 0 bytes and an old time.
  & C:\t\qs\bin\quickshell.exe --no-color kill -p C:/t/run/private/shell --any-display 2>&1 | Out-Null; $ended = $p.WaitForExit(15000)
  $files = @(Logs | Where-Object { $before -notcontains $_ -or $_ -match '\\shell-[^\\]*$' }) + "$Out\$way.txt"; $texts = @(Texts $files)
  $r[$way] = [pscustomobject]@{ Ended = $ended; Up = $up; Done = $done; Files = ($texts | ForEach-Object Name) -join ', '; Found = @($secret | Where-Object { $w = $_; @($texts | Where-Object { $_.Text.Contains($w) }).Count }); Where = @(foreach ($w in $secret) { foreach ($t in $texts) { if ($t.Text.Contains($w)) { "$w in $($t.Name)" } } }); Asked = @($asked | Where-Object { $w = $_; @($texts | Where-Object { $_.Name -eq 'log.log' -and $_.Text.Contains($w) }).Count }); Toast = [bool](Select-String "$Out\$way.txt" -Pattern 'a toast came' -Quiet) }
  foreach ($q in $p, $window) { if (-not $q.HasExited) { Stop-Process -Id $q.Id -Force -ErrorAction SilentlyContinue }; $q.WaitForExit(5000) | Out-Null }
}
$blind = @(foreach ($way in $r.Keys) { $f = $r[$way].Files; if (-not $r[$way].Ended -or $r[$way].Done -lt 0 -or $f -notmatch 'log\.log' -or $f -notmatch 'log\.qslog') { "${way}: ended $($r[$way].Ended), $f" } })
Must 'each of the three shells did it all, ended when asked, and left both its logs' ($r.Count -eq 3 -and -not $blind) ($blind -join ' ; ')
$d = $r['detailed']; $n = $r['plain']; Note 'files searched' "detailed: $($d.Files) ; plain: $($n.Files)"; Note 'a toast came to the shell' "detailed: $($d.Toast), plain: $($n.Toast)"
Must 'a detailed log has the words, and the search finds them' ($d.Up -ge 0 -and $d.Done -ge 0 -and $d.Found -contains 'zw7title' -and $d.Found -contains 'zw7dispatch' -and (-not $d.Toast -or $d.Found -contains 'zw7toast')) ($d.Where -join ' ; ')
Must 'the shell warned of all three, and has a log of each kind' ($n.Up -ge 0 -and $n.Done -ge 0 -and $n.Asked.Count -eq 3 -and $n.Files -match 'log\.log' -and $n.Files -match 'log\.qslog' -and $n.Files -match 'shell-') "$($n.Asked -join ', ') ; $($n.Files)"
Check 'by default none of its files has a title, a word of a toast or an argument' (-not $blind -and $d.Found.Count -ge 2 -and $n.Found.Count -eq 0) ($n.Where -join ' ; ')
$b = $r['both']; Check '--no-detailed-logs=false gives the detailed log too, as launchers ask for it' ($b.Found -contains 'zw7title') ($b.Where -join ' ; ')
$env:WINMAKASE_PROFILE = ''; $env:XDG_STATE_HOME = '/t/home/.local/state'; $env:OMARCHY_PATH = $path
# One that stays takes the keyboard when the window in front goes, and the scenarios after this one type into it (cmds-restart-1225-225412).
[Windows.UI.Notifications.ToastNotificationManager]::History.Clear($from); $ms = Until 10 { -not [Keyboard]::Notices() -and (Say-Front (Front)) -notmatch 'ShellExperienceHost' }
Check 'its notification is off the screen again' ($ms -ge 0) "after $ms ms, in front $(Say-Front (Front)); seen while it was up: $shown; still there: $([Keyboard]::Notices() -join ' ; ')"
