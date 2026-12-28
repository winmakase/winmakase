# Presses the bindings the stand-in has loaded, with the Windows key as Super, and says who answers each: the stand-in itself, the shell, a
# native command, one of Omarchy's scripts, or nobody. -Asks takes those that ask the shell or start a command, the others are windows and workspaces.
# -JudgedBy names a file that says what each key should have done (tests/keys/guest/right.ps1). Without it "works" means that something changed, and no more.
# -GoOn goes on after another part, in the same shell and the same list. -OnlyThese takes the keys whose description it fits.
param([switch]$Asks, [string]$JudgedBy, [switch]$GoOn, [string]$OnlyThese)
if (-not $GoOn) {
  . C:\t\hypr\tools.ps1
  . C:\kit\rig\ledger.ps1
  if ($JudgedBy) { . $JudgedBy }
  Check-Omarchy 'before'
  Open-Ledger; Plain-Wallpaper
  $born = Get-Date; Limit 'the shell answers' (Start-Shell) 30000
  Check 'the ledger sees into the shell' (@((See).bar).Count -ge 10); Rest $born 15 -Quiet
}
$binds = @(Hyprctl binds | ForEach-Object { $_ }); Check 'the stand-in lists its bindings' ($binds.Count -gt 200) "$($binds.Count)"
$log = 'C:\t\run\hypr\rig\hyprland.log'

