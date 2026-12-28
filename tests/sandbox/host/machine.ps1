# What the rig does with its own virtual machine, on the PC whose Hyper-V has it: this one or another. Windows PowerShell 5.1, which every Windows has.
# There is no shared folder and no network. Everything goes through PowerShell Direct, which reaches a machine from its own host only. NOT RUN YET.
# On another PC agent.ps1 takes the words at the end over SSH. They are all there is: nothing here runs a command on the host, and no other machine is touched.
# The name comes from the folder this lies in, D:/vm/<machine>/agent, so that a second machine has files of its own and nothing here can reach the first by mistake.
# From anywhere else it does nothing at all: it once fell back to the first machine, which a line meant for the second would then have renamed and built anew.
function Home-Of([string]$Folder) { if ($Folder -match '^D:[\\/]vm[\\/](winmakase-rig[0-9]?)[\\/][\w-]+$') { "D:/vm/$($Matches[1])" } else { throw "this belongs to a machine and has to lie in its folder, as in D:/vm/winmakase-rig/agent. It lies in '$Folder'" } }
$vmHome = Home-Of $PSScriptRoot; $machine = Split-Path $vmHome -Leaf; $checkpoint = 'signed in'; $withKit = 'signed in, with a kit'; $link = $null
Add-Type -AssemblyName System.Security

