# Two people on one PC, as in a family: somebody's session goes on behind the sign-in page while another signs in, sets up a Winmakase of their own, starts it and stops it. Then the first comes back
# to their desk. Everything of ours is one person's: programs, folders, the key that is a way out, the taskbar. This asks whether that is so.
# Red means: whoever comes back finds their bar, keys or windows gone, or the other one can't start, or a stop ends somebody else's session.
# Takes long: a real account signs in for the first time, and unpacks a kit of its own
# Must have run: winmakase-session, winmakase-hypr, quickshell
. C:\kit\rig\session-tools.ps1
. C:\t\install\session.ps1
. C:\t\install\away.ps1
$who = 'Sam'; $theirs = 'C:\theirs'; $logon = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon'; $here = (Get-Process -Id $PID).SessionId
# What the other one does, by themselves and with no administrator's rights, and what came of it, a line for each.
$his = @'
param([string]$kitVersion)
$e = 'C:\theirs'; function Say([string]$What, [string]$Of) { [IO.File]::AppendAllText("$e\his.txt", "$What|$($Of -replace '\s+', ' ')$([Environment]::NewLine)") }
try {
  Add-Type -AssemblyName System.Windows.Forms; $app = "$env:LOCALAPPDATA\Programs\Winmakase\$kitVersion"; $me = (Get-Process -Id $PID).SessionId
  function Mine { @(Get-Process winmakase-session, winmakase-hypr, quickshell -ErrorAction SilentlyContinue | Where-Object SessionId -eq $me | Sort-Object Name | ForEach-Object { "$($_.Name) $($_.Id)" }) }
  function Strip { [Windows.Forms.SystemInformation]::WorkingArea.Top }
  function Run([string]$Verb) { $o = & "$app\winmakase.exe" $Verb 2>&1 | Out-String; Say $Verb "exit $LASTEXITCODE $o" }
  $n = 0; while (-not (Get-Process explorer -ErrorAction SilentlyContinue | Where-Object SessionId -eq $me) -and $n++ -lt 300) { Start-Sleep -Milliseconds 200 }
  Say 'signed in' "$env:USERNAME in session $me"
  New-Item -ItemType Directory -Force $app | Out-Null; C:\Windows\System32\tar.exe -xf "$e\kit.zip" -C $app; Say 'unpacked' "exit $LASTEXITCODE"
  Run 'setup'; Run 'start'; $n = 0; while ((Strip) -le 0 -and $n++ -lt 200) { Start-Sleep -Milliseconds 100 }; Say 'up' "$((Mine) -join ', '), strip $(Strip)"
  $n = 0; while (-not (Test-Path "$e\seen.txt") -and $n++ -lt 600) { Start-Sleep -Milliseconds 100 }
  Run 'stop'; $n = 0; while (@(Mine).Count -and $n++ -lt 100) { Start-Sleep -Milliseconds 100 }; Say 'stopped' "$(@(Mine).Count) left: $((Mine) -join ', '), strip $(Strip)"
} catch { Say 'broke off' "$_" }
'@
# Only Windows itself can take one desk from the screen and put it back: it does that at a word of ours, as whoever locks the PC and signs in again would have it.
$switch = @'
tsdiscon.exe MINE; $w = [Diagnostics.Stopwatch]::StartNew(); while ($w.Elapsed.TotalSeconds -lt 400 -and -not (Test-Path C:\theirs\back.txt)) { Start-Sleep -Milliseconds 300 }; tscon.exe MINE /dest:console
'@.Replace('MINE', "$here")
function His([string]$What) { @(if (Test-Path "$theirs\his.txt") { Get-Content "$theirs\his.txt" | Where-Object { $_.StartsWith("$What|") } | ForEach-Object { $_.Substring($What.Length + 1) } })[-1] }
function Short([string]$Text) { $Text.Substring(0, [math]::Min(300, $Text.Length)) }
function Wait-His([string]$What, [int]$Seconds) { $ms = Until $Seconds { (His $What) -or (His 'broke off') }; if (-not (His $What)) { Note "how far $who got" (@(Get-Content "$theirs\his.txt" -ErrorAction SilentlyContinue) -join ' / ') | Out-Host }; $ms }
function Bring-Other {
  New-Item -ItemType Directory -Force $theirs | Out-Null; icacls.exe $theirs /grant '*S-1-5-32-545:(OI)(CI)M' /T /Q | Out-Null; Copy-Item @(Get-Item "$from\install\zip-next\winmakase-*.zip")[0].FullName "$theirs\kit.zip"
  # An account of this machine alone, which is thrown away after the turn. Nobody ever sees the word.
  $word = [guid]::NewGuid().ToString('N') + 'aA1!'; New-LocalUser -Name $who -Password (ConvertTo-SecureString $word -AsPlainText -Force) -PasswordNeverExpires | Out-Null; Add-LocalGroupMember -SID S-1-5-32-545 -Member $who
  # Else its first sign-in shows a page of Microsoft's questions, and a film.
  $k = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\OOBE'; New-Item $k -Force | Out-Null; Set-ItemProperty $k DisablePrivacyExperience 1 -Type DWord; Set-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System' EnableFirstLogonAnimation 0 -Type DWord
  foreach ($v in @('AutoAdminLogon', '1'), @('ForceAutoLogon', '1'), @('DefaultDomainName', $env:COMPUTERNAME), @('DefaultUserName', $who), @('DefaultPassword', $word)) { Set-ItemProperty $logon $v[0] $v[1] }; if (Test-Path "$logon\AutoLogonChecked") { Remove-Item "$logon\AutoLogonChecked" -Force }
  [IO.File]::WriteAllText("$theirs\his.ps1", $his); [IO.File]::WriteAllText("$theirs\switch.ps1", $switch); $set = New-ScheduledTaskSettingsSet -ExecutionTimeLimit 0 -AllowStartIfOnBatteries -Priority 4
  Register-ScheduledTask his -Action (New-ScheduledTaskAction powershell.exe "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File $theirs\his.ps1 $kitVersion") -Trigger (New-ScheduledTaskTrigger -AtLogOn -User $who) -Principal (New-ScheduledTaskPrincipal -UserId $who -LogonType Interactive -RunLevel Limited) -Settings $set -Force | Out-Null
  Register-ScheduledTask switch -Action (New-ScheduledTaskAction powershell.exe "-NoProfile -ExecutionPolicy Bypass -File $theirs\switch.ps1") -Principal (New-ScheduledTaskPrincipal -UserId SYSTEM -LogonType ServiceAccount -RunLevel Highest) -Settings $set -Force | Out-Null
}
function End-Other {
  if (-not (Test-Path $theirs)) { return }; [IO.File]::WriteAllText("$theirs\back.txt", ''); foreach ($n in 'ForceAutoLogon', 'DefaultPassword') { Remove-ItemProperty $logon $n -ErrorAction SilentlyContinue }
  foreach ($l in @(query.exe user)) { if ($l -match "^[ >]$who\s.*?\s(\d+)\s") { logoff.exe $Matches[1] } }; Unregister-ScheduledTask his, switch -Confirm:$false -ErrorAction SilentlyContinue; if (Test-Path "$theirs\his.txt") { Copy-Item "$theirs\his.txt" $Out }
}
try {
  Lay-Out; Open-Mine; Start-It 'the first one''s'; Check-Up 'at the first one''s desk'; Spread | Out-Null; $ids = Main-Ids; $places = Places-Only; $was = Where-Mine; $since = @(Get-Content $log).Count
  Bring-Other; Start-ScheduledTask switch; $ms = Until 30 { [Desk]::InputDesktop() -ne 'Default' }; $gone = [Diagnostics.Stopwatch]::StartNew(); Check 'set-up: the first one''s desk is away' ($ms -ge 0) "$ms ms, $([Desk]::InputDesktop())"
  $ms = Wait-His 'signed in' 100; Must "set-up: $who signs in" ([bool](His 'signed in')) "after $ms ms: $(His 'signed in'), the first one is in session $here"
  $ms = Wait-His 'up' 200; $up = "$(His 'up')"; Check 'the other one sets up and starts a Winmakase of their own' ((His 'setup') -match '^exit 0' -and (His 'start') -match '^exit 0' -and $up -match 'quickshell \d+.*winmakase-hypr \d+.*winmakase-session \d+, strip [1-9]') "after $ms ms: $up; unpacked: $(His 'unpacked'); setup: $(Short (His 'setup')); start: $(Short (His 'start'))"
  Check 'and the first one''s goes on beside it, the same programs' ((Main-Ids) -eq $ids -and (Phase) -eq 'running') "$ids; now $(Main-Ids), $(Phase)"
  [IO.File]::WriteAllText("$theirs\seen.txt", ''); $ms = Wait-His 'stopped' 60; Check 'the other one stops theirs, and nothing of it is left' ((His 'stop') -match '^exit 0' -and (His 'stopped') -match '^0 left') "after $ms ms: $(Short (His 'stop')); $(His 'stopped')"
  Check 'which ends nothing of the first one''s' ((Main-Ids) -eq $ids -and (Phase) -eq 'running') "$ids; now $(Main-Ids), $(Phase)"
  # A bar that doesn't answer for 30 s is ended as one that hangs, but not while its desk is away. On a quick PC the other one is through before that.
  $left = 35000 - $gone.ElapsedMilliseconds; if ($left -gt 0) { Pause $left 'longer than a bar may hang' }; Note 'the first one''s desk was away for' "$([math]::Round($gone.Elapsed.TotalSeconds)) s"
  [IO.File]::WriteAllText("$theirs\back.txt", ''); $ms = Until 60 { [Desk]::InputDesktop() -eq 'Default' }; Must 'set-up: the first one''s desk comes back' ($ms -ge 0) "$ms ms, $([Desk]::InputDesktop()), screen $([Desk]::Size())"
  Same-As-Before 'back at the first one''s desk'; Check-Kept $was 'back at the first one''s desk'
  $said = @(Get-Content $log | Select-Object -Skip $since) -match 'have not answered|started them again|ended'; Check 'and the keeper found nothing to mend' (-not $said) ($said -join ' | ')
  End-It 'the first one''s'
} finally { End-Other; Copy-Item "$data\home\.local\state\winmakase\logs\*" $Out -Force -ErrorAction SilentlyContinue; Clean-Up }
