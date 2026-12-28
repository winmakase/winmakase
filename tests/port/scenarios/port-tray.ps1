# A tray icon's menu belongs to a hidden window of its program. While a panel is open that wants the keyboard the menu stays, and afterwards the panel has the
# keyboard again, also when the menu opened a window: on Hyprland one that opens beside such a layer gets no focus (0.57.2, Window.cpp, "check LS focus grab"). And a real right click on an icon in the bar opens the program's own menu, however often.
# Then what opens over a program that is fullscreen, with a frame and without one: the launcher and the menu in front and with the keyboard, a card and the
# volume's display in front and without it. All four ask for the Overlay layer, which Hyprland 0.57.2 draws over fullscreen programs.
# It alone catches a menu in the tray that shuts as soon as it opens, one that leaves an open panel without the keyboard, a menu that opens behind a fullscreen program or without its keys, and a card that takes the keys from it.
# port-over was a scenario of its own until 26 December, and paid for a shell of its own.
# Must have run: quickshell, winmakase-hypr
. C:\t\port\Signals.ps1
if (-not ('Frames' -as [type])) { Add-Type -Path C:\kit\rig\Frames.cs -ReferencedAssemblies System.Core; "frames from $([Frames]::Open())" | Out-Host }
Add-Type -Path C:\t\port\Keyboard.cs; Add-Type -Path C:\t\port\Cover.cs
& C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe /nologo /target:winexe /out:C:\t\run\TrayMenu.exe C:\t\port\TrayMenu.cs | Out-Host
$x = (Width) / 2; $y = (Height) / 2; function Shown { Dark ($x - 440) ($y + 10) }
function Open { [Desk]::Request($hyprPipe, 'dispatch hl.dsp.global("omarchy:ipc.omarchy.dock.apps")') | Out-Null; (Until 5 { (Shown) -and (Shell-Has-Keys) }) -ge 0 }
# Where the bar shows something in this colour, or -1.
function Spot([string]$Colour) {
  $c = [Drawing.Color]::FromName($Colour); $b = New-Object Drawing.Bitmap (Width), 26; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $g.Dispose()
  $at = @(foreach ($i in 0..((Width) - 1)) { $p = $b.GetPixel($i, 13); if ([math]::Abs($p.R - $c.R) -le 40 -and [math]::Abs($p.G - $c.G) -le 40 -and [math]::Abs($p.B - $c.B) -le 40) { $i } }); $b.Dispose()
  if ($at.Count -ge 6) { [int](($at | Measure-Object -Average).Average) } else { -1 }
}
$trayAt = 0
# The icons show while the mouse is over the tray, which is somewhere in the right half of the bar.
function Icon-At([string]$Colour) {
  $places = @(if ($script:trayAt) { $script:trayAt, $script:trayAt }) + @(for ($i = (Width) - 60; $i -gt (Width) / 2; $i -= 18) { $i })
  foreach ($i in $places) { [Desk]::SetCursorPos($i, 13) | Out-Null; $null = Until 0.35 { (Spot $Colour) -ge 0 }; $at = [int](At-Rest { Spot $Colour } 300 3); if ($at -ge 0) { [Desk]::SetCursorPos($at, 13) | Out-Null; $at = [int](At-Rest { Spot $Colour } 300 3); if ($at -ge 0) { $script:trayAt = $at; return $at } } }
  -1
}
function Press([int]$At, [string]$Button) {
  $down, $up = if ($Button -eq 'right') { 8, 16 } else { 2, 4 }; [Desk]::SetCursorPos($At, 13) | Out-Null; Pause 400 'a hand rests before it clicks'
  [Desk]::mouse_event($down, 0, 0, 0, [UIntPtr]::Zero); Pause 90 'how long a finger is down'; [Desk]::mouse_event($up, 0, 0, 0, [UIntPtr]::Zero)
}
function Round {
  Start-Shell | Out-Null
  foreach ($kind in 'windows', 'window') {
    $file = "C:\t\run\menu-$kind.txt"; $open = Open; $p = Start-Process C:\t\run\TrayMenu.exe "$kind $file" -PassThru; Until 5 { (Test-Path $file) -and (Select-String -Path $file -Pattern ' open' -Quiet) } | Out-Null; Pause 1500 'the panel wants the keyboard back, and the menu has to stay all the same'; Shot "menu-$kind"
    $said = (Get-Content $file) -join ', '; $stays = $open -and $said -match 'keyboard True' -and $said -notmatch 'closed'
    Check "the menu of a tray icon stays open over a panel ($kind)" $stays $said
    if ($stays -and $kind -eq 'window') { Keys '{DOWN}{ENTER}'; Until 3 { Select-String -Path $file -Pattern ' window' -Quiet } | Out-Null; $null = At-Rest { [Keyboard]::GetForegroundWindow() } 500; $f = [Desk]::Describe([Keyboard]::GetForegroundWindow()); $still = Shown; Keys '{ESC}'; $gone = Until 2 { -not (Shown) }; Check 'and the window that is chosen in it takes nothing from the panel' ((Select-String -Path $file -Pattern ' window' -Quiet) -and $f.Process -eq $shell.Id -and $still -and $gone -ge 0) "in front $((Get-Process -Id $f.Process).ProcessName), panel open $still, closed by Escape after $gone ms" }
    elseif ($stays) { Keys '{ESC}'; $ms = Until 3 { Shell-Has-Keys }; $still = Shown; Keys '{ESC}'; $gone = Until 2 { -not (Shown) }; Check "and then the panel has the keyboard again ($kind)" ($ms -ge 0 -and $still -and $gone -ge 0) "after $ms ms, closed by Escape after $gone ms" }
    End-All TrayMenu; if (Shown) { Click 60 ((Height) - 120); $null = Until 3 { -not (Shown) } }
  }
  # Three programs one after the other open such a menu over the same panel, and each leaves its hidden window behind. A window manager that takes each for a theft gives up at the third, and the panel closes.
  $open = Open; $back = @(); foreach ($n in 1..3) {
    $file = "C:\t\run\menu-again-$n.txt"; $null = Start-Process C:\t\run\TrayMenu.exe "windows $file" -PassThru; $up = Until 5 { (Test-Path $file) -and (Select-String -Path $file -Pattern ' open' -Quiet) }; $seen = Until 3 { @([Desk]::Visible() | Where-Object { $_.Class -eq '#32768' }).Count }
    Keys '{ESC}'; $shut = Until 3 { Select-String -Path $file -Pattern ' closed' -Quiet }; $ms = Until 3 { Shell-Has-Keys }; $back += if ($up -ge 0 -and $seen -ge 0 -and $shut -ge 0 -and $ms -ge 0 -and (Shown)) { "$ms ms" } else { "NOT, menu open $up, seen $seen, closed $shut, keyboard $ms, panel open $(Shown)" }
  }
  Shot 'menu-again'; $still = Shown; Keys '{ESC}'; $gone = Until 2 { -not (Shown) }
  Check 'three menus after another leave the panel open and with the keyboard' ($open -and $still -and $gone -ge 0 -and -not ($back -match 'NOT')) "the panel has it back after $($back -join ', '); open at the end $still, closed by Escape after $gone ms"; End-All TrayMenu; if (Shown) { Click 60 ((Height) - 120); $null = Until 3 { -not (Shown) } }
  foreach ($kind in @('windows', 'Magenta'), @('forms', 'Lime'), @('none', 'Red')) {
    $file = "C:\t\run\icon-$($kind[0]).txt"; $p = Start-Process C:\t\run\TrayMenu.exe "icon $file $($kind[0]) $($kind[1])" -PassThru; $ready = Until 10 { (Test-Path $file) -and (Select-String -Path $file -Pattern ' ready' -Quiet) }
    function Heard([string]$What) { @(Select-String -Path $file -Pattern " $What").Count }
    $at = Icon-At $kind[1]; $there = $ready -ge 0 -and $at -ge 0; Check "the icon of a program is in the bar (menu: $($kind[0]))" $there "at $at"; if (-not $there) { Shot "icon-$($kind[0])"; Stop-Process -Id $p.Id -Force; continue }
    Press $at right; $ms = Until 3 { (Heard 'heard Right') -ge 1 }; Pause 1000 'a menu that opens has to stay, and where there is none nothing may open'; Shot "icon-$($kind[0])"
    if ($kind[0] -eq 'none') { Check 'a right click on an icon without a menu reaches the program, and nothing opens' ($ms -ge 0) "after $ms ms: $((Get-Content $file) -join ', ')" }
    else {
      Check "a right click on an icon opens the program's menu, which stays (menu: $($kind[0]))" ($ms -ge 0 -and (Heard 'open') -eq 1 -and (Heard 'closed') -eq 0) "after $ms ms: $((Get-Content $file) -join ', ')"
      if ((Heard 'open') -eq 1) {
        Keys '{DOWN}{ENTER}'; $chose = Until 3 { (Heard 'chosen') -eq 1 }; Check "and an entry of it can be chosen (menu: $($kind[0]))" ($chose -ge 0) "after $chose ms"; $null = Until 2 { (Heard 'closed') -eq 1 }
        $at = Icon-At $kind[1]; Press $at right; $again = Until 3 { (Heard 'open') -eq 2 }; $null = Until 2 { (Front).Process -eq $p.Id }; Keys '{ESC}'; $shut = Until 3 { (Heard 'closed') -eq 2 }; Check "a second right click opens it again and Escape closes it (menu: $($kind[0]))" ($again -ge 0 -and $shut -ge 0) "open after $again ms, closed after $shut ms"
      }
    }
    $at = Icon-At $kind[1]; Press $at left; $left = Until 3 { (Heard 'heard Left') -ge 1 }; Check "and a left click reaches the program afterwards (menu: $($kind[0]))" ($left -ge 0) "after $left ms: $((Get-Content $file) -join ', ')"
    if ($ms -ge 0) { Check "no button was down when the program heard of the click (menu: $($kind[0]))" ((Heard 'heard .* down False') -ge 2 -and (Heard 'heard .* down True') -eq 0) "$(Heard 'heard .* down False') heard with none down, $(Heard 'heard .* down True') with one" }
    # A program that is killed takes nothing away itself, and the pointer keeps the tray open meanwhile.
    $at = Icon-At $kind[1]; $there = $at -ge 0 -and (Spot $kind[1]) -ge 0; Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue; $ms = Until 3 { (Spot $kind[1]) -lt 0 }
    Check "its icon goes when the program is killed (menu: $($kind[0]))" ($there -and $ms -ge 0) "seen at $at, gone after $ms ms"
    [Desk]::SetCursorPos(($x), ($y)) | Out-Null
  }
  Check 'the shell is still running' (Shell-Alive) ''
}
Round

