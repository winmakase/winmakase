<#
.SYNOPSIS
Builds the rig's own virtual machine from a Windows ISO, with no hand on it, for run.ps1 -Place vm. NOT RUN YET. Windows PowerShell 5.1 will do.
It runs on the PC whose Hyper-V has the machine, as an administrator, after check-vm.ps1, in steps that can each be started again: a line to that PC may break.
  -Make     makes the machine and starts Windows' own Setup, which takes 10 to 30 minutes by itself
  -Look     says how far it is
  -Finish   brings the kit in, waits until Windows is quiet, and takes the checkpoint "signed in" that every run goes back to
  -Settle   a better checkpoint for a finished machine: after a restart, so without the Start menu that Windows opens at the first sign-in, and with Windows'
            old console, as in the Sandbox. With -MayGoOnline it has Microsoft activate the evaluation first. The older checkpoint gets another name
It installs Windows from an answer file, with one local account and no network. The ISO's SHA-256, the Windows build and the day it runs out are in
D:/vm/winmakase-rig/machine.json. An older machine of this name is not deleted: it gets another name, and its files stay where they are.
A second machine beside the first: the same files in D:/vm/winmakase-rig2/agent. Each machine is called like its folder, and a broker with -Lane vm2 serves it.
.EXAMPLE
powershell -NoProfile -ExecutionPolicy Bypass -File D:/vm/winmakase-rig/agent/build-vm.ps1 -Look
#>
[CmdletBinding()]
param(
  [switch]$Make, [switch]$Look, [switch]$Finish, [switch]$Settle,
  [switch]$MayGoOnline, # with -Settle: the user's own yes that the machine gets a network for some minutes, for that and nothing else. Otherwise it never has one
  [switch]$Again, # with -Make: an older machine that never got its checkpoint, so that no run can be using it, is turned off first
  [string]$Iso, # without it the newest in D:/vm/iso
  [switch]$LicenceAccepted, # the operator's own yes to Microsoft's terms for this Windows, which the answer file then accepts, and to the account in it
  [int]$MemoryGB = 8, [int]$Processors = 4 # fixed, both: another session tests on that PC
)
$ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'
function Say([string]$Text) { "$(Get-Date -Format 'HH:mm:ss') $Text" }
. "$PSScriptRoot/machine.ps1"
$building = "$vmHome/building.json"

