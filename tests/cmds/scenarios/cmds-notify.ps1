# Red means: a card or its button is lost, letters break on the way, or a command ends with 101 when nobody reads what it says (1228bdf and before).
# Or a card that is sent while the shell stands still is lost (7829048 and before).
# Runs once: nothing here is a matter of chance. The shell is made to stand still, and nobody waits for it to.
# Must have run: quickshell, winmakase-hypr
# A notification with buttons, from omarchy-notification-send to the screen and back. It is the first call after the shell's start,
# and is answered with an id: the port counts its own cards from 1073741824 up.
function Native([string]$Exe, [string]$Arguments = '') {
  $i = New-Object Diagnostics.ProcessStartInfo $Exe, $Arguments; $i.UseShellExecute = $false; $i.CreateNoWindow = $true; $i.RedirectStandardOutput = $true; $i.StandardOutputEncoding = [Text.Encoding]::UTF8
  $p = [Diagnostics.Process]::Start($i); $o = $p.StandardOutput.ReadToEndAsync(); if (-not $p.WaitForExit(60000)) { $p.Kill(); return 'no answer in 60 s' }; $script:code = $p.ExitCode; $o.Result -replace "`r", ''
}

Check-Omarchy 'before'
Limit 'the shell answers' (Start-Shell) 30000
$send = 'C:\t\cmds\omarchy-notification-send.exe'; $x = (Width) - 25; $y = 38 <# above the sign that closes a card #>; $pressed = 'C:\t\run\pressed.txt'
# What a button runs here writes its arguments down. The last one has the space and the plus of a real monitor's name.
[IO.File]::WriteAllText('C:\t\run\press.sh', 'printf "%s\n" "$@" > /t/run/pressed.txt')
$question = '--sticky -g ! --body-text "Is <this> a real monitor?" "New monitor" --action "Keep it" bash /t/run/press.sh keep --action "Ignore it" bash /t/run/press.sh ignore --with "Panel 00002+"'
# How much of the screen's height at the cards' right edge is a card, whichever and however many they are.
function Carded { $b = New-Object Drawing.Bitmap 1, 500; $g = [Drawing.Graphics]::FromImage($b); try { $g.CopyFromScreen($x, 30, 0, 0, $b.Size); @(0..499 | Where-Object { $c = $b.GetPixel(0, $_); [math]::Abs($c.R - 26) -le 3 -and [math]::Abs($c.G - 27) -le 3 -and [math]::Abs($c.B - 38) -le 4 }).Count } finally { $g.Dispose(); $b.Dispose() } }
$bare = Carded
# How many cards with that title the shell has up, by the file it keeps of them.
function On-Screen([string]$Summary) { [regex]::Matches((Still 'C:\t\home\.local\state\omarchy\notifications\live.json'), '"summary": ?"' + [regex]::Escape($Summary)).Count }
# What it wrote, read once it has closed the file.
function Pressed { (Still $pressed).Trim() }
$asked = [Diagnostics.Stopwatch]::StartNew(); $script:id = ''; $ms = Appears $x $y 8 { $script:id = (Native $send "-p $question").Trim(); $script:took = $asked.ElapsedMilliseconds }
Check 'the question shows' ($ms -ge 0) "$ms ms, the command took $took ms"; Shot 'question'
$answered = $id -match '^\d+$' -and [long]$id -ge 1073741824; Check 'and -p says which it is' ($answered -and $code -eq 0) "'$id', exit $code"
if ($answered) {
  # Sent again with other words, in place of the first. With the same ones Omarchy makes one card of the two by itself, whoever replaces what.
  $other = $question.Replace('New monitor', 'Same monitor').Replace('press.sh keep', 'press.sh kept'); $again = (Native $send "-p -r $id $other").Trim(); $null = Until 8 { On-Screen 'Same monitor' }; Shot 'question-again'; $had = Carded
  Click ($x - 100) $y; $ms = Until 15 { Pressed }
  $got = ((Pressed) -split '\r?\n') -join '|'; Check 'a click on the card runs the first button with the monitor''s name whole' ($got -eq 'kept|Panel 00002+') "$got after $ms ms"
  # A second card would still be there.
  $ms = Until 5 { (Carded) -eq $bare }; Check 'and it goes, and there was only the one' ($had -gt $bare -and $ms -ge 0) "$bare px were a card's before, $had with it, $(Carded) after $ms ms; it was $id, then $again"
  # Icons and letters beyond plain English arrive whole. The button's words take the same way to the shell as the card's.
  $icon = "$([char]0xdb80)$([char]0xdf79)"; $odd = "t$([char]0xe4)xt $([char]0x65e5)$([char]0x672c) $icon"; $q = [string][char]34; Remove-Item $pressed -ErrorAction SilentlyContinue
  $ms = Appears $x $y 8 { $null = Native $send "--sticky -g $icon $q$odd$q --action OK bash /t/run/press.sh $q$odd$q" }; Shot 'letters'; Click ($x - 100) $y; $null = Until 15 { Pressed }
  $got = Pressed; Check 'icons and letters of other languages arrive whole' ($got -ceq $odd) "card after $ms ms, $("$got".Length) of $($odd.Length) characters, $(@(0..($odd.Length - 1) | Where-Object { "$got"[$_] -cne $odd[$_] }).Count) wrong"; $null = Until 5 { -not (Dark $x $y) }
}
# What the monitor panel and its keys ask for and Windows keeps to itself: Windows' own page for it opens.
function Dismiss([string]$Text) { $null = Native 'C:\t\cmds\omarchy-notification-dismiss.exe' "$([char]34)$Text$([char]34)"; $null = Until 8 { -not (Dark $x $y) } }
function End-Settings { Get-Process SystemSettings -ErrorAction SilentlyContinue | Stop-Process -Force; $null = Until 5 { -not (Get-Process SystemSettings -ErrorAction SilentlyContinue) } }
Dismiss 'New monitor'
$name = (Hyprctl 'monitors' | ForEach-Object { $_ } | Select-Object -First 1).name
foreach ($r in @('scaling', '^\d+(\.\d+)?$'), @('resolution', '^\d+x\d+$'), @('rotate', '^(0|90|180|270)$')) { $v = (Native "C:\t\cmds\omarchy-hyprland-monitor-$($r[0]).exe").Trim(); Check "$($r[0]) can be read" ($v -match $r[1]) $v }
foreach ($r in @('internal-mirror', 'on'), @('resolution', ('--monitor "{0}" 1280x720@60' -f $name)), @('scaling', 'up')) {
  End-Settings; $null = Native "C:\t\cmds\omarchy-hyprland-monitor-$($r[0]).exe" $r[1]; $exit = $code; $ms = Until 20 { Get-Process SystemSettings -ErrorAction SilentlyContinue }; Check "asking for another $($r[0]) opens Windows' settings, and is no success" ($ms -ge 0 -and $exit -eq 1) "after $ms ms, exit $exit"
}
# Whatever that command would open has been asked for before a card that is sent after it.
End-Settings; $null = Native 'C:\t\cmds\omarchy-hyprland-monitor-internal-mirror.exe' 'recover'; $exit = $code; $null = Native $send '--sticky -g ! "The one after it"'; $ms = Until 10 { On-Screen 'The one after it' }
Check 'mirroring that nobody asked for opens nothing' ($ms -ge 0 -and $exit -eq 0 -and -not (Get-Process SystemSettings -ErrorAction SilentlyContinue)) "exit $exit, the card after it came after $ms ms"; Dismiss 'The one after it'
# What the bar asks by itself. The reminders are compared with Omarchy's own script, which finds none either.
function Code([string]$Exe, [string]$Arguments) { (Start-Process "C:\t\cmds\$Exe.exe" $Arguments -PassThru -Wait -WindowStyle Hidden).ExitCode }
$ours = Native C:\t\cmds\omarchy-reminder.exe 'show --json'; $theirs = Native C:\git\usr\bin\bash.exe '/t/omarchy/bin/omarchy-reminder show --json'
Check 'no reminders, in the words of Omarchy''s script' ($ours.Trim() -eq $theirs.Trim() -and $ours -match 'reminders') "$($ours.Trim()) -- $($theirs.Trim())"
$codes = "$(Code omarchy-capture-screenrecording '--status') $(Code omarchy-update-available 'x')"; Check 'nothing is recorded and there is no update' ($codes -eq '1 1') "exit codes $codes"
# The Sandbox has no Bluetooth. The panel starts these commands and doesn't look back, so a card has to say it.
Dismiss 'Bluetooth'; $ms = Appears $x $y 15 { $null = Native C:\t\cmds\omarchy-bluetooth.exe 'on' }; $on = $code; Shot 'card-bluetooth'
$null = Native C:\t\cmds\omarchy-bluetooth.exe 'connect -- AA:BB:CC:00:11:22'; $connect = $code; $null = Native C:\t\cmds\omarchy-bluetooth.exe 'scan'
Check 'without an adapter Bluetooth says so' ($ms -ge 0 -and "$on $connect $code" -eq '1 1 2') "card after $ms ms, exit codes $on $connect $code"; Dismiss 'Bluetooth'
# Windows keeps its night light to itself. The bar's indicator is asked the way a click asks it, and must not claim to be on.
Get-Process SystemSettings -ErrorAction SilentlyContinue | Stop-Process -Force; $ms = Appears $x $y 15 { $null = Ipc nightlight toggle }; Shot 'card-nightlight'
$page = Until 20 { Get-Process SystemSettings -ErrorAction SilentlyContinue }; $lit = Until 15 { (Ipc nightlight status) -match '"enabled":false' }; $status = (Native C:\t\cmds\omarchy-toggle-nightlight.exe '--status').Trim()
Check 'the night light opens Windows'' page, and stays off here' ($ms -ge 0 -and $page -ge 0 -and $lit -ge 0 -and $status -eq '{"enabled":false,"temperature":null}') "card after $ms ms, page after $page ms, off after $lit ms, $status"; Dismiss 'Windows'
Get-Process SystemSettings -ErrorAction SilentlyContinue | Stop-Process -Force # or it stands in front for whoever comes next in this Sandbox
# A reminder that nobody would keep says so. The reminder panel starts Omarchy's script by its full path.
$ms = Appears $x $y 15 { $null = Native C:\t\cmds\omarchy-reminder.exe '5 Look at the oven' }; $exit = $code; Shot 'card-reminder'; Check 'a reminder says that it was not set' ($ms -ge 0 -and $exit -eq 1) "$ms ms, exit $exit"; Dismiss 'This reminder'
# The installer announces an update in a file.
$file = 'C:\t\home\.local\state\winmakase\update-available'; $null = New-Item -ItemType Directory -Force (Split-Path $file); [IO.File]::WriteAllText($file, "winmakase 2.1.0`n")
$said = (Native C:\t\cmds\omarchy-update-available.exe).Trim(); $with = $code; Remove-Item $file; $null = Native C:\t\cmds\omarchy-update-available.exe; Check 'an update is announced only if there is one' ($said -eq 'winmakase 2.1.0' -and "$with $code" -eq '0 1') "'$said', exit codes $with $code"
# A command that hands on to Omarchy's script: the same from Windows, which starts it by a path with backslashes, from bash, and from
# PowerShell, which only waits for a program without a console in a pipe.
foreach ($c in , @('omarchy-reminder', 'show x')) {
  $exe = "C:\t\cmds\$($c[0]).exe"; $said = @((Native $exe $c[1]).Trim()); $codes = @($code)
  $said += (Native C:\git\usr\bin\bash.exe "-c `"$($c[0]) $($c[1])`"").Trim(); $codes += $code
  $said += (Native powershell.exe "-NoProfile -Command `"& '$exe' $($c[1]) | Out-String; exit `$LASTEXITCODE`"").Trim(); $codes += $code
  Check "$($c[0]) answers the same from Windows, bash and PowerShell" ($said[0] -and @($said | ForEach-Object { $_ -replace '\s' } | Select-Object -Unique).Count -eq 1 -and @($codes | Select-Object -Unique).Count -eq 1) "'$($said -join "', '")', exit $($codes -join ' ')"
}
# With nothing in its environment, as some plugins start a script. A build that looks for a library of C's on the PATH doesn't start at all then.
$i = New-Object Diagnostics.ProcessStartInfo 'C:\t\cmds\omarchy-region.exe'; $i.UseShellExecute = $false; $i.CreateNoWindow = $true; $i.EnvironmentVariables.Clear(); $p = [Diagnostics.Process]::Start($i); $code = if ($p.WaitForExit(20000)) { $p.ExitCode } else { $p.Kill(); -1 }
Check 'a command starts with nothing in its environment' ($code -ge 0) "exit $code"

# ---- A card that is sent while the shell stands still ----
Add-Type -TypeDefinition @'
using System; using System.Diagnostics; using System.Runtime.InteropServices;
public static class Still {
  [DllImport("ntdll")] static extern int NtSuspendProcess(IntPtr p);
  [DllImport("ntdll")] static extern int NtResumeProcess(IntPtr p);
  [DllImport("kernel32")] static extern IntPtr OpenProcess(uint a, bool i, int id);
  public static int Stop(int id) { return NtSuspendProcess(OpenProcess(0x800, false, id)); }
  public static int Go(int id) { return NtResumeProcess(OpenProcess(0x800, false, id)); }
}
'@
# Sends a card and lets the shell go on after so many ms. Says how the command ended, after how long, and whether that was before the shell went on.
function Send-Late([int]$Hold) {
  $i = New-Object Diagnostics.ProcessStartInfo $send, '-p --sticky -g ! "Late card" "Sent while the shell stood still"'; $i.UseShellExecute = $false; $i.CreateNoWindow = $true; $i.RedirectStandardOutput = $true; $i.RedirectStandardError = $true
  $stopped = if ($Hold) { [Still]::Stop($shell.Id) } else { 0 }
  try { $w = [Diagnostics.Stopwatch]::StartNew(); $p = [Diagnostics.Process]::Start($i); $o = $p.StandardOutput.ReadToEndAsync(); $e = $p.StandardError.ReadToEndAsync(); $early = $Hold -and $p.WaitForExit($Hold) } finally { if ($Hold) { $went = [Still]::Go($shell.Id) } }
  $null = $p.WaitForExit(40000)
  [pscustomobject]@{ early = $early; exit = $p.ExitCode; took = [int]($p.ExitTime - $p.StartTime).TotalMilliseconds; id = $o.Result.Trim(); said = $e.Result.Trim(); held = ($stopped -eq 0 -and "$went" -in '', '0') }
}
function Say-It($r) { "exit $($r.exit) after $($r.took) ms, id '$($r.id)', said '$($r.said)'" }
$r = Send-Late 0; $ms = Until 5 { Dark $x $y }; Must 'a card is shown and answered while the shell runs' ($r.exit -eq 0 -and $r.id -match '^\d+$' -and $ms -ge 0) (Say-It $r); Dismiss 'Late card'; Must 'and goes again' (-not (Dark $x $y)) 'by its summary'
# Longer than the longest that it has stood still for in our logs, six seconds (95356fd6). The command waits for 25, as busctl does on Linux.
$r = Send-Late 7000; $ms = Until 8 { Dark $x $y }; Shot 'late'; Check 'set-up: the shell stood still for 7 s' $r.held; Check 'a card sent while the shell stands still is answered when it goes on, and shown' (-not $r.early -and $r.exit -eq 0 -and $r.id -match '^\d+$' -and $ms -ge 0) "$(Say-It $r), card after $ms ms"; Dismiss 'Late card'

Shot 'after'
Check 'the shell is still running' (Shell-Alive)
Check-Omarchy 'after'
