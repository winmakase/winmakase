<#
.SYNOPSIS
Wi-Fi is switched off and on, left and joined again on a real PC, by the commands that the network panel starts. In a kit's gate it is the line "cmds: wifi from lane2-desk".
.DESCRIPTION
Whoever looks after that PC starts it there, in Windows PowerShell on that desktop, without an administrator's rights. It alone catches a fault in all of this: no lane has a Wi-Fi card.
THE PC IS OFF THE NETWORK meanwhile. Whoever is there by Wi-Fi only is cut off, so with -ByItself the script hands itself to a scheduled task and ends at once. Everything it needs has to lie on the PC's own disk.
A second task, "Winmakase test, Wi-Fi back on", is there before anything is switched. Three minutes later it switches Wi-Fi on and joins the network that was there, whatever has become of this script, and needs nothing of ours for it.
Both tasks take themselves away. -Switch tries only off and on.
It joins only the network that Windows knows already. To join another, our program first saves it with its passphrase, and with a Microsoft account Windows takes that along to the person's other PCs: nothing here may do so.
The network's name is not written into the result.
.EXAMPLE
powershell.exe -ExecutionPolicy Bypass -File C:\test\real\wifi.ps1 -Zip C:\test\winmakase-omarchy.exe -Out C:\test\out -Place lane2-desk -By 'the laptop tab' -Switch -ByItself
.EXAMPLE
powershell.exe -ExecutionPolicy Bypass -File tests/real/wifi.ps1 -Zip <the kit> -Out <a folder on this disk> -Place lane2-desk -By 'the laptop tab' -ByItself
Before there is a kit, -Zip can be our winmakase-omarchy.exe itself.
#>
param([Parameter(Mandatory)][string]$Zip, [Parameter(Mandatory)][string]$Out, [Parameter(Mandatory)][string]$Place, [Parameter(Mandatory)][string]$By, [switch]$Switch, [switch]$ByItself)
$ErrorActionPreference = 'Stop'; . "$PSScriptRoot/result.ps1"; if (Test-Path "$Out/result.json") { throw "$Out has a result already: every run gets a new folder" }
$self = 'Winmakase test, Wi-Fi'
function Later([string]$Name, [string]$Words, $At) {
  $act = New-ScheduledTaskAction -Execute powershell.exe -Argument "-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass $Words"; $set = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -StartWhenAvailable
  $null = Register-ScheduledTask -TaskName $Name -Action $act -Trigger (New-ScheduledTaskTrigger -Once -At $At) -Settings $set -Force
}
if ($ByItself) {
  $words = "-File `"$PSCommandPath`""; foreach ($k in 'Zip', 'Out') { $v = $PSBoundParameters[$k]; if ($v) { $words += " -$k `"$($ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($v))`"" } }
  foreach ($k in 'Place', 'By') { if ($PSBoundParameters[$k]) { $words += " -$k `"$($PSBoundParameters[$k])`"" } }; if ($Switch) { $words += ' -Switch' }
  # A day away, so that only the next line starts it.
  Later $self $words (Get-Date).AddDays(1); Start-ScheduledTask -TaskName $self; "it runs by itself now. $Out/result.json says what came of it"; exit 0
}
$began = [Diagnostics.Stopwatch]::StartNew(); $checks = New-Object Collections.ArrayList; $none = ''; $temp = "$env:TEMP\winmakase-wifi-$PID"; $program = "$temp\winmakase-omarchy.exe"; $null = New-Item -ItemType Directory -Force $temp
function Check([string]$Name, $Pass, $Value = '') { [void]$checks.Add([ordered]@{ name = $Name; pass = [bool]$Pass; value = "$Value" }); "$(if ($Pass) { 'PASS' } else { 'FAIL' }) $($Name): $Value" | Out-Host }
function Until([double]$Seconds, [scriptblock]$Ok) { $w = [Diagnostics.Stopwatch]::StartNew(); while ($w.Elapsed.TotalSeconds -lt $Seconds) { if (& $Ok) { return [int]$w.ElapsedMilliseconds }; Start-Sleep -Milliseconds 100 }; -1 }

# ---- What Windows itself says, not our program ----
# The same few lines are the way back. They stand alone in a file, so that the task needs neither this script nor us.
$radio = @'
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$null = [Windows.Devices.Radios.Radio, Windows.Devices.Radios, ContentType = WindowsRuntime]
$wait = @([WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' })[0]
function Await($Asked, [Type]$For) { $t = $wait.MakeGenericMethod($For).Invoke($null, @($Asked)); $null = $t.Wait(20000); $t.Result }
function Wifi-Radio { Await ([Windows.Devices.Radios.Radio]::GetRadiosAsync()) ([Collections.Generic.IReadOnlyList[Windows.Devices.Radios.Radio]]) | Where-Object { "$($_.Kind)" -eq 'WiFi' } | Select-Object -First 1 }
'@
[IO.File]::WriteAllText("$temp\radio.ps1", $radio); . "$temp\radio.ps1"
function On { "$((Wifi-Radio).State)" -eq 'On' }
function Card { Get-NetAdapter -Physical -ErrorAction SilentlyContinue | Where-Object { $_.NdisPhysicalMedium -eq 9 } | Select-Object -First 1 }
# The network it is in, by Windows' own word, or nothing.
function In-Network { $n = Get-NetConnectionProfile -InterfaceAlias $card.Name -ErrorAction SilentlyContinue | Select-Object -First 1; if ($n) { $n.Name } }
function Known([string]$Name) { (netsh wlan show profiles | Out-String) -match "(?m):\s$([regex]::Escape($Name))\s*$" }
# One of our commands, as the panel starts it.
function Ours([string]$Words) {
  $i = New-Object Diagnostics.ProcessStartInfo $program, "omarchy-network-wifi $Words"; $i.UseShellExecute = $false; $i.CreateNoWindow = $true; $i.RedirectStandardInput = $true; $i.RedirectStandardOutput = $true; $i.RedirectStandardError = $true
  $w = [Diagnostics.Stopwatch]::StartNew(); $p = [Diagnostics.Process]::Start($i); $e = $p.StandardError.ReadToEndAsync(); $o = $p.StandardOutput.ReadToEndAsync(); $p.StandardInput.Close()
  if (-not $p.WaitForExit(40000)) { $p.Kill(); return @{ code = -1; ms = 40000; said = 'no answer in 40 s' } }; @{ code = $p.ExitCode; ms = [int]$w.ElapsedMilliseconds; said = "$($e.Result)$($o.Result)".Trim().Replace($was, '<the network that was there>') }
}
function Told($R) { "exit $($R.code) after $($R.ms) ms$(if ($R.said) { ", $($R.said)" })" }
function Back([string]$What) { $ms = Until 45 { (In-Network) -eq $was }; Check $What ($ms -ge 0) "$(if ($ms -ge 0) { "after $ms ms" } else { 'not in 45 s' })"; $ms -ge 0 }

try {
  # ---- The ground ----
  if ($Zip -like '*.exe') { Copy-Item $Zip $program }
  else { Add-Type -AssemblyName System.IO.Compression.FileSystem; $z = [IO.Compression.ZipFile]::OpenRead((Resolve-Path $Zip).Path); try { $e = @($z.Entries | Where-Object { $_.FullName -match '(^|[\\/])winmakase-omarchy\.exe$' })[0]; [IO.Compression.ZipFileExtensions]::ExtractToFile($e, $program) } finally { $z.Dispose() } }
  $card = Card; if (-not $card) { throw 'STOPPED: this PC has no Wi-Fi card' }; if (-not (On)) { throw 'STOPPED: Wi-Fi is off, and this is no script to change that for good' }
  $was = In-Network; if (-not $was) { throw 'STOPPED: Wi-Fi is in no network, so nothing here could be seen to come back' }; if (-not (Known $was)) { throw "STOPPED: Windows keeps the network that is there under another name than it shows" }
  # The way back first. It takes itself and this script's folder away.
  $back = 'Winmakase test, Wi-Fi back on'; $lines = ". '$temp\radio.ps1'", "`$null = Await ((Wifi-Radio).SetStateAsync('On')) ([Windows.Devices.Radios.RadioAccessStatus]); Start-Sleep 5",
    "if (-not (Get-NetConnectionProfile -InterfaceAlias '$($card.Name)' -ErrorAction Ignore)) { netsh wlan connect name=`"$was`" }", "Unregister-ScheduledTask -TaskName '$back' -Confirm:`$false; Remove-Item '$temp' -Recurse -Force"
  [IO.File]::WriteAllLines("$temp\back.ps1", [string[]]$lines, (New-Object Text.UTF8Encoding $true)); Later $back "-File `"$temp\back.ps1`"" (Get-Date).AddMinutes(3)
  if (-not (Get-ScheduledTask -TaskName $back -ErrorAction SilentlyContinue)) { throw 'STOPPED: there is no way back, so nothing was switched' }

  # ---- The switch ----
  $r = Ours 'off'; $ms = Until 10 { -not (On) }; Check 'the switch turns Wi-Fi off' ($r.code -eq 0 -and $ms -ge 0) (Told $r)
  $r = Ours 'on'; $ms = Until 10 { On }; Check 'and on again' ($r.code -eq 0 -and $ms -ge 0) (Told $r); if (-not (Back 'and the network that was there comes back by itself')) { throw 'it ends here' }

  if ($Switch) { throw 'it ends here' }
  # ---- A network that Windows knows ----
  $r = Ours "disconnect -- `"$($card.Name)`""; $ms = Until 10 { -not (In-Network) }; Check 'it leaves its network' ($r.code -eq 0 -and $ms -ge 0) (Told $r)
  $r = Ours "connect --interface `"$($card.Name)`" -- `"$was`""; Check 'and joins it again without a passphrase' ($r.code -eq 0) (Told $r); $null = Back 'by Windows'' word too'
} catch { if ("$_" -like 'STOPPED: *') { $none = "$_".Substring(9) } elseif ("$_" -ne 'it ends here') { Check 'the script came to its end' $false "$_ $($_.InvocationInfo.PositionMessage)".Replace("$was ", '') } }
finally {
  if ($was -and -not (On)) { $null = Await ((Wifi-Radio).SetStateAsync('On')) ([Windows.Devices.Radios.RadioAccessStatus]) }
  if ($was -and (In-Network) -ne $was) { $null = netsh wlan connect name="$was"; $null = Until 45 { (In-Network) -eq $was } }
  $code = Write-Real $Out $Zip $Place $checks '' $none ([int]$began.Elapsed.TotalSeconds) $PSCommandPath $By; Unregister-ScheduledTask -TaskName $self -Confirm:$false -ErrorAction SilentlyContinue
  if (-not $back) { Remove-Item $temp -Recurse -Force -ErrorAction SilentlyContinue }
}
exit $code
