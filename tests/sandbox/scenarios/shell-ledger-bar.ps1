# The ledger, part one: every widget of the bar, every button it answers to, and the panel it opens.
# Not in the gate, as the whole walk takes an evening. The rig's builder runs it once on kit seven; then it is a test of the keyboard's owner, or it goes.
. C:\kit\rig\ledger.ps1
Check-Omarchy 'before'
# With a second keyboard layout Omarchy's bar shows which one is on.
try { $l = Get-WinUserLanguageList; $l.Add('de-DE'); Set-WinUserLanguageList $l -Force -WarningAction SilentlyContinue } catch { "no second keyboard layout: $_" }
Open-Ledger; Plain-Wallpaper
$born = Get-Date; Limit 'the shell answers' (Start-Shell) 30000
$first = See; Check 'the ledger sees into the shell' (@($first.bar).Count -ge 10) "$(@($first.bar).Count) widgets, $(@($first.windows).Count) windows"
if (@($first.bar).Count -lt 10) { return }
Rest $born 40; Shot 'bar'

$online = [bool](Get-NetRoute -DestinationPrefix 0.0.0.0/0 -ErrorAction SilentlyContinue)
# What each widget must open, and what is true on this machine. A judge gets what was seen before and after.
function Opened($Before, $After) { @($After.windows | Where-Object { $w = $_; $w.window -match 'KeyboardPanel|PopupCard' -and -not ($Before.windows | Where-Object { $_.window -eq $w.window }) }) }
$panel = { param($b, $a) $p = Opened $b $a; if (-not $p) { return 'wrong: no panel opened' }; $t = Texts $p; if ($t.Count -lt 2) { return "empty: the panel has $($t.Count) texts" }; if ($p.broken) { return "wrong: pictures that don't load: $($p.broken -join ', ')" }; & $truth $t }
$truths = @{
  'omarchy.clock' = { param($t) $d = Get-Date; if (($t -join ' ') -notmatch $d.ToString('MMMM')) { "wrong: the month isn't $($d.ToString('MMMM'))" } elseif ($t -notcontains [string]$d.Day) { "wrong: no $($d.Day) in the month" } else { 'works: this month, with today in it' } }
  'omarchy.elsewhen' = { param($t)
    $zones = @{ 'Los Angeles' = 'Pacific Standard Time'; 'Paris' = 'Romance Standard Time'; 'Tokyo' = 'Tokyo Standard Time'; 'London' = 'GMT Standard Time'; 'New York' = 'Eastern Standard Time' }; $off = @(); $seen = 0
    for ($i = 0; $i -lt $t.Count; $i++) { if ($zones[$t[$i]]) { $clock = $t[($i + 1)..([math]::Min($i + 8, $t.Count - 1))] | Where-Object { $_ -match '^(\d{1,2}):(\d\d)' } | Select-Object -First 1; $real = [TimeZoneInfo]::ConvertTimeBySystemTimeZoneId([DateTime]::UtcNow, $zones[$t[$i]]); if ($clock) { $seen++; $h, $m = ($clock -replace '[^\d:]').Split(':'); if ([int]$h % 12 -ne $real.Hour % 12) { $off += "$($t[$i]) says $clock, it is $($real.ToString('HH:mm')) there" } } } }
    if ($off) { "wrong: $($off -join '; ')" } elseif ($seen) { "works: $seen cities at the right time" } else { 'empty: no cities' } }
  'omarchy.audio' = { param($t) $v = [Sound]::Now(); $p = $t | Where-Object { $_ -match '^(\d+) ?%$' } | Select-Object -First 1; if (-not $v) { 'empty: Windows has no sound device here either' } elseif (-not $p) { "wrong: no volume shown, Windows is at $($v[0])%" } elseif ([math]::Abs([int]($p -replace '\D') - $v[0]) -gt 1) { "wrong: shows $p, Windows is at $($v[0])%$(if ($v[1]) { ', muted' })" } else { "works: $p, as Windows has it" } }
  'omarchy.network' = { param($t) $s = $t -join ' '; if ($online -eq ($s -match 'Disconnected|Not connected')) { "wrong: says '$($t[0..2] -join ', ')', Windows is $(if ($online) { 'online' } else { 'offline' })" } else { "works: says '$($t[0..2] -join ', ')', which is so" } }
  'omarchy.monitor' = { param($t) $s = $t -join ' '; if ($s -notmatch "$(Width)\D+$(Height)") { "wrong: the screen is $(Width)x$(Height), it says '$($t[0..3] -join ', ')'" } else { "works: '$($t[0..3] -join ', ')'" } }
  'omarchy.bluetooth' = { param($t) if (($t -join ' ') -match 'No adapter|No Bluetooth') { 'empty: no adapter' } else { "works: '$($t[0..3] -join ', ')'" } }
  'omarchy.weather' = { param($t) if (($t -join ' ') -match 'Fetching') { "empty: 'Fetching forecast', for good" } else { "works: '$($t[0..3] -join ', ')'" } }
  'omarchy.power' = { param($t) "works: '$($t[0..3] -join ', ')'" }
  'omarchy.agents' = { param($t) "works: '$($t[0..3] -join ', ')'" }
}
$excuse = @{
  'omarchy.weather' = 'no network here'; 'omarchy.bluetooth' = 'no Bluetooth here: needs a machine with a working radio'; 'omarchy.system-update' = 'shows only when an update waits'; 'omarchy.camera' = 'shows only while a tuned camera is on'
  'omarchy.mv7plus' = 'shows only with that microphone'; 'omarchy.power' = 'no battery here'; 'omarchy.tray' = 'no program here puts an icon in the tray'
}
if (-not [Sound]::Now()) { $excuse['omarchy.audio'] = 'no sound device here' }
$other = @{ 'omarchy.menu' = @('right'); 'omarchy.clock' = 'right', 'middle'; 'omarchy.elsewhen' = 'right', 'middle'; 'omarchy.weather' = @('right'); 'omarchy.audio' = 'right', 'right', 'scroll'; 'omarchy.agents' = 'middle', 'right'; 'omarchy.bluetooth' = @('right'); 'omarchy.keyboard-layout' = @() }

