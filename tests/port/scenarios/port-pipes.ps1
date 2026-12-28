# Who may open the shell's pipes: this account, and a second one without administrator rights that tries it for real. Our own programs must still get through: qs ipc and omarchy-shell in the session's bash, one that the stand-in starts and one that the shell starts.
# It alone catches a pipe that another account can open, and one that is shut to our own programs too.
# Must have run: quickshell, winmakase-hypr
. C:\t\port\Signals.ps1
$box = 'C:\Users\Public\pipes'; New-Item -ItemType Directory -Force $box | Out-Null; icacls $box /grant '*S-1-5-32-545:(OI)(CI)M' | Out-Null
$user = 'Pip'; $pass = ConvertTo-SecureString ([guid]::NewGuid().ToString('N') + 'aA1!') -AsPlainText -Force; New-LocalUser -Name $user -Password $pass | Out-Null; Add-LocalGroupMember -SID S-1-5-32-545 -Member $user
# What each account runs: opens every pipe in the list for reading, for writing and for both.
[IO.File]::WriteAllText("$box\ask.ps1", @'
param($Out)
$me = [Security.Principal.WindowsIdentity]::GetCurrent(); $lines = @("I am $($me.Name), administrator $((New-Object Security.Principal.WindowsPrincipal $me).IsInRole('Administrators'))")
foreach ($name in [IO.File]::ReadAllLines("$Out.names")) {
  $said = foreach ($way in 'In', 'Out', 'InOut') {
    $p = New-Object IO.Pipes.NamedPipeClientStream '.', $name, ([IO.Pipes.PipeDirection]$way)
    try { $p.Connect(500); 'yes' } catch { $e = $_.Exception; while ($e.InnerException) { $e = $e.InnerException }; $e.GetType().Name } finally { $p.Dispose() }
  }
  $lines += "$name|$($said -join '|')"
}
[IO.File]::WriteAllLines("$Out.new", $lines); [IO.File]::Move("$Out.new", $Out)
'@)
function Pipes { @([IO.Directory]::GetFiles('\\.\pipe\') | ForEach-Object { $_.Substring(9) }) }
Start-Hypr | Out-Null; $n = 0
$before = Pipes; Start-Shell | Out-Null; $null = Until 15 { @(Pipes | Where-Object { $_ -notin $before -and $_ -match 'quickshell-ipc-|omarchy-shell-.*\.sock' }).Count -ge 2 }; $new = @(Pipes | Where-Object { $_ -notin $before } | Sort-Object -Unique); Note "pipes that are there since the shell started" ($new -join ' ; ')
# Those of the shell that somebody can speak to. Qt gives each program it starts some of its own, which go with the program, and Hypr's belong to the stand-in.
$ours = @($new | Where-Object { $_ -match 'quickshell-ipc-|omarchy-shell-.*\.sock' })
foreach ($who in 'me', 'other') {
  $n++; $file = "$box\$n.txt"; [IO.File]::WriteAllLines("$file.names", @($ours) + @(if ($who -eq 'other') { $new | Where-Object { $_ -match '^qt-' } })); $a = "-NoProfile -ExecutionPolicy Bypass -File $box\ask.ps1 $file"
  if ($who -eq 'me') { Start-Process powershell.exe -ArgumentList $a -WindowStyle Hidden } else { Start-Process powershell.exe -ArgumentList $a -Credential (New-Object Management.Automation.PSCredential $user, $pass) -WorkingDirectory C:\Users\Public -WindowStyle Hidden }
  Until 60 { Test-Path $file } | Out-Null; $said = @(if (Test-Path $file) { [IO.File]::ReadAllLines($file) }); $rows = @($said | Select-Object -Skip 1 | ForEach-Object { , $_.Split('|') })
  Note "name | reads | writes | both, as $who" ($said -join ' ; ')
  if ($who -eq 'me') { Check 'this account may open both' ($rows.Count -eq 2 -and @($rows | Where-Object { $_[3] -ne 'yes' }).Count -eq 0) "$($rows.Count) pipes" }
  if ($who -eq 'other') {
    $two = @($rows | Where-Object { $_[0] -notmatch '^qt-' }); $shut = @($two | Where-Object { (@($_[1..3]) -join ' ') -eq (@('UnauthorizedAccessException') * 3 -join ' ') }); $open = @($rows | Where-Object { $_[1..3] -contains 'yes' })
    Check 'another account may not open either, neither for reading nor for writing' ($two.Count -eq 2 -and $shut.Count -eq 2 -and $open.Count -eq 0) "shut for it: $($shut.Count) of $($two.Count), open among all $($rows.Count) with those of the programs it starts: $($open.Count), $($said[0])"
  }
}
$rights = foreach ($name in $ours) { try { $p = New-Object IO.Pipes.NamedPipeClientStream '.', $name, ([IO.Pipes.PipeAccessRights]'ReadPermissions, ReadWrite'), ([IO.Pipes.PipeOptions]::None), ([Security.Principal.TokenImpersonationLevel]::Identification), ([IO.HandleInheritability]::None); $p.Connect(3000); $p.GetAccessControl().GetSecurityDescriptorSddlForm('Access, Owner'); $p.Dispose() } catch { "$_" } }
Note "their rights as Windows has them" (@($rights | Sort-Object -Unique) -join ' ; ')
foreach ($c in 'qs ipc -n -p $OMARCHY_PATH/shell call -- shell ping', 'omarchy-shell shell ping') { $o = (& C:\git\usr\bin\bash.exe -c "$c; echo exit `$?" 2>&1 | Out-String) -replace '\s+', ' '; Check "in the session's bash: $c" ($o -match '(ok|pong).*exit 0') $o }
# omarchy-shell goes on with qs ipc when Omarchy's own pipe doesn't answer, so that one is asked directly too.
$fast = $ours | Where-Object { $_ -match 'omarchy-shell-' } | Select-Object -First 1
$o = try { $p = New-Object IO.Pipes.NamedPipeClientStream '.', $fast, ([IO.Pipes.PipeDirection]::InOut); $p.Connect(3000); $b = [Text.Encoding]::UTF8.GetBytes("shell$([char]31)ping$([char]30)"); $p.Write($b, 0, $b.Length); $p.Flush(); $r = New-Object byte[] 200; $t = $p.ReadAsync($r, 0, 200); if ($t.Wait(3000)) { [Text.Encoding]::UTF8.GetString($r, 0, $t.Result) -replace '[\x1e\x1f]', ' ' } else { 'no answer in 3 s' }; $p.Dispose() } catch { "$_" }
Check "Omarchy's own pipe answers a command" ($o -match '^OK .*(ok|pong)') "$o, $fast"
# Asked of the file that Omarchy keeps it in, and not of the shell by the same way.
function Quiet { if ("$(Still 'C:\t\home\.local\state\omarchy\notifications\quiet.json')" -match '"dnd":true') { 'on' } else { 'off' } }; $was = Quiet
# Omarchy has two rows for it and shows the one that would change something, so this is the name while nothing is silenced.
& C:\t\cmds\omarchy-menu.exe summon trigger.toggle.notifications-off | Out-Null; $ms = Until 10 { (Quiet) -eq 'on' }; Check 'a program that the shell starts from its menu gets through' ($was -eq 'off' -and $ms -ge 0) "notifications silenced: $was, then $(Quiet) after $ms ms"
$was = Quiet; $null = [Desk]::Request($hyprPipe, 'dispatch exec omarchy-shell notifications toggleDnd'); $ms = Until 10 { (Quiet) -ne $was }; Check 'and one that the stand-in starts' ($ms -ge 0) "$was, then $(Quiet) after $ms ms"
Check 'the shell is still running' (Shell-Alive)
End-Shell
Note 'this account' ([Security.Principal.WindowsIdentity]::GetCurrent().User.Value)
Remove-LocalUser $user