# The password of the account in the machine. It is kept for this PC and not for a signed-in user, as over SSH nobody is signed in the way Windows needs
# for that. Who may read the file is this account and the system.
function Save-SignIn([string]$Secret) {
  $f = "$vmHome/signin.bin"; [IO.File]::WriteAllBytes($f, [Security.Cryptography.ProtectedData]::Protect([Text.Encoding]::UTF8.GetBytes($Secret), $null, 'LocalMachine'))
  icacls.exe $f.Replace('/', '\') /inheritance:r /grant:r "$([Security.Principal.WindowsIdentity]::GetCurrent().Name):F" '*S-1-5-18:F' | Out-Null; if ($LASTEXITCODE) { [IO.File]::Delete($f); throw "the password's file could not be closed to others ($LASTEXITCODE)" }
}
# The account is the machine's own Administrator, whose programs have all rights, as in the Sandbox. The first machine only had rig, and Windows had made that no administrator.
function Account { $b = "$vmHome/building.json"; $n = if (Test-Path $b) { ([IO.File]::ReadAllText($b) | ConvertFrom-Json).account }; if ($n) { $n } else { 'rig' } }
function Its-Secret { [Text.Encoding]::UTF8.GetString([Security.Cryptography.ProtectedData]::Unprotect([IO.File]::ReadAllBytes("$vmHome/signin.bin"), $null, 'LocalMachine')) }
function Sign-In([string]$Name = (Account)) { $s = New-Object Security.SecureString; (Its-Secret).ToCharArray() | ForEach-Object { $s.AppendChar($_) }; New-Object Management.Automation.PSCredential $Name, $s }

function Unlink { if ($script:link) { Remove-PSSession $script:link -ErrorAction SilentlyContinue }; $script:link = $null }
function Link { if (-not $script:link -or $script:link.State -ne 'Opened') { Unlink; $script:link = New-PSSession -VMName $machine -Credential (Sign-In) -ErrorAction Stop }; $script:link }
# Twice: a scenario begins by ending every PowerShell but its own, and that takes the other end of the link along.
function In-Machine([scriptblock]$Do, [object[]]$With = @()) {
  foreach ($try in 1, 2) { try { $r = Invoke-Command -Session (Link) -ScriptBlock $Do -ArgumentList $With -ErrorAction Stop; return $r <# whole or not at all: what a first try had given before it broke came out in front of the second's #> } catch [Management.Automation.Remoting.PSRemotingTransportException] { Unlink; if ($try -eq 2) { throw } } catch { if ($script:link -and $script:link.State -eq 'Opened') { throw }; Unlink; if ($try -eq 2) { throw } } }
}
function Made { if (Test-Path "$vmHome/machine.json") { [IO.File]::ReadAllText("$vmHome/machine.json") | ConvertFrom-Json } }
# Somebody is signed in and the waiter is at work.
function Ready { try { [bool](In-Machine { $w = Get-Content C:\box\waits.txt -ErrorAction SilentlyContinue; $w -and (Get-Process -Id $w -ErrorAction SilentlyContinue) -and (Get-Process explorer -ErrorAction SilentlyContinue) }) } catch { $false } }
# Windows is installed in there and its desktop is up. More is needed before a run can use it.
function Signed-In { try { [bool](In-Machine { @(Get-Process explorer -ErrorAction SilentlyContinue).Count -gt 0 }) } catch { $false } }
# The machine's own keyboard, from outside. Windows takes it for a real one and hears it on its lock screen too, where nothing that runs in there can press a key.
function At-Keyboard([string]$How, [hashtable]$With) { $r = Get-CimInstance -Namespace root/virtualization/v2 -ClassName Msvm_ComputerSystem -Filter "ElementName='$machine'" | Get-CimAssociatedInstance -ResultClassName Msvm_Keyboard | Invoke-CimMethod -MethodName $How -Arguments $With; if ($r.ReturnValue) { throw "the machine's keyboard refused $How ($($r.ReturnValue))" } }
function Strike([uint32]$Key) { At-Keyboard 'TypeKey' @{ keyCode = $Key } }
# LogonUI draws the lock screen, and it runs for as long as that is up.
function At-Lock { [bool](In-Machine { [bool](Get-Process LogonUI -ErrorAction SilentlyContinue) }) }
function Lock-Is([bool]$Up, [double]$Seconds) { $w = [Diagnostics.Stopwatch]::StartNew(); while ((At-Lock) -ne $Up) { if ($w.Elapsed.TotalSeconds -gt $Seconds) { return $false }; Start-Sleep -Milliseconds 100 }; $true }
# What a scenario may have a hand do there, and nothing else. The password is typed on the lock screen only, never into a window, and no answer has it.
function Hand([string]$Does) {
  $win = [uint32]0x5B
  switch -CaseSensitive ($Does) {
    'lock' { At-Keyboard 'PressKey' @{ keyCode = $win }; Strike 0x4C; At-Keyboard 'ReleaseKey' @{ keyCode = $win }; if (-not (Lock-Is $true 15)) { throw 'the lock screen did not come within 15 s' }; return 'done' }
    'lock and hold' { At-Keyboard 'PressKey' @{ keyCode = $win }; Strike 0x4C; if (-not (Lock-Is $true 15)) { At-Keyboard 'ReleaseKey' @{ keyCode = $win }; throw 'the lock screen did not come within 15 s' }; return 'done' }
    'let go' { At-Keyboard 'ReleaseKey' @{ keyCode = $win }; return 'done' }
    'sign in' {
      foreach ($try in 1..3) {
        if (-not (At-Lock)) { if ($try -gt 1) { return 'done' }; throw 'nothing is locked' }
        # The field for the password is there at once: this account gets no picture before it, and an Enter for that sent an empty word off (27 December). After a wrong word there is a button, and Enter brings the field back. Nobody out here is told when.
        if ($try -gt 1) { Strike 0x0D; Start-Sleep -Milliseconds 2000 }
        At-Keyboard 'TypeText' @{ asciiText = (Its-Secret) }; Strike 0x0D; if (Lock-Is $false 10) { return 'done' }
      }
      throw 'it is still locked after three tries'
    }
  }
  throw "refused: '$Does' is nothing that a hand does here"
}
# A picture of the machine's screen as a file beside it, and how much of it is not black, in percent. Hyper-V gives 16 bits a pixel.
function Take-Picture([string]$File) {
  $ns = 'root\virtualization\v2'; $wide = 1280; $high = 720
  $cs = Get-WmiObject -Namespace $ns -Class Msvm_ComputerSystem -Filter "ElementName='$machine'"; $set = $cs.GetRelated('Msvm_VirtualSystemSettingData', 'Msvm_SettingsDefineState', $null, $null, $null, $null, $false, $null) | Select-Object -First 1
  $r = (Get-WmiObject -Namespace $ns -Class Msvm_VirtualSystemManagementService).GetVirtualSystemThumbnailImage($set.__PATH, $wide, $high); if ($r.ReturnValue -or -not $r.ImageData) { throw "Hyper-V gave no picture ($($r.ReturnValue))" }
  $bytes = [byte[]]$r.ImageData; Add-Type -AssemblyName System.Drawing; $b = New-Object Drawing.Bitmap $wide, $high, ([Drawing.Imaging.PixelFormat]::Format16bppRgb565)
  $d = $b.LockBits((New-Object Drawing.Rectangle 0, 0, $wide, $high), 'WriteOnly', $b.PixelFormat); [Runtime.InteropServices.Marshal]::Copy($bytes, 0, $d.Scan0, [math]::Min($bytes.Length, $d.Stride * $high)); $b.UnlockBits($d)
  $null = New-Item -ItemType Directory -Force (Split-Path $File); $b.Save($File); $b.Dispose()
  $n = $lit = 0; for ($i = 0; $i -lt $bytes.Length - 1; $i += 802) { $n++; if ($bytes[$i] -or $bytes[$i + 1]) { $lit++ } }; [int](100 * $lit / $n)
}
function Off { Unlink; if ((Get-VM $machine -ErrorAction Stop).State -ne 'Off') { Stop-VM $machine -TurnOff -Force -WarningAction SilentlyContinue -ErrorAction Stop } }
# Back to the checkpoint: Windows as it was then, running, with the desktop up. Seconds until it ran and until it answered. $For: the kit that is wanted. There is a second checkpoint for one kit,
# with that in it, and whoever wants this very one gets there instead.
function Back([string]$For) {
  $to = if ($For -and (Test-Path "$vmHome/kept.txt") -and [IO.File]::ReadAllText("$vmHome/kept.txt") -eq $For) { Get-VMSnapshot -VMName $machine -Name $withKit -ErrorAction SilentlyContinue }; $kept = [bool]$to
  if (-not $kept) { $to = Get-VMSnapshot -VMName $machine -Name $checkpoint -ErrorAction Stop }; $w = [Diagnostics.Stopwatch]::StartNew(); Off
  Restore-VMSnapshot -VMSnapshot $to -Confirm:$false -ErrorAction Stop; if ((Get-VM $machine).State -ne 'Running') { Start-VM $machine -ErrorAction Stop }; $runs = $w.Elapsed.TotalSeconds
  while (-not (Ready)) { if ($w.Elapsed.TotalSeconds -gt 90) { throw "the machine went back to its checkpoint in $([math]::Round($runs, 1)) s and did not answer within 90 s" }; Start-Sleep -Milliseconds 200 }
  $answers = $w.Elapsed.TotalSeconds
  In-Machine { param($now) Set-Date -Date ([datetime]::new($now, 'Utc').ToLocalTime()) | Out-Null } @([DateTime]::UtcNow.Ticks) # it woke up at the time of the checkpoint
  @{ kept = $kept; runs = [math]::Round($runs, 1); answers = [math]::Round($answers, 1); busy = [int](Get-CimInstance Win32_PerfFormattedData_PerfOS_Processor -Filter "Name='_Total'").PercentProcessorTime }
}
# The machine as it is now becomes that second checkpoint, in the place of the one before. Only straight from the first one: a chain of them would grow, and with each link less would be left of the
# 60 minutes after which this Windows, never activated, ends itself. Whoever asks has brought a kit in and run nothing of it.
function Keep([string]$For) {
  if (-not $For) { throw 'say which kit it is' }; $was = (Get-VM $machine -ErrorAction Stop).ParentSnapshotName; if ($was -ne $checkpoint) { throw "it came from '$was' and not from '$checkpoint'" }
  $w = [Diagnostics.Stopwatch]::StartNew(); [IO.File]::Delete("$vmHome/kept.txt"); Get-VMSnapshot -VMName $machine -Name $withKit -ErrorAction SilentlyContinue | Remove-VMSnapshot -Confirm:$false -ErrorAction Stop
  Checkpoint-VM -Name $machine -SnapshotName $withKit -ErrorAction Stop; while (-not (Ready)) { if ($w.Elapsed.TotalSeconds -gt 90) { throw 'the machine did not answer within 90 s of its checkpoint' }; Start-Sleep -Milliseconds 200 }
  [IO.File]::WriteAllText("$vmHome/kept.txt", $For); [math]::Round($w.Elapsed.TotalSeconds, 1)
}
# Files pass through two folders beside the machine, by a plain name.
function Plain([string]$Name) { if ($Name -notmatch '^[\w-][\w.-]*$') { throw "'$Name' is not a plain file name" }; $Name }
# In it goes as a disc, in a drive that the machine has for that long. PowerShell Direct carries 8 MB a second, which was 15 % of the time of all turns.
# AutoPlay is off in there by then, as what it says would lie on the desktop that the scenario looks at. All of it is gone with the next way back to the checkpoint.
function Into([string]$Name) {
  $file = "$vmHome/in/$(Plain $Name)"; $disc = "$vmHome/in/disc.iso"; $drive = $null
  try {
    $size = ([IO.FileInfo]$file).Length; & "$env:WINDIR\System32\tar.exe" -cf $disc --format=iso9660 -C "$vmHome/in" $Name; if ($LASTEXITCODE) { throw "the disc for $Name could not be written ($LASTEXITCODE)" }
    In-Machine { $k = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\AutoplayHandlers'; if (-not (Test-Path $k)) { New-Item $k -Force | Out-Null }; Set-ItemProperty $k DisableAutoplay 1 -Type DWord }
    $drive = Add-VMDvdDrive -VMName $machine -Path $disc -Passthru -ErrorAction Stop
    In-Machine { param($name, $size)
      $to = "C:\box\$name"; $w = [Diagnostics.Stopwatch]::StartNew()
      while (-not ($from = @([IO.DriveInfo]::GetDrives() | Where-Object { $_.DriveType -eq 'CDRom' -and $_.IsReady -and [IO.File]::Exists("$($_.Name)$name") })[0])) { if ($w.Elapsed.TotalSeconds -gt 20) { throw "the disc with $name did not show up in the machine within 20 s" }; Start-Sleep -Milliseconds 50 }
      [IO.File]::Copy("$($from.Name)$name", $to, $true); [IO.File]::SetAttributes($to, 'Normal'); $n = ([IO.FileInfo]$to).Length; if ($n -ne $size) { throw "$name has $n bytes in the machine and $size outside" }
    } @($Name, $size)
  } finally { if ($drive) { Remove-VMDvdDrive -VMDvdDrive $drive -ErrorAction Stop }; foreach ($f in $disc, $file) { [IO.File]::Delete($f) } }
}
function Out-Of([string]$Name) { $null = New-Item -ItemType Directory -Force "$vmHome/out"; Copy-Item "C:\box\$(Plain $Name)" "$vmHome/out/$Name" -FromSession (Link) -Force -ErrorAction Stop }

# The words, for whoever asks from outside. A command goes into the machine only, and what it gives has to survive as JSON.
function Do-Word([string]$Word, $With) {
  switch -CaseSensitive ($Word) {
    'state' { $v = Get-VM $machine -ErrorAction SilentlyContinue; return @{ state = $(if ($v) { "$($v.State)" } else { 'none' }); made = Made } }
    'ready' { return Ready }
    'back' { return Back $With.for }
    'keep' { return Keep $With.for }
    'off' { Off; return $true }
    # As text already in the machine: what comes out of PowerShell Direct carries marks of its own that JSON would show.
    'inside' { return "$(In-Machine { param($do, $with) $r = & ([scriptblock]::Create($do)) @with; if ($null -ne $r) { ConvertTo-Json -InputObject $r -Depth 5 -Compress } } @($With.do, @($With.with)))" }
    'hand' { return Hand $With.does }
    'into' { Into $With.name; return $true }
    'outof' { Out-Of $With.name; return $true }
    'fetched' { [IO.File]::Delete("$vmHome/out/$(Plain $With.name)"); return $true }
    # The kit: which files are there and how old, one more packet of them, and what goes, with the new list.
    'have' { return "$(In-Machine { if (Test-Path C:\box\have.tsv) { [IO.File]::ReadAllText('C:\box\have.tsv') } })" }
    'unpack' { In-Machine { param($name) & C:\Windows\System32\tar.exe -xf "C:\box\$name" -C C:\Users\WDAGUtilityAccount\Desktop; $code = $LASTEXITCODE; [IO.File]::Delete("C:\box\$name"); if ($code) { throw "unpacking failed ($code)" } } @(Plain $With.name); return $true }
    'settle' { In-Machine { param($gone, $have) foreach ($g in $gone) { [IO.File]::Delete("C:\Users\WDAGUtilityAccount\Desktop\$g") }; [IO.File]::WriteAllText('C:\box\have.tsv', $have) } @(@($With.gone | Where-Object { $_ }), $With.have); return $true }
  }
  throw "refused: '$Word' is not on the list"
}