if ($Make) {
  if (-not $LicenceAccepted) { throw 'Installing Windows accepts Microsoft''s licence terms, turns on the local Administrator account inside the machine, and makes one more called rig. Both need the operator''s own yes: -LicenceAccepted' }
  $file = if ($Iso) { Get-Item $Iso } else { Get-ChildItem D:/vm/iso/*.iso -ErrorAction SilentlyContinue | Sort-Object LastWriteTime | Select-Object -Last 1 }; if (-not $file) { throw 'there is no ISO in D:/vm/iso' }
  $free = [int]((New-Object IO.DriveInfo 'D').AvailableFreeSpace / 1GB); if ($free -lt 80) { throw "D: has $free GB free, and this wants 80" }
  Say "reading $($file.FullName), $([math]::Round($file.Length / 1GB, 1)) GB"; $sha = (Get-FileHash $file.FullName -Algorithm SHA256).Hash; Say "SHA-256 $sha. Compare it with the one Microsoft shows, if it shows one"
  $old = Get-VM $machine -ErrorAction SilentlyContinue
  if ($old -and $old.State -ne 'Off' -and $Again -and -not (Get-VMSnapshot -VMName $machine -Name $checkpoint -ErrorAction SilentlyContinue)) { Say "turning off $machine, which never got its checkpoint"; Stop-VM $old -TurnOff -Force; $old = Get-VM $machine }
  if ($old) { if ($old.State -ne 'Off') { throw "$machine is running: a run may be using it, or Windows is installing itself (-Look)" }; $was = "$machine-until-$(Get-Date -Format 'MMdd-HHmm')"; Rename-VM $old $was; Say "the older machine is called $was now. Its files are in $($old.ConfigurationLocation) and can go once this one works" }
  $at = "$vmHome/$(Get-Date -Format 'yyyyMMdd-HHmm')"; New-Item -ItemType Directory -Force $at, "$vmHome/in", "$vmHome/out" | Out-Null

  # ---- The answers ----
  # The password is made here. It is in the answer file while Windows installs, and after that only in signin.bin. The answer file is deleted at the end,
  # here and in the machine.
  $letters = 'abcdefghjkmnpqrstuvwxyzABCDEFGHJKMNPQRSTUVWXYZ23456789'; $some = New-Object byte[] 256; (New-Object Security.Cryptography.RNGCryptoServiceProvider).GetBytes($some)
  $secret = -join ($some | Where-Object { $_ -lt 4 * $letters.Length } | Select-Object -First 28 | ForEach-Object { $letters[$_ % $letters.Length] }); if ($secret.Length -ne 28) { throw 'no password came out' }
  Save-SignIn $secret
  # How Windows wants it: not readable at a glance, and no secret either. The word at the end is the name of the setting that it is for.
  $hidden = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes("${secret}Password")); $hiddenToo = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes("${secret}AdministratorPassword")); $secret = $null
function Part([string]$Name, [string]$Inner) { "<component name=`"Microsoft-Windows-$Name`" processorArchitecture=`"amd64`" publicKeyToken=`"31bf3856ad364e35`" language=`"neutral`" versionScope=`"nonSxS`">$Inner</component>" }
$speech = '<InputLocale>en-US</InputLocale><SystemLocale>en-US</SystemLocale><UILanguage>en-US</UILanguage><UserLocale>en-US</UserLocale>'
$answers = @"
<?xml version="1.0" encoding="utf-8"?>
<unattend xmlns="urn:schemas-microsoft-com:unattend" xmlns:wcm="http://schemas.microsoft.com/WMIConfig/2002/State">
<settings pass="windowsPE">
$(Part 'International-Core-WinPE' "<SetupUILanguage><UILanguage>en-US</UILanguage></SetupUILanguage>$speech")
$(Part 'Setup' '<DiskConfiguration><Disk wcm:action="add"><DiskID>0</DiskID><WillWipeDisk>true</WillWipeDisk><CreatePartitions><CreatePartition wcm:action="add"><Order>1</Order><Type>EFI</Type><Size>300</Size></CreatePartition><CreatePartition wcm:action="add"><Order>2</Order><Type>MSR</Type><Size>16</Size></CreatePartition><CreatePartition wcm:action="add"><Order>3</Order><Type>Primary</Type><Extend>true</Extend></CreatePartition></CreatePartitions><ModifyPartitions><ModifyPartition wcm:action="add"><Order>1</Order><PartitionID>1</PartitionID><Format>FAT32</Format></ModifyPartition><ModifyPartition wcm:action="add"><Order>2</Order><PartitionID>3</PartitionID><Format>NTFS</Format><Letter>C</Letter></ModifyPartition></ModifyPartitions></Disk></DiskConfiguration><ImageInstall><OSImage><InstallFrom><MetaData wcm:action="add"><Key>/IMAGE/INDEX</Key><Value>1</Value></MetaData></InstallFrom><InstallTo><DiskID>0</DiskID><PartitionID>3</PartitionID></InstallTo></OSImage></ImageInstall><UserData><AcceptEula>true</AcceptEula><FullName>rig</FullName></UserData>')
</settings>
<settings pass="specialize">$(Part 'Shell-Setup' "<ComputerName>RIG</ComputerName><TimeZone>$((Get-TimeZone).Id)</TimeZone>")</settings>
<settings pass="oobeSystem">
$(Part 'International-Core' $speech)
$(Part 'Shell-Setup' "<OOBE><HideEULAPage>true</HideEULAPage><HideOnlineAccountScreens>true</HideOnlineAccountScreens><HideWirelessSetupInOOBE>true</HideWirelessSetupInOOBE><ProtectYourPC>3</ProtectYourPC></OOBE><UserAccounts><AdministratorPassword><Value>$hiddenToo</Value><PlainText>false</PlainText></AdministratorPassword><LocalAccounts><LocalAccount wcm:action=`"add`"><Name>rig</Name><Group>Administrators</Group><Password><Value>$hidden</Value><PlainText>false</PlainText></Password></LocalAccount></LocalAccounts></UserAccounts><AutoLogon><Enabled>true</Enabled><Username>Administrator</Username><LogonCount>9999</LogonCount><Password><Value>$hidden</Value><PlainText>false</PlainText></Password></AutoLogon>")
</settings>
</unattend>
"@
$null = [xml]$answers # it has to be well formed at least
# Signing in by itself as Administrator turns that account on, which Windows otherwise leaves off. Without the other one its Setup would stop and ask for a name.
# What -Finish does first in the machine, from its disc: it never sleeps or locks, has the folders where the Sandbox has them, and starts the waiter with every sign-in.
$first = @'
$ErrorActionPreference = 'Stop'; Start-Transcript C:\Windows\Temp\first.txt | Out-Null
foreach ($what in 'monitor-timeout-ac', 'standby-timeout-ac', 'hibernate-timeout-ac') { powercfg.exe /change $what 0 }
$k = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\Personalization'; New-Item $k -Force | Out-Null; Set-ItemProperty $k NoLockScreen 1 -Type DWord
Set-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System' InactivityTimeoutSecs 0 -Type DWord; Set-ItemProperty 'HKCU:\Control Panel\Desktop' ScreenSaveActive 0
net.exe accounts /maxpwage:unlimited | Out-Null; if ($LASTEXITCODE) { throw "the password would run out ($LASTEXITCODE)" } # after 42 days nobody could reach it any more
New-Item -ItemType Directory -Force C:\box, C:\Users\WDAGUtilityAccount\Desktop\kit, C:\Users\WDAGUtilityAccount\Desktop\out, C:\Users\WDAGUtilityAccount\Desktop\git | Out-Null
Copy-Item "$PSScriptRoot\waiter.ps1" C:\box\
$do = New-ScheduledTaskAction -Execute powershell.exe -Argument '-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File C:\box\waiter.ps1'; $me = "$env:COMPUTERNAME\$env:USERNAME"
Register-ScheduledTask 'rig waiter' -Action $do -Trigger (New-ScheduledTaskTrigger -AtLogOn -User $me) -Principal (New-ScheduledTaskPrincipal -UserId $me -LogonType Interactive -RunLevel Highest) -Settings (New-ScheduledTaskSettingsSet -ExecutionTimeLimit 0 -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries) -Force | Out-Null
Start-ScheduledTask 'rig waiter'; [IO.File]::WriteAllText('C:\box\built.txt', (Get-Date -Format s))
'@
  $from = New-Item -ItemType Directory -Force "$at/answers"; [IO.File]::WriteAllText("$($from.FullName)/autounattend.xml", $answers); [IO.File]::WriteAllText("$($from.FullName)/first.ps1", $first); Copy-Item "$PSScriptRoot/waiter.ps1" $from.FullName
# Setup reads its answers from any disc it finds. Windows itself can write one, and hands it over as a stream.
Add-Type @'
using System; using System.IO; using System.Runtime.InteropServices; using System.Runtime.InteropServices.ComTypes;
public static class Disc {
  public static void Save(object stream, string path, int block, int blocks) {
    var s = (IStream)stream; var buffer = new byte[block]; var got = Marshal.AllocHGlobal(4);
    try { using (var f = File.Create(path)) for (int i = 0; i < blocks; i++) { s.Read(buffer, block, got); f.Write(buffer, 0, Marshal.ReadInt32(got)); } } finally { Marshal.FreeHGlobal(got); }
  }
}
'@
$image = New-Object -ComObject IMAPI2FS.MsftFileSystemImage; $image.FileSystemsToCreate = 3; $image.VolumeName = 'ANSWERS'; $image.Root.AddTree($from.FullName, $false); $result = $image.CreateResultImage(); $disc = "$at/answers.iso"
[Disc]::Save($result.ImageStream, $disc, $result.BlockSize, $result.TotalBlocks)

  # ---- The machine ----
  Say "making the machine: $MemoryGB GB, $Processors processors, no network"
  $vm = New-VM -Name $machine -Generation 2 -MemoryStartupBytes ($MemoryGB * 1GB) -Path $at -NewVHDPath "$at/disk.vhdx" -NewVHDSizeBytes 80GB
  Get-VMNetworkAdapter -VM $vm | Remove-VMNetworkAdapter
  Set-VM $vm -ProcessorCount $Processors -StaticMemory -AutomaticCheckpointsEnabled $false -CheckpointType Standard -AutomaticStartAction Nothing -AutomaticStopAction TurnOff
  Set-VMVideo -VM $vm -ResolutionType Single -HorizontalResolution 1920 -VerticalResolution 1080
  # Windows 11 wants a TPM and gets one. No check of its Setup is turned off.
  try { Set-VMKeyProtector -VM $vm -NewLocalKeyProtector; Enable-VMTPM -VM $vm } catch { throw "the machine got no TPM, and Windows 11 will not install without: $_" }
  $boot = Add-VMDvdDrive -VM $vm -Path $file.FullName -Passthru; Add-VMDvdDrive -VM $vm -Path $disc; Set-VMFirmware -VM $vm -EnableSecureBoot On -SecureBootTemplate MicrosoftWindows -FirstBootDevice $boot
  [IO.File]::WriteAllText($building, (ConvertTo-Json ([ordered]@{ at = $at; started = (Get-Date -Format s); iso = $file.FullName; isoBytes = $file.Length; isoSha256 = $sha; memoryGB = $MemoryGB; processors = $Processors; account = 'Administrator' })))
  $w = [Diagnostics.Stopwatch]::StartNew(); Start-VM $vm
  # The disc asks for a key before it boots.
  while ($w.Elapsed.TotalSeconds -lt 12) { Strike 0x0D; Start-Sleep -Milliseconds 500 }
  Say 'Windows is installing itself. That takes 10 to 30 minutes, and nobody has to do anything. -Look says how far it is'
}

# The machine is made ready and the waiter waits.
function Built { try { In-Machine { (Test-Path C:\box\built.txt) -and (Test-Path C:\box\waits.txt) -and [bool](Get-Process explorer -ErrorAction SilentlyContinue) } } catch { $false } }
if ($Look) {
  $v = Get-VM $machine -ErrorAction SilentlyContinue; if (-not $v) { Say 'there is no machine yet: -Make'; exit 1 }
  $b = if (Test-Path $building) { [IO.File]::ReadAllText($building) | ConvertFrom-Json }; $size = [math]::Round((Get-ChildItem "$($b.at)/disk*.*vhdx" -ErrorAction SilentlyContinue | Measure-Object Length -Sum).Sum / 1GB, 1)
  Say "the machine is $($v.State), up for $([int]$v.Uptime.TotalMinutes) minutes, $($v.CPUUsage) % busy, its disk has $size GB"
  if (Get-VMSnapshot -VMName $machine -Name $checkpoint -ErrorAction SilentlyContinue) { Say 'it has its checkpoint: done' } elseif (Signed-In) { Say 'Windows is there and somebody is signed in: -Finish' } else { Say "it does not answer yet. That is right for up to 30 minutes after $($b.started). Later why.ps1 says more" }
}

# A new Windows is busy with itself for a while. Quiet is under 5 % for a minute.
function Take-Checkpoint {
  $quiet = 0; $since = [Diagnostics.Stopwatch]::StartNew(); while ($quiet -lt 12 -and $since.Elapsed.TotalMinutes -lt 30) { $busy = In-Machine { (Get-CimInstance Win32_PerfFormattedData_PerfOS_Processor -Filter "Name='_Total'").PercentProcessorTime }; if ($busy -lt 5) { $quiet++ } else { $quiet = 0 }; Start-Sleep 5 }
  Say "$(if ($quiet -lt 12) { 'STILL BUSY' } else { 'quiet' }) after another $([math]::Round($since.Elapsed.TotalMinutes, 1)) minutes"
  # The one sign by which a program that opens test windows may know that nobody works here: the tiler's noren-try refuses to run without it. Only this script writes it,
  # only inside the machine that it makes, and no other PC may ever have it.
  In-Machine { [IO.File]::WriteAllText('C:\box\winmakase-test-machine.txt', "Made by the rig's build-vm.ps1 for tests. Nobody works on this machine, and it goes back to its checkpoint after every turn.") }
  # Windows may have switched its screen off before it was told not to. A black one would stay black in every run. Shift wakes it and does nothing else.
  foreach ($try in 1..5) { Strike 0x10; Start-Sleep 3; $lit = Take-Picture "$vmHome/out/screen.png"; if ($lit -ge 20) { break } }; Say "its screen: $lit % of it is not black, $vmHome/out/screen.png"
  if ($lit -lt 20) { throw 'the screen stays black, so there is no checkpoint yet' }
  $is = In-Machine { $v = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'; $l = Get-CimInstance SoftwareLicensingProduct -Filter "ApplicationID='55c92734-d682-4d71-983e-d6ec3f16059f' and PartialProductKey is not null" | Select-Object -First 1; @{ edition = $v.EditionID; build = "$($v.CurrentBuild).$($v.UBR)"; licence = $l.LicenseStatus; minutes = $l.GracePeriodRemaining; until = "$($l.EvaluationEndDate)" } }
  $ends = if ($is.minutes) { (Get-Date).AddMinutes($is.minutes).ToString('s') }
  # A machine that has gone back to a checkpoint and restarts has its clock ahead for some seconds, 33 minutes on 26 December. What Windows wrote down meanwhile lies in the future, in every run from this checkpoint until that time has come,
  # and a scenario that asks for all "since a moment ago" gets it each time (noren-hypr-1226-223950). A log like that is emptied.
  $ahead = In-Machine { foreach ($l in 'Security', 'System', 'Application') { $e = Get-WinEvent -FilterHashtable @{ LogName = $l; StartTime = (Get-Date).AddMinutes(1) } -MaxEvents 1 -ErrorAction SilentlyContinue; if ($e) { "$l until $($e.TimeCreated.ToString('HH:mm:ss'))"; wevtutil.exe cl $l } } }; if ($ahead) { Say "emptied, as they had entries from later than now: $($ahead -join ', ')" }
  $older = Get-VMSnapshot -VMName $machine -Name $checkpoint -ErrorAction SilentlyContinue; if ($older) { $was = "$checkpoint until $(Get-Date -Format 'MMdd-HHmm')"; Rename-VMSnapshot -VMSnapshot $older -NewName $was; Say "the older checkpoint is called '$was' now" }
  Unlink; [IO.File]::Delete("$vmHome/kept.txt") <# a second one with a kit in it came from the machine as it was #>; Checkpoint-VM -VM $vm -SnapshotName $checkpoint
  # Hyper-V doesn't find it by its name at once: on lane1 some seconds later.
  $since.Restart(); while (-not (Get-VMSnapshot -VMName $machine -Name $checkpoint -ErrorAction SilentlyContinue)) { if ($since.Elapsed.TotalSeconds -gt 60) { throw "Hyper-V does not show the new checkpoint '$checkpoint'" }; Start-Sleep 1 }
  [IO.File]::WriteAllText("$vmHome/machine.json", (ConvertTo-Json ([ordered]@{ made = (Get-Date -Format s); files = $at; iso = $b.iso; isoBytes = $b.isoBytes; isoSha256 = $b.isoSha256; edition = $is.edition; build = $is.build; licenceStatus = $is.licence; ends = "$ends"; evaluationUntil = $is.until; memoryGB = $b.memoryGB; processors = $b.processors })))
  Say "done: $($is.edition) $($is.build), licence status $($is.licence) (1 is licensed), runs out $(if ($ends) { $ends } else { 'on a day it does not say' })"
  # The first number that can end the idea: how long going back takes.
  foreach ($i in 1..5) { $t = Back; Say "back at the checkpoint, go ${i}: it runs after $($t.runs) s and answers after $($t.answers) s" }
  Off; Say 'the machine is off again, as every run leaves it'
}

if ($Finish) {
  $vm = Get-VM $machine -ErrorAction Stop; $b = [IO.File]::ReadAllText($building) | ConvertFrom-Json; $at = $b.at
  if (Get-VMSnapshot -VMName $machine -Name $checkpoint -ErrorAction SilentlyContinue) { Say 'it has its checkpoint already: nothing to do'; exit 0 }
  if (-not (Signed-In)) { throw 'nobody is signed in there yet: -Look' }
  $can = In-Machine { $p = New-Object Security.Principal.WindowsPrincipal ([Security.Principal.WindowsIdentity]::GetCurrent()); if ($p.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) { 'yes' } else { "NO. In Administrators there: $((Get-LocalGroupMember Administrators -ErrorAction SilentlyContinue | ForEach-Object Name) -join ', ')" } }
  Say "$(Account) has an administrator's rights in there: $can"; if ($can -ne 'yes') { throw 'without them nothing below can work: why.ps1' }
  if (-not (Built)) {
    Say (In-Machine {
      $from = Get-PSDrive -PSProvider FileSystem | Where-Object { Test-Path "$($_.Root)first.ps1" } | Select-Object -First 1; if (-not $from) { throw 'the disc with first.ps1 is not in it' }
      $said = & powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$($from.Root)first.ps1" 2>&1 | Out-String; if ($LASTEXITCODE) { throw "first.ps1 failed ($LASTEXITCODE): $said" }; 'the machine never sleeps now, has its folders, and starts the waiter with every sign-in'
    })
    $w = [Diagnostics.Stopwatch]::StartNew(); while (-not (Built)) { if ($w.Elapsed.TotalSeconds -gt 60) { throw 'the waiter did not begin within 60 s: why.ps1' }; Start-Sleep 1 }; Say "the waiter waits, after $([int]$w.Elapsed.TotalSeconds) s"
  }
  # The kit goes in now, so that a run only has to bring what is new since.
  if (-not (In-Machine { Test-Path C:\box\have.tsv })) {
    if (-not (Test-Path "$vmHome/in/kit.tar")) { throw "there is no $vmHome/in/kit.tar" }; $w = [Diagnostics.Stopwatch]::StartNew()
    Copy-Item "$vmHome/in/kit.tar" C:\box\kit.tar -ToSession (Link) -Force -ErrorAction Stop
    In-Machine { & C:\Windows\System32\tar.exe -xf C:\box\kit.tar -C C:\Users\WDAGUtilityAccount\Desktop; if ($LASTEXITCODE) { throw "unpacking failed ($LASTEXITCODE)" }; [IO.File]::Delete('C:\box\kit.tar'); [IO.File]::Move('C:\Users\WDAGUtilityAccount\Desktop\have.tsv', 'C:\box\have.tsv') }
    Say "the kit is in, after $([int]$w.Elapsed.TotalSeconds) s"
  }
  In-Machine { foreach ($f in 'C:\Windows\Panther\unattend.xml', 'C:\Windows\Panther\Unattend\unattend.xml', 'C:\Windows\System32\Sysprep\unattend.xml') { if ([IO.File]::Exists($f)) { [IO.File]::Delete($f) } } }
  Get-VMDvdDrive -VM $vm | Remove-VMDvdDrive; if (Test-Path "$at/answers") { foreach ($f in (Get-Item "$at/answers").GetFiles()) { $f.Delete() }; [IO.Directory]::Delete("$at/answers") }; [IO.File]::Delete("$at/answers.iso")
  Take-Checkpoint
}

# With -Settle. It starts from the checkpoint, so whatever goes wrong here, the next run has the machine as it was: without a network too.
if ($Settle) {
  if (-not (Get-VMSnapshot -VMName $machine -Name $checkpoint -ErrorAction SilentlyContinue)) { throw 'it has no checkpoint yet: -Finish' }
  $vm = Get-VM $machine -ErrorAction Stop; $b = [IO.File]::ReadAllText($building) | ConvertFrom-Json; $at = $b.at; $t = Back; Say "back at the checkpoint after $($t.answers) s"
  # A console window belongs to Windows' old console, or everything that opens one, the waiter too, would show Windows Terminal. The Sandbox has no Terminal.
  In-Machine { $k = 'HKCU:\Console\%%Startup'; New-Item $k -Force | Out-Null; foreach ($n in 'DelegationConsole', 'DelegationTerminal') { Set-ItemProperty $k $n '{B23D10C0-E52E-411E-9D5B-C09FDF709C7D}' } }
  # Since it was online for a moment, Windows opens OneDrive's sign-in there, in front of everything.
  Say "OneDrive: $(In-Machine { $k = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'; $n = @((Get-ItemProperty $k).PSObject.Properties.Name | Where-Object { $_ -like 'OneDrive*' }); $n | ForEach-Object { Remove-ItemProperty $k $_ }; $t = @(Get-ScheduledTask -TaskName 'OneDrive*' -ErrorAction SilentlyContinue); $t | Disable-ScheduledTask | Out-Null; $p = @(Get-Process OneDrive* -ErrorAction SilentlyContinue); $p | Stop-Process -Force -ErrorAction SilentlyContinue; "took away $($n.Count) starts at sign-in, switched off $($t.Count) tasks, ended $($p.Count) processes" })"
  if ($MayGoOnline) {
    if (-not (Get-VMSwitch 'Default Switch' -ErrorAction SilentlyContinue)) { throw "Hyper-V has no 'Default Switch' here, and this makes none" }
    try {
      # So that it doesn't begin to update itself in these minutes. After the restart they are as they were.
      In-Machine { foreach ($n in 'wuauserv', 'UsoSvc', 'BITS') { Stop-Service $n -Force -ErrorAction SilentlyContinue } }
      Add-VMNetworkAdapter -VMName $machine -SwitchName 'Default Switch' -ErrorAction Stop; Say 'the machine has a network now'
      $said = ''; $w = [Diagnostics.Stopwatch]::StartNew()
      while ($w.Elapsed.TotalSeconds -lt 300) {
        $r = In-Machine { $l = Get-CimInstance SoftwareLicensingProduct -Filter "ApplicationID='55c92734-d682-4d71-983e-d6ec3f16059f' and PartialProductKey is not null" | Select-Object -First 1; $e = ''; try { Invoke-CimMethod -InputObject $l -MethodName Activate -ErrorAction Stop | Out-Null } catch { $e = "$_" }; @{ status = [int](Get-CimInstance SoftwareLicensingProduct -Filter "ID='$($l.ID)'").LicenseStatus; wrong = $e } }
        if ($r.status -eq 1) { break }; if ($r.wrong -ne $said) { $said = $r.wrong; Say "not yet: $said" }; Start-Sleep 10
      }
    } finally { Get-VMNetworkAdapter -VMName $machine | Remove-VMNetworkAdapter; Say "the network is gone again: the machine has $(@(Get-VMNetworkAdapter -VMName $machine).Count) adapters" }
    if ($r.status -ne 1) { throw "Windows was not activated (status $($r.status)). The checkpoint is the old one" }; Say 'Windows is activated'
  } else { Say 'without -MayGoOnline nothing is activated' }
  # By Windows itself, so that nothing is lost on the way. The waiter writes waits.txt anew when somebody is signed in again.
  In-Machine { [IO.File]::Delete('C:\box\waits.txt'); shutdown.exe /r /t 2 | Out-Null }; Unlink; $w = [Diagnostics.Stopwatch]::StartNew(); while (-not (Ready)) { if ($w.Elapsed.TotalMinutes -gt 10) { throw 'nobody is signed in 10 minutes after the restart: why.ps1' }; Start-Sleep 1 }; Say "restarted and signed in, after $([int]$w.Elapsed.TotalSeconds) s"
  Take-Checkpoint
}
if (-not ($Make -or $Look -or $Finish -or $Settle)) { 'say one of -Make, -Look, -Finish, -Settle' }
