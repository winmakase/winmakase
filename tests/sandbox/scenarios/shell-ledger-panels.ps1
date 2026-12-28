# The ledger: every control in every panel of the bar, clicked with the mouse. What a control would start is written down instead.
# Not in the gate, as the whole walk takes an evening. The rig's builder runs it once on kit seven; then it is a test of the keyboard's owner, or it goes.
. C:\kit\rig\ledger.ps1
Check-Omarchy 'before'
Open-Ledger; Plain-Wallpaper
$born = Get-Date; Limit 'the shell answers' (Start-Shell) 30000
Check 'the ledger sees into the shell' (@((See).bar).Count -ge 10); Rest $born 15 -Quiet
function Panel-Of($Seen) { $Seen.windows | Where-Object { $_.window -match '^(KeyboardPanel|PopupCard|OverlayWindow)' -and @($_.areas).Count } | Select-Object -First 1 }
function Words($Win) { (Texts $Win) -join ' | ' -replace '\d', '#' } # numbers change by themselves

# What can be clicked in a panel, each once, by what it is called. One that covers most of the panel is its background, and two
# in the same place are one. Digits change by themselves, and a name can come twice.
function Spots($P) {
  $taken = @{}; $names = @{}; $n = 0
  foreach ($a in $P.areas) {
    $key = "$([int]($a.x / 6)),$([int]($a.y / 6))"; if ($taken[$key] -or $a.w * $a.h -gt 0.5 * $P.w * $P.h -or $a.w * $a.h -gt 120000 -or $a.w -lt 6 -or $a.h -lt 6) { continue }; $taken[$key] = 1; $n++
    $inside = @($P.texts | Where-Object { $_.x + $_.w / 2 -ge $a.wx -and $_.x + $_.w / 2 -le $a.wx + $a.w -and $_.y + $_.h / 2 -ge $a.wy -and $_.y + $_.h / 2 -le $a.wy + $a.h } | ForEach-Object { $_.t }) -join ' '
    $above = @($P.texts | Where-Object { $_.y -le $a.wy + $a.h } | Sort-Object { [math]::Abs($_.y - $a.wy) } | Select-Object -First 1 | ForEach-Object { $_.t }); $label = if ($inside -match '\w') { "'$inside'" } elseif ($above) { "number $n, near '$above'" } else { "number $n" }
    $id = $label -replace '\d', '#'; if (-not ($inside -match '\w')) { $id = "number $n" }; $names[$id] = 1 + $names[$id]
    # A slider is wide and flat, and is clicked away from where it stands. The rest in the middle.
    $slider = $a.w -gt 6 * $a.h -and -not $inside
    New-Object psobject -Property @{ id = "$id $($names[$id])"; label = $label; x = $a.x; y = $a.y; w = $a.w; h = $a.h; slider = $slider; at = [int]($a.x + $a.w * $(if ($slider) { 0.3 } else { 0.5 })), [int]($a.y + $a.h / 2) }
  }
}
function Plan($Spots) { @($Spots | ForEach-Object { "$($_.id) $($_.x),$($_.y)" }) -join '|' }
function Open-Panel([string]$Name) { $null = Ipc "omarchy.$Name" open; Start-Sleep 2; Panel-Of (See) }

$sandbox = @{ weather = 'no network here'; bluetooth = 'no Bluetooth here' }
foreach ($name in 'audio', 'network', 'monitor', 'bluetooth', 'clock', 'elsewhen', 'weather', 'agents') {
  $p = Open-Panel $name; Start-Sleep 1; Shot "panel-$name"; $spots = @(if ($p) { Spots $p }); $plan = Plan $spots
  if (-not $spots) {
    $says = @(Texts @((See).windows | Where-Object { $_.window -match '^(KeyboardPanel|PopupCard|OverlayWindow)' })) -join ', '; $verdict = if (-not $says) { 'wrong' } elseif ($sandbox[$name]) { 'not seen' } else { 'empty' }
    Record "panel $name" 'its controls' $verdict $(if ($says) { "it opens with nothing to click, and says '$says'" } else { 'no panel comes' }) @{ shot = "panel-$name"; sandbox = [string]$sandbox[$name] }; Close-All; continue
  }
  # Sliders last: the one for the text size moves everything else.
  foreach ($was in @(@($spots | Where-Object { -not $_.slider }) + @($spots | Where-Object { $_.slider }) | Select-Object -First 16)) {
    # A click can leave another view behind, so the panel is opened afresh then, and each is looked for where it is now.
    $p = Panel-Of (See); if (-not $p -or (Plan (Spots $p)) -ne $plan) { Close-All; $p = Open-Panel $name }
    $c = if ($p) { Spots $p | Where-Object { $_.id -eq $was.id } | Select-Object -First 1 }
    if (-not $c) { Record "panel $name" "click on $($was.label)" 'not seen' 'it was no longer there when its turn came' @{ sandbox = [string]$sandbox[$name] }; continue }
    $zone = @{ x = [math]::Max(0, $c.x - 30); y = [math]::Max(0, $c.y - 30) }; $zone.w = [math]::Min((Width) - $zone.x, $c.w + 60); $zone.h = [math]::Min((Height) - $zone.y, $c.h + 60)
    $x, $y = $c.at; [Desk]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 700; $look = Grab $zone; $volume = [Sound]::Now()
    Step "panel $name" "click on $($was.label)" { Mouse $x $y } 2 {
      param($b, $a) $then = Panel-Of $b; $now = Panel-Of $a; $say = @(); $d = Differs $look (Grab $zone); $v = [Sound]::Now()
      if (-not $now) { $say += 'the panel closed' } elseif ((Words $then) -ne (Words $now)) { $say += 'the panel says something else' }; if ($d -gt 2) { $say += "$d% of it looks different" }
      if ($direct) { $say += "it started $(@($direct | ForEach-Object { Short $_.line 60 } | Select-Object -Unique -First 2) -join ' and ')" }; if ($set -ne $setNow) { $say += 'it changed a setting' }; if ($v -and "$v" -ne "$volume") { $say += "Windows' volume went from $($volume[0])% to $($v[0])%$(if ($v[1]) { ', muted' })" }
      $failed = @($log | Where-Object { $_ -match 'Could not ' })
      if ($failed) { "errors: the shell says '$(Short $failed[0] 120)'" }
      elseif ($would -match "in Settings, under") { "not there: it only says where Windows' Settings have it" }
      elseif ($would -match "CLI didn't finish") { "errors: it can't install the program the account needs" }
      elseif ($say -or $would) { "works: $($say -join ', ')" } else { 'wrong: nothing came of it' }
    } ([string]$sandbox[$name])
  }
  if ($spots.Count -gt 16) { Note "controls of $name that weren't tried" ($spots.Count - 16) }
  # The text size back to the middle of its slider, where it was.
  if ($name -eq 'monitor') { $p = Panel-Of (See); if (-not $p) { $p = Open-Panel $name }; $c = if ($p) { Spots $p | Where-Object { $_.slider } | Select-Object -First 1 }; if ($c) { Mouse ([int]($c.x + $c.w / 2)) $c.at[1]; Start-Sleep 2 } }
  Close-All; & hyprctl.exe reload 2>&1 | Out-Null; Start-Sleep 1
}
Close-Ledger
