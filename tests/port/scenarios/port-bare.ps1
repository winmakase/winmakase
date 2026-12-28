# A shell and its themes. First what one opens at a start, how it closes a panel that the window manager could not give the keyboard, and what it holds as themes are switched and the bar is moved.
# Then themes change, each to a wallpaper of 3840 x 2160, and every frame is filmed. Windows' own desktop is magenta for this, so that the film can tell it. Then a wallpaper in WebP, as most of Omarchy's own are.
# It alone catches a change of theme that flashes Windows' desktop or leaves the wallpaper of another theme, and a kit without a reader for WebP; a shell that grows with each change;
# one that opens every font of Windows before its first frame, as 4357abd did with 86 in 4.2 s of its 8 s (port-fonts-before-1225-053131); one that shows Omarchy's defaults as it couldn't read its settings, as b92b2df did after
# 8 of 11 moves on lane2 (port-weight-1225-005158); and a menu that stays open and deaf, or asks for all of the keyboard where on demand is meant, or still asks when it is gone: then Noren gives the keys to the wrong one.
# Omarchy reads the wallpaper that is going once more when the place of the new one has another date, size or file number than when it was last there, and by then its file is gone.
# So the themes come twice, the second time as new copies of the files, and then three that share one picture name.
# port-weight and port-refused were scenarios of their own until 26 December: with the same stand-in for the window manager, each paid for a shell of its own.
# Must have run: quickshell
. C:\t\port\Signals.ps1
# The rig's own Shortcut needs its recorder of frames, and a program may have one only.
function Press([string]$Name) { [Desk]::Request($hyprPipe, "dispatch hl.dsp.global(`"$Name`")") | Out-Null }
End-All fakehypr, winmakase-hypr; $rigHypr = ${function:Start-Hypr}; function Start-Hypr { & $rigHypr -Fake }
Add-Type -AssemblyName System.Drawing; Add-Type -Path C:\t\port\Film.cs -ReferencedAssemblies System.Drawing; Add-Type -Path C:\t\port\Screen.cs -ReferencedAssemblies System.Drawing
Add-Type -ReferencedAssemblies System.Drawing @'
using System; using System.Drawing; using System.Drawing.Imaging; using System.Runtime.InteropServices;
public static class Paint {
  // A picture of 3840 x 2160 with noise in it, which takes as long to read as a photograph.
  public static void Noise(string f, int r, int g, int b, int seed) { var x = new Random(seed); using (var i = new Bitmap(3840, 2160, PixelFormat.Format32bppRgb)) { var d = i.LockBits(new Rectangle(0, 0, 3840, 2160), ImageLockMode.WriteOnly, PixelFormat.Format32bppRgb); var row = new int[3840]; for (var y = 0; y < 2160; y++) { for (var n = 0; n < 3840; n++) { var k = x.Next(24); row[n] = (r + k) << 16 | (g + k) << 8 | (b + k); } Marshal.Copy(row, 0, new IntPtr(d.Scan0.ToInt64() + (long)y * d.Stride), 3840); } i.UnlockBits(d); i.Save(f, ImageFormat.Png); } }
}
'@
$wide = Width; $h = Height; $themes = 'C:\t\home\.config\omarchy\themes'; $n = 0; $colour = @{}
foreach ($t in @('own-one', 'one.png', 40, 120, 60), @('own-two', 'two.png', 40, 60, 130), @('own-three', 'three.png', 130, 60, 40), @('same-one', '1.png', 40, 120, 120), @('same-two', '1.png', 120, 40, 120), @('same-three', '1.png', 80, 80, 80)) {
  $n++; Copy-Item -Recurse C:\t\omarchy\themes\tokyo-night "$themes\$($t[0])" -Force; New-Item -ItemType Directory -Force "$themes\$($t[0])\backgrounds" | Out-Null; Remove-Item "$themes\$($t[0])\backgrounds\*" -Force # an installed kit's theme has pictures of its own, and Omarchy takes the first by name
  [Paint]::Noise("$themes\$($t[0])\backgrounds\$($t[1])", $t[2], $t[3], $t[4], $n); $colour[$t[0]] = $t[2..4]
}
$b = New-Object Drawing.Bitmap 64, 64; $g = [Drawing.Graphics]::FromImage($b); $g.Clear([Drawing.Color]::Magenta); $g.Dispose(); $b.Save('C:\t\run\magenta.bmp', [Drawing.Imaging.ImageFormat]::Bmp); $b.Dispose()
$name = [Runtime.InteropServices.Marshal]::StringToHGlobalUni('C:\t\run\magenta.bmp'); [Desk]::SystemParametersInfoW(20, 0, $name, 3) | Out-Null; $x = $wide - 60; $y = [int]($h / 2)
function Magenta { $p = [Desk]::Pixel($x, $y); $p[0] -gt 240 -and $p[1] -lt 15 -and $p[2] -gt 240 }
$ms = Until 15 { Magenta }; Check "set-up: Windows' own desktop is magenta" ($ms -ge 0) "after $ms ms, at $x,$y $([Desk]::Pixel($x, $y) -join ',')"

# ---- What it opens at a start ----

function Native([string]$Exe, [string]$Arguments) { $i = New-Object Diagnostics.ProcessStartInfo "C:\t\cmds\$Exe.exe", $Arguments; $i.UseShellExecute = $false; $i.CreateNoWindow = $true; $w = [Diagnostics.Stopwatch]::StartNew(); $p = [Diagnostics.Process]::Start($i); if (-not $p.WaitForExit(60000)) { $p.Kill() }; "$($w.ElapsedMilliseconds) ms, exit $($p.ExitCode)" }
function Holds { $p = Get-Process -Id $shell.Id; [pscustomobject]@{ Threads = $p.Threads.Count; Handles = $p.HandleCount; Private = [int]($p.PrivateMemorySize64 / 1MB) } }
function Whole-Screen { Look 0 0 (Width) (Height) }
# Whether the screen has changed since it looked like this, and rests again.
function Settled([string]$Before) { $null = Until 10 { (Whole-Screen) -ne $Before }; $null = At-Rest { Whole-Screen } 1000 8 }
function In-Log([string]$What) { @(Select-String -Path "$Out\shell.txt" -Pattern $What) }

$env:QT_LOGGING_RULES = 'qt.qpa.fonts=true;qt.qpa.screen.updates=true'; Start-Shell | Out-Null; $env:QT_LOGGING_RULES = ''; $null = At-Rest { (Get-Process -Id $shell.Id).Threads.Count } 1500 15
$fonts = (In-Log 'Registering font family').Count; $opened = @(In-Log 'qt\.qpa\.fonts: (?:Populate family:|Populating bitmap font) "(.+)"' | ForEach-Object { $_.Matches[0].Groups[1].Value }); Must 'set-up: the log names the fonts' ($fonts -gt 40) "$fonts"
Note 'fonts registered at startup' "omarchy=$([bool](In-Log 'Registering font family "omarchy"')), JetBrainsMono Nerd Font=$([bool](In-Log 'Registering font family "JetBrainsMono Nerd Font"'))"
Check 'the shell opens only fonts that it draws with' ($opened.Count -ge 1 -and $opened.Count -le 12) "$($opened.Count) of $($fonts): $(($opened | Select-Object -First 20) -join ', ')"
# With a graphics card Qt draws nothing any more once its thread that waits for the monitor has failed, as on lane1 on 25 December, 06:43. No lane has a card, so this asks Qt whether the thread is off.
Check 'Qt has no thread that waits for the monitor' ((In-Log 'QDxgiVSyncService disabled by environment').Count -gt 0)

# ---- A panel that was refused the keyboard ----

# It closes, as at a click beside it: Omarchy's menu, its launcher, a panel of its bar, and the menu once more. What wants no keyboard stays.
Add-Type -Namespace Win -Name Mark -MemberDefinition '[DllImport("user32", CharSet = CharSet.Unicode)] public static extern IntPtr GetPropW(IntPtr h, string n);'
$null = At-Rest { Look-Below } 800; Resting; $mid = [int]($wide / 2)
function Marked { @(Shell-Windows | Where-Object { [Win.Mark]::GetPropW([IntPtr]$_.Handle, 'winmakase-keyboard') -ne [IntPtr]::Zero } | ForEach-Object Handle) }
function Number([long]$Window) { [Win.Mark]::GetPropW([IntPtr]$Window, 'winmakase-keyboard').ToInt64() -shr 2 }
function Refuse([long]$Window, [long]$Number) { [Desk]::Request($hyprPipe, ('emit winmakaserefused>>0x{0:x},{1}' -f $Window, $Number)) | Out-Null }
function Said { @(Get-Content 'C:\t\home\.local\state\winmakase\logs\shell-*.log' -ErrorAction SilentlyContinue | Where-Object { $_ -match ' keyboard-refused ' } | ForEach-Object { ($_ -split ' keyboard-refused ')[1] }) }
foreach ($what in 'menu', 'launcher', 'panel', 'menu again') {
  $null = Once { if ($what -eq 'panel') { Click ($wide - 77) 13 } else { Press $(if ($what -eq 'launcher') { 'omarchy:ipc.omarchy.dock.apps' } else { 'omarchy:menu.root' }) } } $shellOpened
  $null = Until 5 { @(Marked).Count -eq 1 }; $null = At-Rest { Look-Below } 500; $m = @(Marked); Must "set-up: it is open and wants the keyboard, the $what" ($m.Count -eq 1 -and -not (Shut 0.1)) "$($m.Count) marked"; Shot $what.Replace(' ', '-')
  $number = Number $m[0]; if ($what -eq 'menu again') { Refuse $m[0] $before; Pause 1000 'nothing may come of it'; Check 'one that was closed and opened again is not closed by the refusal from before' (@(Marked).Count -eq 1 -and $m[0] -eq $menu -and $number -ne $before) "window $($m[0]), then $menu; wish $number, then $before" } elseif ($what -eq 'menu') { $before = $number; $menu = $m[0] }
  $wish = [Win.Mark]::GetPropW([IntPtr]$m[0], 'winmakase-keyboard').ToInt64() -band 3; $means = if ($what -eq 'panel') { 3 } else { 1 }; Check "the $what asks for $(if ($means -eq 3) { 'it on demand, after it had all of it' } else { 'all of the keyboard' })" ($wish -eq $means) $wish
  Refuse $m[0] $number; $ms = Until 3 { @(Marked).Count -eq 0 }; $shut = Shut 3; Check "the $what closes when it was refused the keyboard" ($ms -ge 0 -and $shut) "after $ms ms, $(@(Shell-Windows).Count) windows of the shell, $resting while nothing is open"
  if ($ms -lt 0) { Keys '{ESC}'; if (-not (Shut 3)) { Keys '{ESC}'; $null = Shut 3 } }
}
$n = @(Said).Count; $was = @(Shell-Windows | ForEach-Object Handle); foreach ($window in $was) { Refuse $window 0 }; Refuse 1 1; Pause 1000 'nothing may come of it'; $now = @(Shell-Windows | ForEach-Object Handle)
Check 'and what wants no keyboard stays: the bar, the dock and the wallpaper' ((Shell-Alive) -and "$was" -eq "$now" -and @(Said).Count -eq $n) "$($was.Count) windows, then $($now.Count); lines: $((Said) -join ' | ')"

# ---- What it holds ----

$names = 'catppuccin', 'nord', 'gruvbox', 'tokyo-night'; $sides = 'left', 'bottom', 'right', 'top'
foreach ($n in 1..5) {
  $look = Whole-Screen; $t = Native 'omarchy-theme-set' $names[$n % 4]; Settled $look; $look = Whole-Screen; $b = Native 'omarchy-bar' "position $($sides[$n % 4])"; Settled $look
  $has = Holds; Note "round $n" "$($has.Threads) threads, $($has.Handles) handles, $($has.Private) MB private, theme $t, bar $b"; if ($n -eq 2) { $was = $has }
}
$null = At-Rest { (Get-Process -Id $shell.Id).Threads.Count } 2000 15; $has = Holds
Check 'threads do not grow from round to round' ($has.Threads -le $was.Threads + 12) "$($was.Threads) after round 2, $($has.Threads) at the end"
Check 'nor handles' ($has.Handles -le $was.Handles * 1.15) "$($was.Handles) after round 2, $($has.Handles) at the end"
Check 'nor memory' ($has.Private -le $was.Private * 1.25) "$($was.Private) MB private after round 2, $($has.Private) at the end"

# Omarchy reads the file as soon as it hears that it is another one, and the command may still have it open.
foreach ($n in 0..7) { Native 'omarchy-bar' "position $($sides[$n % 4])" | Out-Null; Pause 400 'as fast as somebody goes through the four sides' }; $null = At-Rest { Whole-Screen } 1000 8
function Refused { In-Log 'Read of (.+) failed: Unknown failure when opening file' | ForEach-Object { $_.Matches[0].Groups[1].Value } }
$refused = @(Refused); Check 'no read of a file was refused while the bar moved 13 times and the theme changed 5 times' ($refused.Count -eq 0) "$($refused.Count)$(if ($refused) { ': ' + (($refused | Group-Object | ForEach-Object { "$($_.Name) x$($_.Count)" }) -join ', ') })"
# And the same look finds one: shell.json changes in the hands of somebody who lets nobody else read it.
$held = [IO.File]::Open('C:\t\home\.config\omarchy\shell.json', 'Open', 'ReadWrite', 'None'); $held.Position = $held.Length; $held.WriteByte(10); $held.Flush($true); $ms = Until 10 { @(Refused).Count -gt $refused.Count }; $held.Dispose()
Must 'set-up: a read that is refused is found' ($ms -ge 0) "after $ms ms, $(@(Refused).Count - $refused.Count)"
Check 'the shell is still running after all this' (Shell-Alive)

# ---- What a change of theme shows ----

# Where the wallpaper's window is among all, and Windows' desktop.
function Order { $i = 0; $said = foreach ($since in [Desk]::Visible()) { if ($shell -and $since.Process -eq $shell.Id -and $since.W -eq $wide -and $since.H -eq $h) { "the shell's at $i" } elseif ($since.Class -match '^(Progman|WorkerW)$') { "$($since.Class) at $i" }; $i++ }; $said -join ', ' }
function Is-It([string]$Theme) { $p = [Desk]::Pixel($x, $y); $c = $colour[$Theme]; @(0..2 | Where-Object { $p[$_] -lt $c[$_] - 8 -or $p[$_] -gt $c[$_] + 32 }).Count -eq 0 }
function Change([string]$Group, [string]$To) {
  $script:order = ''; $script:round++; $since = [Diagnostics.Stopwatch]::StartNew(); [Film]::Start()
  $p = Start-Process C:\t\cmds\omarchy-theme-set.exe -ArgumentList $To -PassThru -WindowStyle Hidden; $null = [Desk]::Keep($p)
  # The new picture slides in for 840 ms and is changed for a lasting one below it afterwards, so the film goes on for 1.5 s after it was first seen.
  $there = New-Object Diagnostics.Stopwatch; $script:seenAt = -1
  $null = Until 8 { if (-not $script:order -and (Magenta)) { $script:order = "$($since.ElapsedMilliseconds) ms after the start: $(Order)" }; if (Is-It $To) { if (-not $there.IsRunning) { $there.Start(); if ($script:seenAt -lt 0) { $script:seenAt = $since.ElapsedMilliseconds } } } else { $there.Reset() }; $there.ElapsedMilliseconds -ge 1500 }; $null = $p.WaitForExit(20000)
  $t = [Film]::Stop("$Out\film-$script:round-$To.png"); "$script:round-$To`n$t" | Add-Content "$Out\films.txt"; $is = [Desk]::Pixel($x, $y); $right = Is-It $To
  $r = [pscustomobject]@{ Group = $Group; To = $To; Bare = [int][Film]::Showed(255, 0, 255, 0); Right = $right; Order = $script:order }
  Note "change $script:round, $Group, to $To" "Windows' desktop for $($r.Bare) ms, the right wallpaper $right ($($is -join ',')), first seen after $script:seenAt ms, exit $($p.ExitCode)$(if ($r.Order) { ', ' + $r.Order })" | Out-Host; $r
}
[Desk]::SetCursorPos(700, 400) | Out-Null; Note 'the screen can be filmed' ([Film]::Open($wide, $h)); $script:round = 0
# The film and the look at the windows find Windows' desktop when it does show: here the shell is ended while it is filmed.
$null = Until 15 { -not (Magenta) }; $clock = [Diagnostics.Stopwatch]::StartNew(); [Film]::Start(); End-Shell; $ms = Until 10 { Magenta }; $seen = Order; Pause 300 'so long the desktop has to show'; $null = [Film]::Stop("$Out\film-0.png"); $showed = [int][Film]::Showed(255, 0, 255, $clock.ElapsedMilliseconds); Start-Shell | Out-Null
Must "set-up: the film finds Windows' desktop when it shows" ($ms -ge 0 -and $showed -gt 100 -and $seen) "$showed ms of it, seen by a pixel $ms ms after the shell was ended, $seen"
# The first change comes from whatever the shell shows before it has a theme of its own.
$all = @(foreach ($t in 'one', 'two', 'three') { Change 'first time' "own-$t" }; foreach ($t in 'one', 'two', 'three') { Change 'again' "own-$t" }; foreach ($t in 'one', 'two', 'three') { Change 'shared name' "same-$t" })
Check 'after each change the right wallpaper is there' (@($all | Where-Object { -not $_.Right }).Count -eq 0) "$(@($all | Where-Object Right).Count) of $($all.Count)"
foreach ($g in 'again', 'shared name') {
  $these = @($all | Where-Object { $_.Group -eq $g }); Check "Windows' desktop never shows, $g" ($these.Count -eq 3 -and @($these | Where-Object { $_.Bare -gt 0 -or $_.Order }).Count -eq 0) "ms: $(($these | ForEach-Object Bare) -join ' ')"
}
# The picture in WebP, by the mean colour of the two middle rows of 6 x 4 cells, as the bar and the taskbar lie over the others: how far the farthest cell is from the picture's own.
# They were measured for a screen of 1918 x 1066. At 1920 x 1080 the picture is cut 1 % otherwise, which moves a cell by a few of 255; without the reader it was off by 150.
$grid = @(Get-Content C:\t\port\webp\grid.txt | ForEach-Object { , ($_ -split ' ' | ForEach-Object { [double]$_ }) })
function Off { $w = $wide / 6; $t = $h / 4; $far = foreach ($c in $grid | Where-Object { $_[1] -in 1, 2 }) { $m = [Screen2]::Mean([int]($c[0] * $w), [int]($c[1] * $t), [int]$w - 1, [int]$t - 1); (0..2 | ForEach-Object { [math]::Abs($m[$_] - $c[2 + $_]) } | Measure-Object -Maximum).Maximum }; [math]::Round(($far | Measure-Object -Maximum).Maximum, 1) }
$off = Off; Must 'set-up: the picture was measured for a screen of this shape, and is not on it yet' ([math]::Abs($wide / $h - 1.79) -lt 0.03 -and $grid.Count -eq 24 -and $off -gt 25) "$wide x $h, $($grid.Count) cells, off by $off of 255"
New-Item -ItemType Directory -Force C:\t\run\pictures | Out-Null; Copy-Item C:\t\port\webp\forest.webp C:\t\run\pictures\forest.webp -Force; & C:\t\cmds\omarchy-theme-bg-set.exe /t/run/pictures/forest.webp | Out-Null; $code = $LASTEXITCODE
$ms = Until 10 { (Off) -le 12 }; Shot 'webp'; Check 'a wallpaper in WebP is on the screen' ($code -eq 0 -and $ms -ge 0) "exit $code, after $ms ms, off by $(Off) of 255"
Check 'the shell is still running' (Shell-Alive)
