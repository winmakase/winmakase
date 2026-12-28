# The sound panel in Omarchy's bar: a click on its icon that waited longer than two seconds, as the shell stood still, is forgotten, and one that waited less opens it. Then it shows the volume
# that Windows has, and its slider and its switch change it, for the whole and for each program that plays. Windows is asked by Vol.exe, which shares nothing with the shell. The shell is held by Windows and let go again.
# It alone catches a click that lands on what was not there when it was made, a slider that moves and changes nothing, a panel that doesn't hear of a change made elsewhere, and a program that plays and isn't in it.
# Must have run: quickshell, winmakase-hypr
. C:\t\port\Signals.ps1
& C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe /nologo /out:C:\t\run\Vol.exe C:\t\port\Vol.cs | Out-Host
& C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe /nologo /target:winexe /out:C:\t\run\Quiet.exe C:\t\port\Quiet.cs | Out-Host
function Vol { (& C:\t\run\Vol.exe @args | Out-String).Trim() }
function Heard { [double]::Parse(((Vol) -split ' ')[0], [Globalization.CultureInfo]::InvariantCulture) }
$was = Vol 0.37 0; Must 'set-up: Windows has an output, and its volume can be set' ($was -match '^0\.37 on ') $was
Add-Type -Namespace Port -Name Hold -MemberDefinition '[DllImport("ntdll.dll")] public static extern int NtSuspendProcess(IntPtr p); [DllImport("ntdll.dll")] public static extern int NtResumeProcess(IntPtr p);'
Start-Shell | Out-Null; $null = At-Rest { @(Shell-Windows).Count } 1500; Resting; $right = Width; $icon = Sound-Icon
function Open { @(Shell-Windows).Count -gt $resting }

# ---- Clicks that waited ----
# Clicks while the shell stands still and lets it go on so many ms later. How long the click waited, or -1 when the shell was not held.
function Click-Late([int]$Ms) {
  $held = [Port.Hold]::NtSuspendProcess($shell.Handle)
  try { Click $icon 13; $w = [Diagnostics.Stopwatch]::StartNew(); Pause $Ms 'the click waits for a shell that stands still' } finally { $went = [Port.Hold]::NtResumeProcess($shell.Handle) }
  if ($held -or $went) { -1 } else { [int]$w.ElapsedMilliseconds }
}
# First one that is not too old: it shows that a click made meanwhile is kept for the shell, and that it opens the panel.
$waited = Click-Late 600; Must 'set-up: the shell stood still for less than two seconds' ($waited -ge 0 -and $waited -lt 1800) "the click waited $waited ms"
$ms = Until 5 { Open }; Shot 'young'; Must 'a click that waited less than two seconds opens the panel' ($ms -ge 0) "it waited $waited ms, the panel came after $ms ms"
Keys '{ESC}'; Must 'and Escape closes it' (Shut 5) ''
$waited = Click-Late 2600; Must 'set-up: the shell stood still for more than two seconds' ($waited -gt 2100) "the click waited $waited ms"
$answers = Until 10 { (Ipc shell ping) -match 'ok|pong' }; Must 'the shell goes on' ($answers -ge 0) "after $answers ms"
$ms = Until 2 { Open }; Shot 'old'; Check 'a click that waited longer than two seconds does nothing' ($ms -lt 0) "it waited $waited ms, $(if ($ms -lt 0) { 'and no panel came in 2 s' } else { "a panel came after $ms ms" })"
if ($ms -ge 0) { Keys '{ESC}'; $null = Shut 5 }

# ---- The volume ----
Click $icon 13; $ms = Until 5 { Open }; Must 'the next click is heard, and the sound panel opens' ($ms -ge 0) "after $ms ms"
# The slider of the output runs from 358 to 37 px from the right.
function Slider { Look ($right - 362) 128 330 36 }
$rest = At-Rest { Slider } 700; Shot 'panel'; Vol 0.8 0 | Out-Null; $ms = Until 4 { (Slider) -ne $rest }; $null = At-Rest { Slider } 700; Shot 'elsewhere'; Check 'the panel shows a change that was made elsewhere' ($ms -ge 0) "after $ms ms"
Vol 0.21 0 | Out-Null; $null = At-Rest { Slider } 700; Click ($right - 120) 146; $ms = Until 4 { (Heard) -gt 0.6 -and (Heard) -lt 0.95 }; Shot 'slider'; Check 'its slider changes what Windows has' ($ms -ge 0) "from 0.21 to $(Vol)"
Click ($right - 50) 63; $ms = Until 4 { (Vol) -match ' muted ' }; Shot 'muted'; Check 'its switch mutes' ($ms -ge 0) (Vol)
Click ($right - 50) 63; $ms = Until 4 { (Vol) -match ' on ' }; Check 'and turns it on again' ($ms -ge 0) (Vol)

# ---- A program's own volume ----
# The panel's list of programs is the last thing in it, so the cursor ends on the one that plays. Looked at is only where that list is: the rest of the panel is
# not drawn the same to the last point each time it opens (15 points were one shade off in port-audio-1226-000015, and the list was gone).
function Panel { Look ($right - 400) 215 400 525 }
# Without a program the panel ends above that, so a closed one looks the same there. Its head tells that it is open.
function Drawn { Dark ($right - 200) 85 }
Keys '{ESC}'; Must 'the panel closes again' (Shut 5) ''
Click $icon 13; $null = Until 5 { Open }; $alone = At-Rest { Panel } 900; Shot 'alone'
$quiet = Start-Process C:\t\run\Quiet.exe -PassThru; $id = $quiet.Id
$ms = Until 10 { (Vol of $id) -match ' on$' }; Must 'set-up: Windows has the program in its mixer' ($ms -ge 0) (Vol of $id)
$ms = Until 5 { (Panel) -ne $alone }; $null = At-Rest { Panel } 900; Shot 'program'; Check 'the panel shows a program as it begins to play' ($ms -ge 0) "after $ms ms"
Vol of $id 0.5 0 | Out-Null; $whole = Vol; foreach ($n in 1..8) { Keys '{DOWN}' }; Keys '{RIGHT}'
$ms = Until 4 { (Vol of $id) -eq '0.55 on' }; Shot 'louder'; Check 'the right arrow on its row makes the program louder' ($ms -ge 0) "from 0.50 on to $(Vol of $id)"
Keys ' '; $ms = Until 4 { (Vol of $id) -match ' muted$' }; Shot 'silent'; Check 'and Space mutes it' ($ms -ge 0) (Vol of $id)
Check 'and nothing but it' ((Vol) -eq $whole) "the output was $whole and is $(Vol)"
$rest = At-Rest { Panel } 700; Vol of $id 0.9 0 | Out-Null; $ms = Until 4 { (Panel) -ne $rest }; $null = At-Rest { Panel } 700; Shot 'mixer'; Check 'the panel shows a change made in the mixer of Windows' ($ms -ge 0) "after $ms ms"
Keys '{ESC}'; $null = Shut 5; End-All Quiet; Click $icon 13; $null = Until 5 { Open }; $ms = Until 10 { (Drawn) -and (Panel) -eq $alone }; $drawn = Drawn; Shot 'gone'; Check 'a program that has ended is gone from it' ($ms -ge 0) "after $ms ms, the panel is there: $drawn"
Check 'the shell is still running' (Shell-Alive)
