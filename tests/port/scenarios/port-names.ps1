# All monitors go and come back, as with a KVM switch: at the same ports, at others and at ports that were another one's, also while the shell stands still. Each monitor's windows have to be the same ones as before.
# Red on kit fifteen's shell: 7 rounds of 18. On lane1's own three monitors ten of fifteen windows were made anew (monitors/1227-0511-soft-none-short).
# It alone catches windows that go by the port of a monitor, or by a list from before the others were back.
# Not in the gate, as nobody has said yet that it should be.
# Must have run: quickshell, winmakase-hypr
. C:\t\port\Signals.ps1
$three = '2 DEL40A3 Panel_0001 0 0 640 1066', '1 GSM7714 Panel_00002+ 640 0 640 1066', '3 GSM5B09 Panel_03 1280 0 638 1066'; $two = $three[0, 1]; $one = , '1 TXD0001 HDMI 0 0 1918 1066'
Add-Type -Namespace Port -Name Hold -MemberDefinition '[DllImport("ntdll.dll")] public static extern int NtSuspendProcess(IntPtr p); [DllImport("ntdll.dll")] public static extern int NtResumeProcess(IntPtr p);'
Add-Type -Path C:\t\port\Cover.cs; Add-Type -Namespace Port -Name Screens -MemberDefinition '[DllImport("user32.dll")] static extern bool SendNotifyMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  public static void Changed(int w, int h) { SendNotifyMessageW(new IntPtr(0xFFFF), 0x7E, new IntPtr(32), new IntPtr(h << 16 | w)); }'
function Set-Screens([string[]]$Lines) { [IO.File]::WriteAllLines('C:\screens\screens.txt', $Lines); [Desk]::OwnChange(); [Port.Screens]::Changed((Width), (Height)) }
function Bars { @(Shell-Windows | Where-Object { $_.Topmost -and $_.H -eq 26 -and $_.Y -lt 200 }) }
function Docks { @(Shell-Windows | Where-Object { $_.Y -gt (Height) / 2 -and $_.H -gt 60 -and $_.H -lt 400 }) }
function Say($List) { ($List | Sort-Object X | ForEach-Object { "$($_.W)x$($_.H) at $($_.X),$($_.Y)" }) -join ', ' }
# One bar and one dock on each monitor, and no wide one left of a time with a single monitor.
function All-There([int]$Monitors) { $at = @(0, 640, 1280)[0..($Monitors - 1)] -join ' '; foreach ($l in @(Bars), @(Docks)) { if ((($l | Sort-Object X | ForEach-Object X) -join ' ') -ne $at -or @($l | Where-Object { ($_.W -lt 700) -ne ($Monitors -gt 1) }).Count) { return $false } }; $true }
Remove-Item C:\t\home\.local\state\omarchy\monitors\* -Force -ErrorAction SilentlyContinue # places another scenario left behind
Put-Screens $(Hypr-Exe), C:\t\qs\bin\quickshell.exe $three
# A window on each, open before the window manager looks: a later one would go where the focus is.
foreach ($x in 100, 740, 1380) { [Cover]::Show([Cover]::Make($true, $x, 300, 400, 300)) }
Start-Shell | Out-Null; $ms = Until 20 { All-There 3 }; $null = At-Rest { Say (Shell-Windows) } 1000; $count = @(Shell-Windows).Count; Shot 'three'; Check-Screens 3 'at the start'
Check 'each of three monitors has a bar and a dock' ($ms -ge 0) "after $ms ms, bars $(Say (Bars)), docks $(Say (Docks))"
$none = , '9 WinDisc none 0 0 1918 1066'; $ports = '5 DEL40A3 Panel_0001 0 0 640 1066', '4 GSM7714 Panel_00002+ 640 0 640 1066', '6 GSM5B09 Panel_03 1280 0 638 1066'
function Made { @(Get-ChildItem C:\t\home\.local\state\winmakase\logs\shell-*.log | Get-Content | Where-Object { $_ -match ' first-frame ' }).Count }
function Rested { @(Get-ChildItem C:\t\home\.local\state\winmakase\logs\hypr-*.log | Sort-Object CreationTime | Get-Content | Where-Object { $_ -match ' noren-monitors us=\d+ count=(\d+) .*\bsets=(\d+) .*\bcover_us=(\d+)' } | ForEach-Object { [pscustomobject]@{ Count = [int]$Matches[1]; Sets = [int]$Matches[2]; Cover = [int]$Matches[3] } }) }
function Counts { $l = @(); Get-ChildItem C:\t\home\.local\state\winmakase\logs\shell-*.log | Sort-Object CreationTime | Get-Content | ForEach-Object { if ($_ -match ' screens count=(\d+) away=(\d)(?: lost=(\d+))?') { if ($Matches[1] -eq 3 -and $Matches[2] -eq 0 -and [int]$Matches[3] -eq 0) { $l = @() } else { $l += [int]$Matches[1] } } }; $l }
$told2 = @(Hyprctl monitors | ForEach-Object { $_ } | ForEach-Object description); $all = { param($Off) $rules = @($told2 | ForEach-Object { 'hl.monitor({ output = "desc:' + $_ + '", disabled = ' + $Off + ' })' }) -join '; '; [Desk]::Request($hyprPipe, "eval $rules") | Out-Null }
$again = '15 DEL40A3 Panel_0001 0 0 640 1066', '14 GSM7714 Panel_00002+ 640 0 640 1066', '16 GSM5B09 Panel_03 1280 0 638 1066'; $mixed = '4 DEL40A3 Panel_0001 0 0 640 1066', '6 GSM7714 Panel_00002+ 640 0 640 1066', '5 GSM5B09 Panel_03 1280 0 638 1066'
function Listed { @(Hyprctl monitors | ForEach-Object { $_ }).Count }
$null = At-Rest { Say (Shell-Windows) } 1000; $had = @(Shell-Windows).Count; $made = Made; $bad = @{}; $n = 0; $now3 = $three
foreach ($turn in 1..2) { foreach ($to in @('the same ports', $ports), @('other ports', $again), @('ports that were another one''s', $mixed)) { foreach ($still in 'neither', 'at the return', 'both times') {
  $n++; $from = $now3
  if ($still -eq 'both times') { $null = [Port.Hold]::NtSuspendProcess($shell.Handle) }
  foreach ($left in 1, 0) { Set-Screens $from[0..$left]; Pause 200 'the next one goes, as on lane1' }
  if ($still -eq 'both times') { $null = Listed; $null = [Port.Hold]::NtResumeProcess($shell.Handle); Pause 100 'it hears of it while the window manager still waits' ; $null = Listed }
  & $all 'true'; $a = Until 15 { (Listed) -eq 0 }; $b = Until 15 { @(Shell-Windows).Count -eq 0 }; Must "set-up: all are gone, time $n" ($a -ge 0 -and $b -ge 0) "none listed after $a ms, no window $b ms later"; Pause 1500 'somebody is at the other computer'
  $w = @(Counts)
  if ($still -ne 'neither') { $null = [Port.Hold]::NtSuspendProcess($shell.Handle) }
  & $all 'false'; Set-Screens $to[1]; $c = Until 15 { (Listed) -eq 3 }
  if ($still -ne 'neither') { Pause 500 'Windows is busy with its screens'; $null = [Port.Hold]::NtResumeProcess($shell.Handle) }
  $ms = Until 20 { All-There 3 }; $null = At-Rest { "$(Say (Shell-Windows)) $(Made)" } 2000 20; $now = Made; $new = $now - $made; $made = $now; $now3 = $to[1]
  if ($new) { $bad[$still] = 1 + $bad[$still] }
  $l = @(Get-ChildItem C:\t\home\.local\state\winmakase\logs\shell-*.log | Sort-Object CreationTime | Get-Content | Where-Object { $_ -match ' screens count=' } | Select-Object -Last 6 | ForEach-Object { ($_ -split ' ')[0].Substring(17) + ' ' + ($_ -replace '^.* screens ', '') })
  Note "time $n, back at $($to[0]), the shell stood still: $still" "$new made anew, all there after $ms ms, listed after $c ms; $($l -join ' | ')"
} } }
foreach ($still in 'neither', 'at the return', 'both times') { Check "the windows are the same ones, the shell standing still: $still" (-not $bad[$still]) "made anew in $([int]$bad[$still]) of $($n / 3)" }
# One that is really gone is let go after all, windows and all, when nothing has changed for 10 s. Until then they are hidden.
Set-Screens $now3[0]; $ms = Until 8 { @(Bars).Count -eq 1 -and @(Docks).Count -eq 1 }; Check 'two monitors are unplugged: their bars are gone from the screen at once' ($ms -ge 0) "after $ms ms, bars $(Say (Bars))"
$ms = Until 25 { @(Counts)[-1] -eq 1 }; Check 'and some seconds later the shell lets go of the two' ($ms -ge 0) "after $ms ms more; $(@(Counts) -join ' ')"
$made = Made; Set-Screens $now3; $ms = Until 15 { All-There 3 }; $null = At-Rest { Made } 1500; Check 'plugged in again they have bars and docks' ($ms -ge 0) "after $ms ms, $((Made) - $made) windows made"
Check 'the shell is alive' (Shell-Alive); Remove-Item C:\screens\screens.txt # without it the library does nothing, for whoever is next here
