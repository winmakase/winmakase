# Monitors behind a KVM switch: the shell starts while there is no display at all, and then the display goes and comes back twice, the first time after it has changed its size.
# It alone catches a shell that uses a monitor that is gone, which ended it on 22 December (port-1222-175315), and a start that nobody sees after which the bar has no widgets
# or the wallpaper isn't there, as on lane1 on 25 December, 06:43; and one that makes all its windows anew each time, for which three monitors waited 6 s. A start with only the monitor's power off is real-card.ps1's, by hand.
# The count of such uses was red three times, by three builds that had the fault (port-kvm-1222-182650, -184208 and -184839). A config can't plant one any more: a screen's object goes with the screen, and what a config held is undefined then.
# Must have run: quickshell, winmakase-hypr
. C:\t\port\Signals.ps1
Add-Type -Path C:\t\port\Screen.cs -ReferencedAssemblies System.Drawing; $third = [int]((Width) / 3)
reg add 'HKLM\SOFTWARE\Microsoft\Windows\Windows Error Reporting\LocalDumps\quickshell.exe' /v DumpType /t REG_DWORD /d 2 /f | Out-Null # everything in memory, not only the stacks
function Log-Count([string]$What) { @(Select-String -Path "$Out\shell-dark.txt" -Pattern $What).Count }
function Places { (Shell-Windows | Sort-Object Y, X, W | ForEach-Object { "$($_.W)x$($_.H) at $($_.X),$($_.Y)" }) -join ', ' }
# How many columns of the bar's left, middle and right third have something in them, and the desktop between the bar and the taskbar.
function Inked { foreach ($i in 0..2) { [Screen2]::Inked($i * $third, 0, $third, 26) } }
function Whole { $n = @(Inked); $n[0] -gt 40 -and $n[1] -gt 40 -and $n[2] -gt 25 }
function Paper { [Screen2]::Take(0, 40, (Width), (Height) - 100) }
function There { [Screen2]::Unlike($lit, (Paper)) -lt 20 }
function Display-Back { Ask-Host 'connect' | Out-Null; Until 40 { [Desk]::InputDesktop() -eq 'Default' -and (Width) -gt 1800 } }
function Display-Gone { Ask-Host 'disconnect' | Out-Null; Must 'set-up: the display is gone' ((Until 20 { [Desk]::InputDesktop() -ne 'Default' }) -ge 0) ([Desk]::InputDesktop()) }

# What has to be there again each time, with a picture of ours.
Start-Shell | Out-Null; [Desk]::SetCursorPos(700, 500) | Out-Null; New-Item -ItemType Directory -Force C:\t\run\pictures | Out-Null; Copy-Item C:\t\port\webp\forest.webp C:\t\run\pictures\forest.webp -Force
$was = Look-Below; $bare = Paper; & C:\t\cmds\omarchy-theme-bg-set.exe /t/run/pictures/forest.webp | Out-Null; $null = Until 10 { (Look-Below) -ne $was }; $null = At-Rest { Look-Below } 1000; $whole = Until 20 { Whole }; $lit = Paper; Shot 'lit'
$far = [Screen2]::Unlike($bare, $lit); Must 'with a display the bar has its widgets and the wallpaper is there' ($whole -ge 0 -and $far -gt 200) "columns $(Inked), $far of 1000 points are not as before the picture"
$places = At-Rest { Places } 1000; Must 'and the shell has its windows' ($places -match 'x26 at 0,0') $places; End-Shell

# The first start of a session, with its cover.
Remove-Item C:\t\home\.local\state\omarchy\background-intro.session-id -ErrorAction SilentlyContinue; Display-Gone; $script:shell = Start-Process C:\t\qs\bin\quickshell.exe -ArgumentList '--no-color -n -p /t/omarchy/shell' -PassThru -NoNewWindow -RedirectStandardOutput "$Out\shell-dark.txt" -RedirectStandardError "$Out\shell-dark.err.txt"; $null = [Desk]::Keep($shell)
$ms = Until 60 { (Ipc shell ping) -match 'ok|pong' }; $done = Until 60 { Log-Count 'startup-reveal-done' }; $null = At-Rest { Log-Count '.' } 2000 15; Must 'the shell starts without a display' ($ms -ge 0) "it answers after $ms ms, cover done $done ms later"
$on = Display-Back; $ms = Until 10 { (Whole) -and (There) }; Shot 'lit-again'
Check 'once the display is there the bar has its widgets' ($on -ge 0 -and (Whole)) "display after $on ms, columns $(Inked)"; Check 'and the wallpaper is there' (There) "both after $ms ms, $([Screen2]::Unlike($lit, (Paper))) of 1000 points are not as they were"

$moved = @(); $new = @(); function Ours { @(Shell-Windows | ForEach-Object { "$($_.Handle)" } | Sort-Object) }
foreach ($n in 1, 2) {
  if (-not (Shell-Alive)) { break }
  # The one time it was seen to die the display had just changed its size.
  if ($n -eq 1) { Ask-Host 'resize 1500 900' | Out-Null; $null = Until 5 { (Width) -lt 1800 } }
  $had = Ours; Display-Gone; Pause 3000 'somebody is at the other computer'; $on = Display-Back; $null = Until 15 { (Places) -eq $places }; $now = At-Rest { Places } 500; if ($now -ne $places) { $moved += "round $($n): $now" }
  $has = Ours; $others = @($has | Where-Object { $_ -notin $had }); if ($others.Count) { $new += "round $($n): $($others.Count) of $($has.Count)" }
  Note "round $n" "display back after $on ms, uses of a screen that is gone $(Log-Count 'dangling screen object'), $(if (Shell-Alive) { "$(@(Shell-Windows).Count) windows" } else { 'dead' })"
}
Check 'the shell outlives it' (Shell-Alive); Check 'its windows are where they were each time' ($moved.Count -eq 0) ($moved -join ' ; ')
Check 'they are the windows it had and not new ones' ($new.Count -eq 0) ($new -join ' ; ')
$ms = Until 10 { (Whole) -and (There) }; Shot 'end'; Check 'and the bar and the wallpaper are whole' ($ms -ge 0) "after $ms ms, columns $(Inked)"
$dangling = Log-Count 'dangling screen object'; Check 'no use of a screen that is gone' ($dangling -eq 0) "$dangling"