$order = foreach ($s in 'left', 'centerBegin', 'center', 'centerEnd', 'right') { foreach ($e in $layout.$s) { if ($e.type -ne 'qml') { $e.id } } }
foreach ($id in $order) {
  $name = $id -replace '^omarchy\.'; $slot = Slot (See) $id
  # With none of them on, the indicators take no room: the mouse just beside their place brings them out.
  if ($id -eq 'omarchy.indicators' -and $slot -and -not $slot.shown) {
    $at0 = $slot.x; foreach ($off in -10, 10, -40, 40) { [Desk]::SetCursorPos($at0 + $off, 13) | Out-Null; Start-Sleep -Milliseconds 1500; $slot = Slot (See) $id; if ($slot.shown) { break } }
    if (-not $slot.shown) { Shot 'indicators'; Record $name 'in the bar, with the mouse there' 'wrong' 'the mouse does not bring them out' @{ shot = 'indicators' }; continue }
  }
  if (-not $slot) { Record $name 'in the bar' 'not there' "the bar has no slot for it"; continue }
  if (-not $slot.shown) {
    Record $name 'in the bar' 'not there' "it doesn't show itself$(if ($id -eq 'omarchy.keyboard-layout') { ', though Windows has two keyboard layouts' })" @{ sandbox = [string]$excuse[$id] }
    if ($id -eq 'omarchy.power' -and -not (Get-CimInstance Win32_Battery)) { $null = Ipc $id open; Start-Sleep 3; $up = Opened @{ windows = @() } (See); Shot 'power'; Record $name 'its panel, opened by command' $(if ($up) { 'wrong' } else { 'not there' }) $(if ($up) { 'it opens without a battery' } else { "it closes itself without a battery, which is Omarchy's own rule" }) @{ shot = 'power'; sandbox = [string]$excuse[$id] }; Close-All; continue }
    if ($truths[$id]) { $truth = $truths[$id]; Step $name 'its panel, opened by command' { Ipc $id open } 6 $panel $excuse[$id]; Close-All }
    continue
  }
  $x = [int]($slot.x + $slot.w / 2); $y = [int]($slot.y + $slot.h / 2); $says = (@($slot.texts) | ForEach-Object { $_.t }) -join ' '
  # At rest: does it show anything, and is that true?
  $v = 'works'; $why = "shows '$says' at $($slot.x), $($slot.w) wide"
  if (-not $says -and -not $slot.pictures -and $id -ne 'omarchy.indicators') { $v = 'empty'; $why = 'it takes room and shows nothing' }
  if ($slot.broken) { $v = 'wrong'; $why = "a picture that doesn't load: $($slot.broken -join ', ')" }
  if ($id -eq 'omarchy.clock') { $now = Get-Date; if (-not ($says -match "$($now.ToString('dddd'))" -and ($says -match $now.ToString('HH:mm') -or $says -match $now.AddMinutes(-1).ToString('HH:mm')))) { $v = 'wrong'; $why = "shows '$says', it is $($now.ToString('dddd HH:mm'))" } }
  Record $name 'in the bar' $v $why @{ shot = 'bar'; sandbox = [string]$(if ($v -ne 'works') { $excuse[$id] }) }
  switch ($id) {
    'omarchy.menu' { Step $name 'left click' { Mouse $x $y } 1.5 { param($b, $a) $t = @(Texts $a.windows); if (($t -join ' ') -match 'Apps') { "works: the menu, $($t.Count) texts" } else { "wrong: no menu, $($t.Count) texts in $(@($a.windows).Count) windows" } }; Close-All }
    'omarchy.workspaces' {
      foreach ($n in 2, 1) { $at = @($slot.texts | Where-Object { $_.t -eq "$n" })[0]; $px = if ($at) { [int]($at.x + $at.w / 2) } else { [int]($slot.x + 10) }; Step $name "left click on $n" { Mouse $px $y } 1.5 { param($b, $a) $is = (Hyprctl activeworkspace).id; if ($is -eq $n) { "works: workspace $n is up" } else { "wrong: workspace $is is up" } } }
      # Its mark is a shape: a square tiles, a triangle floats. A second click puts the layout back.
      $mark = @{ x = [int]$slot.x; y = [int]$slot.y; w = 22; h = [int]$slot.h }
      foreach ($turn in 'left click on the one that is up', 'left click on it again') { [Desk]::SetCursorPos([int]($slot.x + 10), $y) | Out-Null; Start-Sleep 1; $look = Grab $mark; Step $name $turn { Mouse ([int]($slot.x + 10)) $y } 2 { param($b, $a) $d = Differs $look (Grab $mark); if ($d -gt 3) { "works: its layout mark has another shape, $d% of it" } else { "wrong: its layout mark stays the same" } } }
      Step $name 'scroll' { Mouse $x $y '' -120 } 1.5 { param($b, $a) $is = (Hyprctl activeworkspace).id; if ($is -ne 1) { "works: workspace $is" } else { 'wrong: still on workspace 1' } }; Mouse ([int]($slot.x + 10)) $y; Start-Sleep 1
    }
    'omarchy.tray' {
      # A small program of the ledger's own puts an icon in the tray and writes down what reaches it.
      $told = 'C:\t\run\tray-icon.txt'; [IO.File]::WriteAllText('C:\t\run\tray-icon.ps1', @'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$i = New-Object Windows.Forms.NotifyIcon; $i.Icon = [Drawing.SystemIcons]::Information; $i.Text = 'Ledger icon'; $i.Visible = $true
$m = New-Object Windows.Forms.ContextMenuStrip; [void]$m.Items.Add('Ledger menu entry'); $i.ContextMenuStrip = $m
$i.add_MouseClick({ [IO.File]::AppendAllText('C:\t\run\tray-icon.txt', "$($_.Button) ") }); $m.add_Opened({ [IO.File]::AppendAllText('C:\t\run\tray-icon.txt', 'menu ') })
[Windows.Forms.Application]::Run()
'@)
      $icon = Start-Process powershell.exe '-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File C:\t\run\tray-icon.ps1' -WindowStyle Hidden -PassThru; Start-Sleep 5
      $heard = { if (Test-Path $told) { [IO.File]::ReadAllText($told) } else { '' } }
      Step $name 'mouse over it, a program has an icon there' { [Desk]::SetCursorPos($x, $y) | Out-Null } 2.5 { param($b, $a) $s = Slot $a $id; if ($s.w -gt $slot.w) { "works: the drawer opens, from $($slot.w) to $($s.w) wide, $($s.pictures) icons" } else { "wrong: the drawer stays shut, $($s.w) wide" } }
      $s = Slot (See) $id; $arrow = [int]($s.x + 13); if ($s.w -gt $slot.w) {
        # The drawer opens to the left, so the newest icon, the ledger's own, is now under the mouse. The arrow is at the far end.
        foreach ($turn in 'left', 'right') { $was = & $heard; Step $name "$turn click on a program's icon" { [Desk]::SetCursorPos($x, $y) | Out-Null; Start-Sleep 1; Mouse $x $y $turn } 2.5 { param($b, $a) $is = (& $heard).Substring($was.Length).Trim(); if ($is) { "works: the program heard '$is'" } else { "wrong: the program heard nothing" } }; Keys '{ESC}'; Close-All }
        Step $name 'left click on the arrow' { [Desk]::SetCursorPos($x, $y) | Out-Null; Start-Sleep 1; Mouse $arrow $y } 2.5; Close-All
      }
      Stop-Process -Id $icon.Id -Force -ErrorAction SilentlyContinue
    }
    'omarchy.indicators' {
      $null = [Desk]::SetCursorPos($x, $y); Start-Sleep 2; $shown = @((Slot (See) $id).indicators); Shot 'indicators'
      foreach ($i in 'Dnd', 'NightLight', 'StayAwake', 'Reminder', 'ScreenRecording', 'PasswordlessLogin', 'PasswordlessSudo', 'RemoteSession') {
        if (-not ($shown | Where-Object { $_.id -eq $i })) { Record "indicator $i" 'in the bar, with the mouse there' 'not there' $(if ($i -in 'PasswordlessLogin', 'PasswordlessSudo', 'RemoteSession') { 'shows only while it is on, as in Omarchy' } else { 'the mouse brings out the others' }) @{ shot = 'indicators'; sandbox = $(if ($i -in 'PasswordlessLogin', 'PasswordlessSudo', 'RemoteSession') { 'it is off' } else { '' }) }; continue }
        $flips = { param($b, $a) $q = @((Slot $a $id).indicators | Where-Object { $_.id -eq $i })[0]; if ($q.active -ne $was) { "works: now $(if ($q.active) { 'on' } else { 'off' })" } else { "wrong: still $(if ($was) { 'on' } else { 'off' })" } }
        foreach ($turn in 'left click', 'left click again') {
          $null = [Desk]::SetCursorPos($x, $y); Start-Sleep 1; $at = @((Slot (See) $id).indicators | Where-Object { $_.id -eq $i })[0]; if (-not $at) { Record "indicator $i" $turn 'wrong' 'it went away' @{ shot = '' }; break }
          $was = $at.active; $go = { Mouse ([int]($at.x + $at.w / 2)) ([int]($at.y + $at.h / 2)) }
          if ($i -in 'Reminder', 'ScreenRecording') { Step "indicator $i" $turn $go 2.5 { param($b, $a) $t = @(Texts $a.windows); if ($t.Count) { "works: opens '$($t[0..2] -join ', ')'" } elseif ($would) { 'works: ' } else { 'wrong: nothing opened' } }; Close-All; break } else { Step "indicator $i" $turn $go 3 $flips }
        }
      }
    }
    default { if ($truths[$id]) {
        $truth = $truths[$id]; Step $name 'left click' { Mouse $x $y } 6 $panel $excuse[$id]
        # Nothing opened: was that click lost, or does the widget never answer?
        if ($items[$items.Count - 1].why -match 'no panel opened') { Step $name 'left click, a second try' { Mouse $x $y } 6 $panel $excuse[$id] }
        # A second click on the widget closes its panel.
        $open = @((See).windows | Where-Object { $_.window -match 'KeyboardPanel|PopupCard' }).Count; if ($open) { Step $name 'left click again' { Mouse $x $y } 1.5 { param($b, $a) $n = @($a.windows | Where-Object { $_.window -match 'KeyboardPanel|PopupCard' }).Count; if ($n -lt $open) { 'works: the panel is gone' } else { 'wrong: the panel stays open' } } -NoShot }; Close-All
      } else { Step $name 'left click' { Mouse $x $y } 2.5; Close-All } }
  }
  foreach ($button in $other[$id]) {
    $volume = [Sound]::Now()
    $judge = switch ("$id $button") {
      'omarchy.audio right' { { param($b, $a) $v = [Sound]::Now(); if (-not $v) { 'empty: no sound device' } elseif ($v[1] -ne $volume[1]) { "works: Windows is now $(if ($v[1]) { 'muted' } else { 'unmuted' })" } else { "wrong: Windows is still $(if ($v[1]) { 'muted' } else { 'unmuted' })" } } }
      'omarchy.audio scroll' { { param($b, $a) $v = [Sound]::Now(); if (-not $v) { 'empty: no sound device' } elseif ($v[0] -ne $volume[0]) { "works: from $($volume[0])% to $($v[0])%" } else { "wrong: Windows stays at $($v[0])%" } } }
      # These only ask for fresh data, which changes nothing that shows.
      { $_ -in 'omarchy.elsewhen right', 'omarchy.elsewhen middle', 'omarchy.agents middle' } { { param($b, $a) $asked = @(Starts $from | Where-Object { $_.by -match '\\quickshell\.exe$' } | ForEach-Object { Short $_.line 60 } | Select-Object -Unique); if ($asked) { "works: it asks for fresh data, with $($asked[0..2] -join '; ')" } else { 'not seen: it only asks for fresh data here, and nothing shows whether it did' } } }
      default { $null }
    }
    $do = if ($button -eq 'scroll') { { Mouse $x $y '' -120 } } else { { Mouse $x $y $button } }
    Step $name $(if ($button -eq 'scroll') { 'scroll' } else { "$button click" }) $do 3 $judge $excuse[$id]; Close-All
  }
}
# The bar itself: a double click on empty bar steps its background, a drag puts it on another edge.
$free = [int]((Slot (See) 'omarchy.workspaces').x + 420); $mode = { ([IO.File]::ReadAllText('C:\t\home\.config\omarchy\shell.json') | ConvertFrom-Json).bar }
$was = (& $mode).background
Step 'the bar' 'double click on an empty place' { Mouse $free 13; Start-Sleep -Milliseconds 80; [Desk]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [Desk]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero) } 2.5 { param($b, $a) $is = (& $mode).background; if ($is -ne $was) { "works: its background went from $was to $is" } else { "wrong: its background stays $was" } }
Step 'the bar' 'drag to the bottom edge' { [Desk]::SetCursorPos($free, 13) | Out-Null; Start-Sleep -Milliseconds 300; [Desk]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 700; for ($q = 13; $q -lt (Height) - 5; $q += 40) { [Desk]::SetCursorPos($free, $q) | Out-Null; Start-Sleep -Milliseconds 20 }; [Desk]::SetCursorPos($free, (Height) - 6) | Out-Null; Start-Sleep -Milliseconds 500; [Desk]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero) } 4 { param($b, $a) $is = (& $mode).position; if ($is -eq 'bottom') { 'works: the bar is at the bottom' } else { "wrong: the bar's place is $is" } }
& C:\t\cmds\omarchy-bar.exe position top 2>&1 | Out-Null
Close-Ledger