# Key names to virtual keys. What isn't here, Windows has no key for.
$vks = @{ RETURN = 13; SPACE = 32; TAB = 9; ESCAPE = 27; BACKSPACE = 8; DELETE = 0x2E; HOME = 0x24; LEFT = 0x25; UP = 0x26; RIGHT = 0x27; DOWN = 0x28; COMMA = 0xBC; PERIOD = 0xBE; SLASH = 0xBF; PRINT = 0x2C; 'code:20' = 0xBD; 'code:21' = 0xBB; 'code:34' = 0xDB; 'code:35' = 0xDD; 'code:49' = 0xC0; 'code:201' = 0x86 }
0..9 | ForEach-Object { $vks["code:$(10 + $_)"] = 0x30 + (($_ + 1) % 10) }
function Named($B) { $k = if ($B.key) { $B.key } else { "code:$($B.keycode)" }; $m = @(); if ($B.modmask -band 64) { $m += 'Super' }; if ($B.modmask -band 4) { $m += 'Ctrl' }; if ($B.modmask -band 8) { $m += 'Alt' }; if ($B.modmask -band 1) { $m += 'Shift' }; $shown = switch -Regex ($k) { '^code:(1\d)$' { [string](([int]$Matches[1] - 9) % 10) } '^code:20$' { '-' } '^code:21$' { '=' } '^code:34$' { '[' } '^code:35$' { ']' } '^code:49$' { '`' } '^code:201$' { 'Copilot key' } default { $k } }; (@($m) + $shown) -join '+' }
function Vk($B) { $k = if ($B.key) { $B.key.ToUpper() } else { "code:$($B.keycode)" }; if ($vks[$k]) { $vks[$k] } elseif ($k -match '^[A-Z]$') { [int][char]$k } }
function Press-Bind($B) {
  $mods = @(); if ($B.modmask -band 64) { $mods += 0x5B }; if ($B.modmask -band 4) { $mods += 0xA2 }; if ($B.modmask -band 8) { $mods += 0xA4 }; if ($B.modmask -band 1) { $mods += 0xA0 }
  if ($B.key -notmatch '^mouse') { Chord (@($mods) + (Vk $B)); return }
  foreach ($m in $mods) { [Desk]::Hold($m) }
  if ($B.key -match '^mouse_(up|down)$') { [Desk]::mouse_event(0x800, 0, 0, $(if ($B.key -eq 'mouse_up') { 120 } else { [uint32]4294967176 }), [UIntPtr]::Zero) }
  elseif ($B.key -match '^mouse:27([23])$') { $d, $u = if ($Matches[1] -eq '2') { 2, 4 } else { 8, 16 }; [Desk]::mouse_event($d, 0, 0, 0, [UIntPtr]::Zero); foreach ($n in 1..12) { [Desk]::mouse_event(1, 12, 8, 0, [UIntPtr]::Zero); Pause 15 'a hand moves so' }; [Desk]::mouse_event($u, 0, 0, 0, [UIntPtr]::Zero) }
  [array]::Reverse($mods); foreach ($m in $mods) { [Desk]::LetGo($m) }
}
# Who a command line goes to: each command it names, as a native program, one of Omarchy's scripts, or nothing.
function Behind([string]$Line) {
  foreach ($word in @(($Line -split '\s+')[0]) + @([regex]::Matches($Line, '\bomarchy-[\w-]+') | ForEach-Object Value) | Select-Object -Unique) {
    $where = if (Test-Path "C:\t\cmds\$word.exe") { 'native' } elseif (Test-Path "C:\t\omarchy\bin\$word") { "Omarchy's script" } elseif (Get-Command $word -CommandType Application -ErrorAction SilentlyContinue) { 'a program' } else { 'no such command' }
    "$($word): $where"
  }
}
# What the stand-in says it was asked for and doesn't do, for one chord, from a pretend run of its own.
function Not-Done($B) {
  $name = (Named $B) -replace 'Copilot key', 'code:201'; if ($B.keycode) { $name = $name -replace '[^+]+$', "code:$($B.keycode)" }
  Own-Words @(& (Hypr-Exe) --check --press ($name -replace '^Super', 'SUPER') 2>&1 | ForEach-Object { [string]$_ }) $B.key
}
# What it says about the config and the start comes first and is the same for every key, but for the keys it never hears of.
function Own-Words([string[]]$Said, [string]$Key) {
  $said = @($Said | ForEach-Object { $_.Trim() -replace '^\d+\.\d+ ' }); $n = 0; for ($i = 0; $i -lt $said.Count; $i++) { if ($said[$i] -like 'config loaded in*') { $n = $i } }
  if ($Key -and $said -contains "not done here: keys Windows does not report ($Key)" -and $Key -like 'mouse_*') { 'it never hears of the mouse wheel' }
  else { @($said | Select-Object -Skip $n | Where-Object { $_ -like 'not done here*' } | ForEach-Object { $_ -replace '^not done here: (dispatcher )?' } | Select-Object -Unique) -join ', ' }
}
function State { "$((Hyprctl activeworkspace | ConvertTo-Json -Compress)) $((Hyprctl activewindow).address) $(Hyprctl clients | ConvertTo-Json -Depth 5 -Compress) $(Hyprctl monitors | ConvertTo-Json -Depth 5 -Compress)" }
# A chord that Windows acts on whatever a hook answers: our stand-in hears its keys all the same, and Omarchy may have something on them. On 25 December Ctrl+Alt+Del opened Windows' own screen and
# closed every window behind it. So nothing of ours may answer: every window stays as it is, and no command starts.
function Windows-Has($B) { ($B.modmask -band 12) -eq 12 -and $B.key -eq 'DELETE' }
function Ask-Kept($B, [string]$Item, [string]$Says, $Who) {
  if ((Active) -ne 'one') { Close-Demos; Hypr-Do 'hl.dsp.focus({ workspace = "1" })'; Open-Demo 'one' 'SteelBlue' | Out-Null }
  $was = State; $from = Get-Date; $started = { @(Starts $from | Where-Object { $_.by -match 'winmakase-hypr\.exe$' }) }; Press-Bind $B
  $ms = Until 3 { (State) -ne $was -or (& $started).Count }; $did = @(& $started | ForEach-Object { Short $_.line 80 }); $name = $Item -replace '^key '
  Check "Windows keeps $name, and nothing of ours answers it" ($ms -lt 0) $(if ($ms -lt 0) { 'nothing in 3 s' } else { "after $ms ms: $(if ((State) -ne $was) { 'the windows changed. ' })started: $($did -join ' | ')" })
  Record $Item $Says $(if ($ms -lt 0) { 'not there' } else { 'wrong' }) $(if ($ms -lt 0) { 'Windows keeps it to itself, and nothing of ours answers it' } else { "Windows keeps it to itself, and ours answers it too: $($did -join ' | ')" }) @{ behind = $Who }; Close-Demos
}
# The third of three windows goes below the second one in Omarchy, so that Super+Up and Down have somewhere to go.
if (-not $Asks) {
  Hypr-Do 'hl.dsp.focus({ workspace = "1" })'; foreach ($d in @('one', 'SteelBlue'), @('two', 'SeaGreen'), @('three', 'IndianRed')) { Open-Demo $d[0] $d[1] | Out-Null }; Start-Sleep 1; Shot 'three-windows'
  $at = @('one', 'two', 'three' | ForEach-Object { $p = Place $_; "$($_) $($p.W)x$($p.H) at $($p.X),$($p.Y)" }) -join ', '; $below = (Place 'three').Y -gt (Place 'two').Y -and (Place 'three').X -eq (Place 'two').X
  Record 'three windows' 'where the third one goes' $(if ($below) { 'works' } else { 'wrong' }) $(if ($below) { "below the second. $at" } else { "beside the others, where Omarchy puts it below the second. $at" }) @{ shot = 'three-windows' }
}