# ---- Over a program that is fullscreen ----

# The window manager makes the program fullscreen and says so to Omarchy, which keeps ordinary cards back then.
$wide = Width; $high = Height; $mid = [int]($wide / 2); $half = [int]($high / 2)
function Notify([string]$App, [string]$Headline) {
  $json = ConvertTo-Json @{ app_name = $App; replaces_id = 0; app_icon = ''; summary = $Headline; body = 'Over a program'; expire_timeout = -1; hints = @{ urgency = 1; 'omarchy-sticky' = $true } } -Compress -Depth 5
  $i = New-Object Diagnostics.ProcessStartInfo 'C:\t\qs\bin\qs.exe', "--no-color ipc -n -p /t/omarchy/shell call -- org.freedesktop.Notifications Notify `"$($json -replace '(\\*)"', '$1$1\"')`""
  $i.UseShellExecute = $false; $i.CreateNoWindow = $true; $i.RedirectStandardOutput = $true; $i.RedirectStandardError = $true; $p = [Diagnostics.Process]::Start($i); $o = $p.StandardOutput.ReadToEnd() + $p.StandardError.ReadToEnd(); $p.WaitForExit(); $o.Trim()
}
# Whether the program's own colour is gone at a point.
function Covered([int]$X, [int]$Y) { $p = [Desk]::Pixel($X, $Y); [math]::Abs($p[0] - 160) -gt 40 -or [math]::Abs($p[1] - 80) -gt 40 }
function Has-Keys { $f = Front; if (-not $f) { 'nobody' } elseif ($f.Process -eq $shell.Id) { 'the shell' } elseif ($f.Class -eq 'CoverProgram') { 'the program' } else { "$($f.Class)" } }
# How many of two letters came to the program. Where the shell has the keyboard it is waited for what they change on the screen, or for two seconds if that is nothing.
function Typed([switch]$ToShell) { $was = [Cover]::Keys; $looked = if ($ToShell) { Look-Below }; Keys 'ab'; $null = Until 2 { [Cover]::Keys - $was -ge 2 -or ($ToShell -and (Look-Below) -ne $looked) }; [Cover]::Keys - $was }
function At-Middle { $u = [Desk]::At($mid, $half); if ($u.Process -eq $shell.Id) { 'the shell' } else { "$($u.Class)" } }
[Desk]::SetCursorPos(700, 400) | Out-Null; $null = At-Rest { Look-Below } 800
foreach ($kind in 'a frame', 'no frame') {
  $p = if ($kind -eq 'a frame') { [Cover]::Make($true, -10, 0, $wide + 20, $high + 10) } else { [Cover]::Make($false, 0, 0, $wide, $high) }; $file = $kind -replace ' ', '-'
  [Cover]::Show($p); $its = '0x{0:x}' -f $p.ToInt64(); $listed = Until 5 { (Hyprctl activewindow).address -eq $its }; [Desk]::Request($hyprPipe, 'dispatch hl.dsp.window.fullscreen({ mode = "fullscreen", action = "set" })') | Out-Null; $says = Until 5 { $w = Hyprctl activewindow; $w.address -eq $its -and $w.fullscreen -eq 2 }
  Must "the window manager makes a program with $kind fullscreen and says so" ($listed -ge 0 -and $says -ge 0) "listed after $listed ms, fullscreen after $says ms"; $bar = Until 5 { [Desk]::At(300, 13).Class -eq 'CoverProgram' }; $null = Until 5 { (Has-Keys) -eq 'the program' }
  Check "a program with $kind covers the bar and has the keyboard" ($bar -ge 0 -and (Has-Keys) -eq 'the program' -and (Typed) -eq 2) "after $bar ms, keys to $(Has-Keys)"
  foreach ($what in @('launcher', 'omarchy:ipc.omarchy.dock.apps', ($mid - 440), ($half + 10)), @('menu', 'omarchy:menu.root', ($mid - 143), $half)) {
    Shortcut $what[1]; $ms = Until 4 { Dark $what[2] $what[3] }; $null = Until 2 { Shell-Has-Keys }; $keys = Has-Keys; $n = Typed -ToShell; Shot "$file-$($what[0])"
    Check "the $($what[0]) opens in front of a program with $kind and takes the keys" ($ms -ge 0 -and $keys -eq 'the shell' -and $n -eq 0 -and (At-Middle) -eq 'the shell') "seen after $ms ms, in the middle $(At-Middle), keys to $keys, $n of 2 came to the program"
    # What was typed goes with the first Escape.
    Keys '{ESC}'; if ((Until 0.6 { (Has-Keys) -eq 'the program' }) -lt 0) { Keys '{ESC}' }; $ms = Until 3 { (Has-Keys) -eq 'the program' -and -not (Covered $what[2] $what[3]) }; $n = Typed
    Check "and gives them back when it closes, over $kind" ($ms -ge 0 -and $n -eq 2 -and -not (Covered $what[2] $what[3])) "after $ms ms, keys to $(Has-Keys), $n of 2 came to the program"
  }
  # Over a game nothing comes that the user didn't call: a window there can throw it off the screen.
  Notify 'omarchy-action' 'One of Omarchy''s' | Out-Null; if ($kind -eq 'a frame') { $ms = Until 5 { Covered ($wide - 150) 40 }; $took = $ms } else { Pause ([math]::Max(1500, 3 * $took)) 'three times what the card before it took, as this one must not come'; $ms = if (Covered ($wide - 150) 40) { 0 } else { -1 } }
  $n = Typed; Shot "$file-card"
  if ($kind -eq 'a frame') { Check "a card of Omarchy's shows over a program with $kind and leaves it the keys" ($ms -ge 0 -and $n -eq 2) "after $ms ms, keys to $(Has-Keys), $n of 2 came to the program" }
  else { Check "a card of Omarchy's stays behind a game" ($ms -lt 0 -and $n -eq 2) "seen $($ms -ge 0), $n of 2 keys came to the program" }
  Ipc notifications dismissAll | Out-Null; $gone = Until 5 { -not (Covered ($wide - 150) 40) }
  Notify 'Another program' 'Not now' | Out-Null; Pause ([math]::Max(1000, 3 * $took)) 'three times what the card before it took, as this one must not come'; Check "an ordinary card is kept back, as in Omarchy, over $kind" ($gone -ge 0 -and -not (Covered ($wide - 150) 40)) "the first gone after $gone ms"; Shot "$file-ordinary"; Ipc notifications dismissAll | Out-Null
  # One without a frame filled the monitor before it had a place, so the window manager leaves it alone and calls it a game. A window over one can throw it off the screen, so there the display isn't shown at all, not even behind.
  $had = @(Shell-Windows).Count; $said = (Ipc osd show '{\"message\":\"Volume\",\"duration\":60000}').Trim()
  if ($kind -eq 'a frame') { $ms = Until 4 { Covered $mid ($high - 97) }; $longest = $ms } else { Pause ([math]::Max(1500, 3 * $longest)) 'three times what the display before it took, as this one must not come'; $ms = if (Covered $mid ($high - 97)) { 0 } else { -1 } }
  $n = Typed; Shot "$file-osd"; $more = @(Shell-Windows).Count - $had
  if ($kind -eq 'a frame') { Check "the volume's display shows over a program with $kind and leaves it the keys" ($said -eq 'ok' -and $ms -ge 0 -and $n -eq 2) "said $said, after $ms ms, keys to $(Has-Keys), $n of 2 came to the program" }
  else { Check "no display for the volume over a game, not even behind it" ($said -eq 'ok' -and $ms -lt 0 -and $more -eq 0 -and $n -eq 2) "said $said, seen $($ms -ge 0), $more windows of the shell more, listed as '$((Hyprctl clients | ForEach-Object { $_ } | Where-Object { $_.address -eq $its }).contentType)', $n of 2 keys came to the program" }
  Ipc osd close | Out-Null
  [Cover]::Hide($p); [Cover]::Desktop(); $null = Until 5 { (Has-Keys) -ne 'the program' }
}
Check 'the shell is still running' (Shell-Alive)
