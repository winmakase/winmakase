# Explorer and our shell on one screen. First the taskbar: programs that ask Windows for it still get it while the shell's tray has its own window in front of Explorer's.
# Then the room of the bar at the top of the screen, which is taken away, and the bar has to take it back: when another program takes it and says so, as Windows' own call for it does; when Explorer does not hear for some seconds, as at a flip
# of the KVM on lane3 (25 December, 08:47:49; it said no to the bar every 4 s from then on, until 08:53); and when Explorer crashes and is away for 6 s (install-1223-234516).
# It alone catches a program that is told of no taskbar, or that hangs in asking; and a bar that lies over the windows from then on. Where the room never comes the bar must not ask for it all day, as each asking makes every window jump.
# Not in here: room that goes while nobody says a word. Until 26 December the bar looked every 3 s for that. It was seen once, with a second user's Explorer on the first user's desktop, and on no PC of ours.
# port-taskbar was a scenario of its own until 26 December: both end Explorer.
# Must have run: quickshell
. C:\t\port\Signals.ps1
Add-Type -Path C:\t\port\Strip.cs; Add-Type -Path C:\t\port\Cover.cs
$rigHypr = ${function:Start-Hypr}; function Start-Hypr { & $rigHypr -Fake }

# ---- The taskbar ----

& C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe /nologo /out:C:\t\run\Taskbar.exe C:\t\port\Taskbar.cs | Out-Host
function Ask { (& C:\t\run\Taskbar.exe @args | Out-String).Trim() }
$good = 'init=0x00000000 progress=0x00000000 band=same rect=same'
# What is left of Explorer: its taskbar, its desktop, its process.
function Explorers { $v = @([Desk]::Visible()); "taskbar $(@($v | Where-Object { $_.Class -eq 'Shell_TrayWnd' }).Count), desktop $(@($v | Where-Object { $_.Class -eq 'Progman' }).Count), processes $(@(Get-Process explorer -ErrorAction SilentlyContinue).Count)" }
Note 'without the shell, with the desktop in front' "$(Ask front); $(Ask another); $(Ask another)"
# With an ordinary program in front, as it is while somebody works.
$program = [Cover]::Make($true, 300, 150, 900, 500); [Cover]::Show($program); $null = Until 5 { [Desk]::GetForegroundWindow() -eq $program }
$known = "$(Ask front); $(Ask another)"; Check 'set-up: without the shell a taskbar that is put in front stays there' ($known -eq 'still first after 3 s; still first after 3 s') $known
$alone = Ask; Check 'without the shell Windows gives the taskbar' ($alone -match "first=explorer $good") $alone; $pos = ($alone -split 'pos=')[1]
Start-Shell | Out-Null; Until 20 { (Ask) -match "first=quickshell $good" } | Out-Null
$s = Ask; Check 'with the shell in front it does too' ($s -match "first=quickshell $good" -and ($s -split 'pos=')[1] -eq $pos) $s
# Where Explorer's own taskbar begins: it goes down when it hides itself.
function Bar-Top { ([Desk]::Visible() | Where-Object { $_.Class -eq 'Shell_TrayWnd' -and $_.Process -ne $shell.Id } | Select-Object -First 1).Y }
$top = Bar-Top; Ask state 1 | Out-Null; $hid = Until 8 { (Bar-Top) -gt $top }; Check 'set-up: the taskbar hides itself when it is told to' ($hid -ge 0) "from $top to $(Bar-Top) after $hid ms"
$null = Until 5 { (Ask) -match "first=quickshell $good" }; $s = Ask; Check 'the place follows a taskbar that hides itself' ($s -match "first=quickshell $good") $s; Ask state 0 | Out-Null; $null = Until 8 { (Bar-Top) -eq $top }
Stop-Process -Name explorer -Force; $ms = Until 60 { (Ask) -match "first=quickshell $good" }; Check 'and after Explorer has started again' ($ms -ge 0) "$(Ask), after $ms ms"
$s = At-Rest { Ask } 3000 20; Check 'and still does later' ($s -match "first=quickshell $good") $s
foreach ($n in 1..2) { $s = "$(Ask front); $(Ask another)"; Check "the shell's tray is the first again when Explorer's or another is put in front, time $n" (@($s -split '; ' | Where-Object { $_ -match '^first for ([\d.]+) ms.* then quickshell$' -and [double]$Matches[1] -lt 100 }).Count -eq 2) $s }
$s = Ask hide; Check 'hiding and showing the taskbar through it changes nothing' ($s -eq 'first=quickshell visible=False explorer=True') $s
$before = Explorers; $q = Ask quit; $null = Until 5 { (Explorers) -ne $before }; $with = At-Rest { Explorers } 2000; Note 'after somebody told the taskbar to quit' "$q, then $(Ask), Explorer before: $before, after: $with"
# The taskbar is gone then and Explorer may stay without one, so it is ended for Windows to start it again.
End-All explorer; Explorer-Back
$ms = Until 60 { (Ask) -match "first=quickshell $good" }; Check 'the tray outlives a request to quit' ($ms -ge 0) "$(Ask), after $ms ms"
Check 'the shell is still running after a taskbar that went' (Shell-Alive); [Cover]::Hide($program)

# ---- The room of the bar ----