foreach ($b in $binds) {
  $line = [string]$b.arg; $isGlobal = $line -match 'hl\.dsp\.global\("omarchy:([^"]+)"\)'; $isExec = $b.dispatcher -eq 'exec'
  if ([bool]$Asks -ne ($isGlobal -or $isExec)) { continue }
  $name = Named $b; $says = if ($b.description) { $b.description } else { $b.dispatcher }; $item = "key $name"; if ($OnlyThese -and $says -notmatch $OnlyThese) { continue }; if ($JudgedBy -and $says -like 'Windows: *') { continue } # tests/keys/guest/given.ps1 has those, at the end: one of them starts Narrator
  $to = if ($isGlobal) { "the shell: $($Matches[1])" } elseif ($isExec) { $line } else { "the stand-in: $line" }
  if ($isExec) { $who = @(Behind $line) } else { $who = @($to) }
  if ($b.key -like 'switch:*') { Record $item 'a lid switch' 'not there' 'Windows deals with the lid itself' @{ behind = $who }; continue }
  if ($JudgedBy -and $b.key -match '^XF86Audio(RaiseVolume|LowerVolume|Mute)$') { Record $item $says 'not run' 'it needs a sound device; keys-sound has it' @{ behind = $who }; continue }
  if (-not (Vk $b) -and $b.key -notmatch '^mouse') { Record $item $says 'not there' 'Windows has no such key, or keeps it to itself' @{ behind = $who }; continue }
  if (Windows-Has $b) { Ask-Kept $b $item $says $who; continue }
  if ($b.modmask -eq 64 -and $b.key -eq 'L') { Record $item $says 'not run' 'Win+L: Windows locks the PC with it whatever a hook answers, and nobody can sign in here again' @{ behind = $who }; continue }
  if ($line -match 'system-lock') { Record $item $says 'not run' 'it locks Windows; cmds-lock has it' @{ behind = $who }; continue }
  if (-not (Shell-Alive)) { Record $item $says 'errors' 'the shell is no longer running'; continue }
  if ($Asks) {
    $sandbox = if ($line -match 'monitor-internal') { 'no laptop screen here' } elseif ($line -match 'battery') { 'no battery here' } elseif ($line -match 'weather') { 'no network here' } else { '' }
    if ($isExec -and $who[0] -match 'no such command') { Record $item $says 'not there' $who[0] @{ behind = $who }; continue }
    # A key about windows needs one in front, and one that dismisses a notification needs a notification.
    $onWindow = $line -match 'omarchy-hyprland-w(indow|orkspace)'
    if ($onWindow -and (Active) -ne 'one') { Hypr-Do 'hl.dsp.focus({ window = "title:^one$" })'; if ((Until 1 { (Active) -eq 'one' }) -lt 0) { Close-Demos; Start-Sleep -Milliseconds 300; Hypr-Do 'hl.dsp.focus({ workspace = "1" })'; Open-Demo 'one' 'SteelBlue' | Out-Null }; if ($JudgedBy) { $null = Until 3 { (Foreground) -eq 'one' } } }
    if ($line -match 'omarchy:ipc\.notifications\.(act|dismiss|keyboard)') { Ipc notifications notify 'A card' 'to dismiss' critical | Out-Null; Start-Sleep 2 }
    $had = if ($JudgedBy) { World }; $desktop = if ($onWindow) { State }; $hyprId = (Get-Process winmakase-hypr).Id; $script:ended = ''
    Step $item $says { Press-Bind $b; if ($isExec) { $w = [Diagnostics.Stopwatch]::StartNew(); Start-Sleep -Milliseconds 700; while ($w.Elapsed.TotalSeconds -lt 8 -and @(Get-CimInstance Win32_Process -Filter "ParentProcessId=$hyprId" | Where-Object { $_.Name -match '^(bash|omarchy)' }).Count) { Start-Sleep -Milliseconds 200 } } } $(if ($isExec) { 0.8 } else { 1.8 }) $null $sandbox
    $r = $items[$items.Count - 1]; $r.behind = $who + @($r.behind)
    # What Hyprland starts is not the shell's, so its exit code is read here.
    $mine = @(Starts $from0 | Where-Object { $_.by -match 'winmakase-hypr\.exe$' -and (Bad $_) }); if ($isExec -and $mine -and $r.verdict -ne 'errors') { $r.why = "exit $($mine[0].code) of $(Short $mine[0].line 80). $($r.why)"; $r.verdict = 'errors' }
    if ($onWindow -and $r.verdict -in 'wrong', 'errors' -and (State) -ne $desktop) { $r.why = "the desktop changed$(if ($r.verdict -eq 'errors') { ". behind it: $($r.why)" })"; $r.verdict = 'works' }
    if ($r.verdict -eq 'wrong') { $n = Not-Done $b; if ($n) { $r.verdict = 'not there'; $r.why = "the stand-in says that it doesn't do this: $n" } }
    if ($JudgedBy -and $r.verdict -ne 'not there') { $not = [string](Amiss-Asked $says $line $r $had (World)); if ($not -eq '?') { if ($r.verdict -in 'works', 'wrong') { $r.verdict = 'not judged' } } elseif ($not) { $r.verdict = 'wrong'; $r.why = "$not. $($r.why)" } else { $r.verdict = 'works' }; "JUDGED $item, $($says): $($r.verdict). $not" | Out-Host }
    Close-All
    if ($line -match 'toggle-(bar|fullscreen-desktop|idle)|window-(gaps|single|transparency)|scaling|toggleDnd') { $again = if ($line -match 'scaling up') { $binds | Where-Object { $_.arg -match 'scaling down' } } else { $b }; Press-Bind $again; Start-Sleep 2 }
    if ($line -match 'window-pop') { Close-Demos } # a window that is popped out floats on by itself, whatever the keys after this one do to its workspace
    continue
  }
  # Windows and workspaces: three windows on workspace 1, the last one in front, unless the binding needs something else.
  $wanted = $line -match 'group|close|resize|swap|direction|float|fullscreen|togglesplit|move|drag|special|Universal' -or $says -match 'Universal|Select all'
  if ((Get-Process demo -ErrorAction SilentlyContinue | Measure-Object).Count -ne 3 -or $dirty) { Close-Demos; Start-Sleep -Milliseconds 300; Hypr-Do 'hl.dsp.focus({ workspace = "1" })'; foreach ($d in @('one', 'SteelBlue'), @('two', 'SeaGreen'), @('three', 'IndianRed')) { Open-Demo $d[0] $d[1] | Out-Null }; $dirty = $false }
  if ((Workspace) -ne 1) { Hypr-Do 'hl.dsp.focus({ workspace = "1" })' }
  $front = switch -Regex ($line) { 'direction = "r"' { 'one' } 'direction = "d"' { 'two' } default { 'three' } }
  if ((Active) -ne $front) { Hypr-Do "hl.dsp.focus({ window = `"title:^$front`$`" })"; $null = Until 1 { (Active) -eq $front } }
  if ($line -match 'focus\(1\)|m-1') { Hypr-Do 'hl.dsp.focus({ workspace = "2" })' } elseif ($line -match 'previous_per_monitor') { Hypr-Do 'hl.dsp.focus({ workspace = "2" })'; Start-Sleep -Milliseconds 200; Hypr-Do 'hl.dsp.focus({ workspace = "1" })' }
  elseif ($line -match 'm\+1') { Hypr-Do 'hl.dsp.window.move({ workspace = "2", follow = false })'; Start-Sleep -Milliseconds 300; $dirty = $true }
  elseif ($line -match 'move_window\(1[,)]') { Hypr-Do 'hl.dsp.window.move({ workspace = "2" })'; Start-Sleep -Milliseconds 300; $dirty = $true }
  elseif ($line -match 'group\.(next|prev|active)|out_of_group') { Hypr-Do 'hl.dsp.group.toggle()'; Start-Sleep -Milliseconds 200; Hypr-Do 'hl.dsp.focus({ direction = "u" })'; Hypr-Do 'hl.dsp.window.move({ into_group = "d" })'; Start-Sleep -Milliseconds 200; $dirty = $true }
  elseif ($line -match 'into_group') { Hypr-Do 'hl.dsp.focus({ direction = "u" })'; Hypr-Do 'hl.dsp.group.toggle()'; Hypr-Do 'hl.dsp.focus({ direction = "d" })'; Start-Sleep -Milliseconds 200; $dirty = $true }
  if ($b.key -match '^mouse') { $p = Place 'three'; [Desk]::SetCursorPos($p.X + 150, $p.Y + 200) | Out-Null }
  Start-Sleep -Milliseconds 250; $before = State; $edit = "$([Hyp]::Text((Place 'three').Handle))"; if ($says -match 'Select all|Universal') { $dirty = $true; Set-Clipboard 'ledger'; $p = Place 'three'; Click ($p.X + 200) ($p.Y + 60); Start-Sleep -Milliseconds 300; [Windows.Forms.SendKeys]::SendWait('^aabc'); if ($says -match 'copy|cut') { [Windows.Forms.SendKeys]::SendWait('^a') }; Start-Sleep -Milliseconds 300; $edit = [Hyp]::Text((Place 'three').Handle) }
  $had = if ($JudgedBy) { World }; Press-Bind $b; $ms = Until 1.5 { (State) -ne $before }; Start-Sleep -Milliseconds 150
  if ($says -match 'Select all|Universal') {
    Start-Sleep -Milliseconds 400; if ($says -match 'Select all') { [Windows.Forms.SendKeys]::SendWait('x'); Start-Sleep -Milliseconds 300 }; $is = [Hyp]::Text((Place 'three').Handle); $clip = [string](Get-Clipboard)
    $ok = switch -Regex ($says) { 'Select all' { $is -eq 'x' } 'copy' { $clip -eq 'abc' } 'cut' { $clip -eq 'abc' -and $is -eq '' } 'paste' { $is -eq 'abcledger' } }
    Record $item $says $(if ($ok) { 'works' } else { 'wrong' }) "the text box went from '$edit' to '$is', the clipboard has '$clip'" @{ behind = $who }; continue
  }
  if ($ms -ge 0) {
    $dirty = $dirty -or $wanted; $not = ''; if ($JudgedBy) { $null = Until 2 { -not (Amiss $says $had (World)) }; $now = World; $not = [string](Amiss $says $had $now) }
    Record $item $says $(if ($not -eq '?') { 'not judged' } elseif ($not) { 'wrong' } else { 'works' }) "$(if ($not -and $not -ne '?') { "$not. " })the desktop changed after $ms ms$(if ($JudgedBy) { ". Before: $(Say-World $had). After: $(Say-World $now)" })" @{ behind = $who }; if ($line -match 'special') { Press-Bind $b; Start-Sleep -Milliseconds 500; if ($JudgedBy) { Close-All } }; continue } # the console's key opens the agent's picker as well, and while that is open no window gets the keyboard
  $n = Not-Done $b
  if ($n) { Record $item $says 'not there' "the stand-in says that it doesn't do this: $n" @{ behind = $who } } elseif ($line -match 'monitor') { Record $item $says 'not seen' 'there is only one screen here' @{ behind = $who } } else { Record $item $says 'wrong' 'nothing changed' @{ behind = $who } }
}
if (Test-Path $log) { Copy-Item $log $Out }; Close-Demos
Close-Ledger
