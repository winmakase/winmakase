<#
.SYNOPSIS
Step 1 for the rig's virtual machine, on the PC whose Hyper-V would have it: reads what the next steps need and says what is right and what is wrong. It makes,
changes and starts nothing, and writes no file. Windows PowerShell 5.1, as an administrator.
#>
param([int]$MemoryGB = 8, [int]$Processors = 4, [int]$DiskGB = 80)
$ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'; $machine = if ("$PSScriptRoot" -match '[\\/](winmakase-rig[0-9]?)[\\/][\w-]+$') { $Matches[1] } else { throw "put it into the machine's own folder, D:/vm/winmakase-rig/agent" }; $wrong = 0
function Is([string]$What, [scriptblock]$Do) { $said = try { "$(& $Do)" } catch { "WRONG $($_.Exception.Message)" }; if ($said -match '^WRONG') { $script:wrong++; "WRONG  ${What}: $($said -replace '^WRONG ?')" } else { "right  ${What}: $said" } }
"$(Get-Date -Format s) on $env:COMPUTERNAME"
Is 'Windows PowerShell' { if ($PSVersionTable.PSVersion.Major -eq 5) { "$($PSVersionTable.PSVersion)" } else { "WRONG this is $($PSVersionTable.PSVersion): start it with powershell and not with pwsh" } }
Is 'an administrator' { if (([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) { 'yes' } else { 'WRONG no, and the TPM of the machine needs one' } }
Is 'Hyper-V answers' { $h = Get-VMHost -ErrorAction Stop; "$($h.LogicalProcessorCount) processors, newest kind of machine $((Get-VMHostSupportedVersion | Select-Object -Last 1).Version)" }
Is 'machines there' { $v = @(Get-VM -ErrorAction Stop); "$($v.Count), $(@($v | Where-Object Name -eq $machine).Count) of them called $machine" }
Is 'a machine gets a TPM' { if ((Get-Command Enable-VMTPM, Set-VMKeyProtector -ErrorAction Stop).Count -eq 2) { 'the two commands are there. Whether they work shows only with a machine' } }
Is 'its keyboard can be reached' { if (Get-CimClass -Namespace root/virtualization/v2 -ClassName Msvm_Keyboard -ErrorAction Stop) { 'yes' } }
Is 'its screen can be 1920 x 1080' { if ((Get-Command Set-VMVideo -ErrorAction Stop).Parameters.ContainsKey('ResolutionType')) { 'yes' } else { 'WRONG Set-VMVideo knows no size' } }
Is 'memory' { $m = [math]::Round((Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory / 1MB, 1); if ($m -ge $MemoryGB + 6) { "$m GB free, the machine would take $MemoryGB" } else { "WRONG $m GB free, and the machine would take $MemoryGB" } }
Is 'processors' { $n = (Get-CimInstance Win32_ComputerSystem).NumberOfLogicalProcessors; if ($n -ge 2 * $Processors) { "$n, the machine would take $Processors" } else { "WRONG $n, and the machine would take $Processors" } }
Is 'room on D:' { $g = [int]((New-Object IO.DriveInfo 'D').AvailableFreeSpace / 1GB); if ($g -ge $DiskGB) { "$g GB free, the machine takes $DiskGB at most" } else { "WRONG $g GB free, and the machine takes up to $DiskGB" } }
Is 'the kind of disk' { $n = (Get-Partition -DriveLetter D).DiskNumber; $d = Get-PhysicalDisk | Where-Object DeviceId -eq "$n"; "$($d.MediaType), $($d.BusType)" }
Is 'the ISO' { $f = @(Get-ChildItem D:/vm/iso/*.iso -ErrorAction SilentlyContinue | Sort-Object LastWriteTime)[-1]; if ($f) { "$($f.Name), $($f.Length) bytes" } else { 'WRONG none in D:/vm/iso yet' } }
Is 'Windows can write a disc of answers' { $i = New-Object -ComObject IMAPI2FS.MsftFileSystemImage; $i.FileSystemsToCreate = 3; 'yes' }
Is 'a password can be kept for this PC' { Add-Type -AssemblyName System.Security; $p = [Security.Cryptography.ProtectedData]; $b = [byte[]](1, 2, 3); if ("$($p::Unprotect($p::Protect($b, $null, 'LocalMachine'), $null, 'LocalMachine'))" -eq '1 2 3') { 'yes, tried with three numbers' } else { 'WRONG no' } }
Is 'tar' { if (Test-Path "$env:WINDIR/System32/tar.exe") { 'yes' } else { 'WRONG none in System32' } }
Is 'lines come through as they are' { "$([Console]::OutputEncoding.WebName), $([Console]::InputEncoding.WebName)" }
Is 'how busy it is' { "$([math]::Round(((Get-Counter '\Processor(_Total)\% Processor Time' -SampleInterval 1 -MaxSamples 5).CounterSamples.CookedValue | Measure-Object -Average).Average, 1)) % for 5 s" }
"$wrong wrong"; exit $wrong
