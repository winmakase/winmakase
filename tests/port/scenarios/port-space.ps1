# Two bars change the space they take while another program is slow to hear of it, as after the monitors of a KVM switch have come back: Windows tells every window of each change, and Explorer does the next bar's only then.
# It alone catches a shell that takes such a request back after a second and asks again. Each time Explorer begins anew, and all programs are told of two changes more. On lane3 that made up to six more, and the last bar had its space 3.8 to 13 s after it had asked (25 December).
# Not in the gate, as it has to be red with the shell of kit nine and green with the mend first.
# Must have run: quickshell, winmakase-hypr
. C:\t\port\Signals.ps1
End-All quickshell; $env:WINMAKASE_PROFILE = '1'; New-Item -ItemType Directory -Force C:\t\run\space | Out-Null; Copy-Item C:\t\port\space\shell.qml C:\t\run\space\shell.qml -Force
& C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe /nologo /target:winexe /out:C:\t\run\space\Slow.exe C:\t\port\Slow.cs | Out-Host; Must 'set-up: the slow program is built' ($LASTEXITCODE -eq 0) "exit $LASTEXITCODE"
function Lines-Of { @(Get-ChildItem C:\t\home\.local\state\winmakase\logs\shell-*.log -ErrorAction SilentlyContinue | Sort-Object CreationTime | Get-Content | Where-Object { $_ -match ' appbar space=' }) }
function Count([string[]]$Lines, [string]$What) { @($Lines | Where-Object { $_ -match "space=$What( |$)" }).Count }
function Tell { & C:\t\qs\bin\qs.exe --no-color ipc -n -p C:/t/run/space call -- space @args 2>&1 | Out-String }
function Made { if ("$(Tell made)" -match '^\s*(\d+)\s*$') { [int]$Matches[1] } else { 0 } }
$bars = Start-Process C:\t\qs\bin\quickshell.exe -ArgumentList '--no-color -n -p C:/t/run/space' -PassThru -NoNewWindow -RedirectStandardOutput "$Out\space.txt" -RedirectStandardError "$Out\space.err.txt"; $null = [Desk]::Keep($bars)
# The window manager comes late, as at a sign-in on a busy PC. The shell shows nothing until it knows the monitors, and what it has made by then has to wait: red on 3aad63a4, which let go of the monitor after 10 s and made its bar again.
Must 'set-up: the shell has made its bar' ((Until 20 { (Made) -ge 1 }) -ge 0) "$(Made)"
Pause 11500 'longer than the 10 s after which it lets go of a monitor that was unplugged'; $early = Made; Start-Hypr | Out-Host
Must 'set-up: the bar at the top has its space' ((Until 30 { (Strip) -eq 32 }) -ge 0) "$(Strip)"
$now = Made; Check 'the bar that shows is the one that was made before the window manager came' ($now -eq $early) "$early made before, $now after"
# The bar at the bottom comes, and the one at the top grows while Windows still tells of the first change. Then both go back in the same way.
function Change([string]$Name, [int]$Wait) {
  $file = "$Out\space-$Name.txt"; $slow = Start-Process C:\t\run\space\Slow.exe -ArgumentList $Wait, $file -PassThru; Must "set-up: the other program listens, $Name" ((Until 10 { (Get-Content $file -ErrorAction SilentlyContinue) -match 'ready' }) -ge 0) $file
  $had = (Lines-Of).Count; $w = [Diagnostics.Stopwatch]::StartNew(); $all = @()
  foreach ($to in @('true', 48), @('false', 32)) {
    Tell second $to[0] | Out-Null; Pause 300 'the first change is on its way'; Tell grow $to[1] | Out-Null
    $ms = Until 25 { (Strip) -eq $to[1] }; $all += $ms; $null = At-Rest { "$((Lines-Of).Count) $(@(Get-Content $file).Count)" } ($Wait + 2500) 40
  }
  $l = @(Lines-Of | Select-Object -Skip $had); $told = @(Get-Content $file | Where-Object { $_ -match ' space ' }).Count; Stop-Process -Id $slow.Id -Force
  Note $Name "asked $(Count $l 'asked(-and-there)?'), again $(Count $l 'again'), gone $(Count $l 'gone'), there $(Count $l 'there'); programs told $told times; the top bar had its space after $($all -join ' and ') ms; $(($l | ForEach-Object { ($_ -split ' ')[0].Substring(11) + ' ' + ($_ -split 'space=')[1] }) -join ' ; ')" | Out-Host
  @{ again = (Count $l 'again'); told = $told; there = @($all | Where-Object { $_ -lt 0 }).Count -eq 0 }
}
$quick = Change 'others-quick' 0; $late = Change 'others-slow' 2500
Check 'with quick programs each bar gets its space and asks once' ($quick.there -and $quick.again -eq 0) "asked again $($quick.again) times"
Check 'with a slow one each bar gets its space too' $late.there
Check 'and nobody asks again for what is on its way' ($late.again -eq 0) "asked again $($late.again) times"
Check 'and programs are told no more often than with quick ones' ($late.told -le $quick.told) "$($late.told) times, $($quick.told) with quick ones"
Check 'the shell is still running' (-not $bars.HasExited); End-All quickshell