$winlogon = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon'
function Explorer { Get-Process explorer -ErrorAction SilentlyContinue | Where-Object { [Strip]::Tray($_.Id) -ne [IntPtr]::Zero } | Select-Object -First 1 }
function Take { [Strip]::Take((Width), (Height)) }
# What the shell that runs last wrote of the bar's room.
function Spaces { $l = @(); Get-ChildItem C:\t\home\.local\state\winmakase\logs\shell-*.log | Sort-Object CreationTime | Get-Content | ForEach-Object { if ($_ -match ' shell start ') { $l = @() } elseif ($_ -match ' appbar space=(\S+) ') { $l += $Matches[1] } }; $l }
try {
  $ms = Until 20 { [Strip]::Tray($shell.Id) -ne [IntPtr]::Zero -and (Strip) -eq 26 }; $null = At-Rest { Strip } 2000; Must 'the bar has its room' ($ms -ge 0) "$(Strip) px"

  Take; $none = Strip; $ms = Until 20 { (Strip) -eq 26 }; Must 'set-up: the room can be taken' ($none -eq 0) "$none px"; Check 'it has it again when another program took it' ($ms -ge 0) "$(Strip) px after $ms ms"; $null = At-Rest { Strip } 1000

  $explorer = Explorer; try { $failed = Once { $null = [Strip]::Freeze($explorer); Take } 'shell appbar call=remove ms=', 'shell appbar call=new ms=' 40 } finally { $null = [Strip]::Thaw($explorer) }
  Must 'set-up: Explorer stood still and did not hear the bar' ($failed -ge 0) "the bar was refused $failed ms after that began"
  $ms = Until 25 { (Strip) -eq 26 }; $null = At-Rest { Strip } 4000 20; Check 'and after Explorer did not hear it for a while, for good' ($ms -ge 0 -and (Strip) -eq 26) "$(Strip) px, first after $ms ms"

  # Another program starts Explorer again, as the keeper does, and not Windows.
  Set-ItemProperty $winlogon AutoRestartShell 0 -Type DWord; $old = Explorer; [Strip]::Hear(); Note 'Explorer crashes on purpose' "process $($old.Id)"; [Strip]::Crash($old.Id); $gone = Until 40 { $old.HasExited }
  Get-Process explorer -ErrorAction SilentlyContinue | Stop-Process -Force; Pause 6000 'Explorer is away for as long as it was on install-1223-234516'; powershell -NoProfile -Command 'Start-Process explorer.exe'; $came = Until 30 { Explorer }
  Must 'set-up: Explorer crashed and is there again' ($gone -ge 0 -and $came -ge 0 -and (Explorer).Id -ne $old.Id) "gone after $gone ms, its taskbar $came ms after the start"
  $ms = Until 25 { (Strip) -eq 26 }; $null = At-Rest { Strip } 4000 20; Check 'and after Explorer crashed and was away for 6 s' ($ms -ge 0 -and (Strip) -eq 26) "$(Strip) px, first after $ms ms; all windows heard: $([Strip]::Heard())"

  # While monitors come back Explorer says yes to a bar and there is no room (lane1, 26 December, kit twelve's first try: two of three bars, 9 of 9 returns with one monitor staying, and not back after 130 s). Kit eleven asked again after a second; the shell of the first try never did.
  # Here an Explorer of ours does it. Windows' own gives the room again each time that somebody takes it, and only one that had crashed beside a shell before d92a3d9b let it go (deny-look-1227-131425), which this row stood on until then.
  $dir = 'C:\t\run\silent'; New-Item -ItemType Directory -Force $dir | Out-Null; [IO.File]::WriteAllText("$dir\say.txt", '2')
  & C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe /nologo /target:winexe /out:$dir\explorer.exe C:\t\port\Silent.cs | Out-Host; Must 'set-up: our own Explorer is built' ($LASTEXITCODE -eq 0) "exit $LASTEXITCODE"
  End-Shell; $null = Until 10 { (Strip) -eq 0 }; [IO.File]::WriteAllText("$dir\room.txt", '3 26'); $ours = Start-Process $dir\explorer.exe -PassThru; Must 'set-up: our own Explorer has a tray' ((Until 10 { Test-Path $dir\ready.txt }) -ge 0) ''
  Start-Shell | Out-Null; $ms = Until 20 { (Strip) -eq 26 }; $null = At-Rest { Strip } 2000; $said = @(Spaces); Must 'set-up: the bar was told yes and had no room' ($said[0] -eq 'asked' -and $said[1] -ne 'there') "said $($said -join ', ')"
  Check 'and it asks again for room that never came' ($ms -ge 0 -and (Strip) -eq 26 -and $said -contains 'again' -and $said[-1] -eq 'there') "$(Strip) px, after $ms ms, said $($said -join ', ')"

  # One that never gives it. Each asking makes every window jump, so the bar gives up after three, and says so once for whoever reads the log.
  End-Shell; Remove-Item "$dir\room.txt"; Take; Start-Shell | Out-Null; $ms = Until 20 { @(Spaces)[-1] -eq 'left' }; Pause 4000 'more than the 3 s between two askings'; $said = @(Spaces)
  $asks = @($said -eq 'again').Count; Must 'set-up: it was told yes and had no room for longer' ($said.Count -and $said -notcontains 'there' -and (Strip) -eq 0) "said $($said -join ', '), $(Strip) px"
  Check 'and gives up after three times, and says so once' ($ms -ge 0 -and $asks -eq 3 -and @($said -eq 'left').Count -eq 1 -and $said[-1] -eq 'left') "after $ms ms, asked again $asks times, said $($said -join ', ')"
  Check 'the shell is still running' (Shell-Alive)
} finally { if ($ours -and -not $ours.HasExited) { Stop-Process -Id $ours.Id -Force }; Set-ItemProperty $winlogon AutoRestartShell 1 -Type DWord; if (-not (Explorer)) { Start-Process explorer.exe } }
