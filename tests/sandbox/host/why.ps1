# Why the rig's own virtual machine does not answer yet. Reads only: it changes nothing on this PC and nothing in the machine, and shows no password. One file is
# written beside the machine: a picture of ITS screen, D:/vm/winmakase-rig/out/screen.png. Windows PowerShell 5.1.
$ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'; . "$PSScriptRoot/machine.ps1"
function Say([string]$Text) { "$(Get-Date -Format 'HH:mm:ss') $Text" }
$v = Get-VM $machine; Say "the machine is $($v.State), up for $([int]$v.Uptime.TotalMinutes) minutes, $($v.CPUUsage) % busy, heartbeat: $($v.Heartbeat)"
Say "services between the two: $((Get-VMIntegrationService -VMName $machine | ForEach-Object { "$($_.Name) $($_.PrimaryStatusDescription)" }) -join ', ')"

# ---- Its screen ----
try { $lit = Take-Picture "$vmHome/out/screen.png"; Say "a picture of its screen, $lit % of it not black: $vmHome/out/screen.png"
} catch { Say "no picture of its screen: $_" }

# ---- What Windows in there says ----
try {
  $w = [Diagnostics.Stopwatch]::StartNew(); try { $l = Link } catch { Say "$(Account) gets no answer: $_"; $l = $script:link = New-PSSession -VMName $machine -Credential (Sign-In 'rig') -ErrorAction Stop }; Say "PowerShell in the machine answers after $($w.ElapsedMilliseconds) ms, as $(Invoke-Command -Session $l { "$env:COMPUTERNAME\$env:USERNAME" })"
} catch { Say "PowerShell in the machine does not answer, after $($w.ElapsedMilliseconds) ms: $($_.Exception.GetType().Name): $_"; exit 1 }
In-Machine {
  "somebody is signed in: $([bool](Get-Process explorer -ErrorAction SilentlyContinue)); programs with a screen: $((Get-Process | Where-Object { $_.SessionId -gt 0 } | ForEach-Object ProcessName | Sort-Object -Unique) -join ' ')"
  "in C:\box: $((Get-ChildItem C:\box -ErrorAction SilentlyContinue | ForEach-Object { "$($_.Name) $($_.LastWriteTime.ToString('HH:mm:ss'))" }) -join ', ')"
  "discs: $((Get-PSDrive -PSProvider FileSystem | ForEach-Object { "$($_.Root) $(if (Test-Path "$($_.Root)first.ps1") { 'has first.ps1' })" }) -join ', ')"
  $t = Get-ScheduledTask 'rig waiter' -ErrorAction SilentlyContinue; "the waiter's task: $(if ($t) { "$($t.State), last result 0x$('{0:X8}' -f ($t | Get-ScheduledTaskInfo).LastTaskResult)" } else { 'none' })"
  $k = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon'; "signs in by itself: $($k.AutoAdminLogon), as $($k.DefaultUserName), $($k.AutoLogonCount) times more"
  $p = New-Object Security.Principal.WindowsPrincipal ([Security.Principal.WindowsIdentity]::GetCurrent()); "administrator's rights here: $($p.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)); in Administrators: $((Get-LocalGroupMember Administrators -ErrorAction SilentlyContinue | ForEach-Object Name) -join ', ')"
  '--- what Windows'' own Setup wrote about the accounts'; Get-Content C:\Windows\Panther\UnattendGC\setupact.log -ErrorAction SilentlyContinue | Where-Object { $_ -match 'account|logon|group' -and $_ -notmatch 'password' } | Select-Object -Last 25
  "accounts: $((Get-LocalUser | Where-Object Enabled | ForEach-Object Name) -join ', ')"
  "Setup's state: $((Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Setup\State' -ErrorAction SilentlyContinue).ImageState)"
  '--- what the first sign-in wrote'; if (Test-Path C:\Windows\Temp\first.txt) { Get-Content C:\Windows\Temp\first.txt | Select-Object -Last 30 } else { 'nothing: first.ps1 never began' }
  '--- the last errors of Setup'; Get-Content C:\Windows\Panther\UnattendGC\setuperr.log, C:\Windows\Panther\setuperr.log -ErrorAction SilentlyContinue | Select-Object -Last 12
} | ForEach-Object { "  $_" }
Unlink
