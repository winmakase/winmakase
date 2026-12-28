# The ledger, part three: the launcher, the theme and background pickers, every theme, and what else opens over the desktop.
# Not in the gate, as the whole walk takes an evening. The rig's builder runs it once on kit seven; then it is a test of the keyboard's owner, or it goes.
. C:\kit\rig\ledger.ps1
Check-Omarchy 'before'
Open-Ledger; & C:\t\cmds\omarchy-theme-set.exe tokyo-night 2>&1 | Out-Null; Plain-Wallpaper
$born = Get-Date; Limit 'the shell answers' (Start-Shell) 30000
Check 'the ledger sees into the shell' (@((See).bar).Count -ge 10); Rest $born 15 -Quiet
function Over($Seen) { @($Seen.windows | Where-Object { $_.window -match 'OverlayWindow|KeyboardPanel|PopupCard' }) }

# The launcher: the apps, whether their icons load, a search, and what Enter would start.
Step 'launcher' 'opens' { Ipc omarchy.dock apps } 3 { param($b, $a) $w = Over $a; $t = @(Texts $w); if (-not $w) { 'wrong: it does not open' } elseif ($t.Count -lt 3) { "empty: $($t.Count) texts" } elseif (@($w.broken).Count) { "wrong: $(@($w.broken).Count) icons don't load, such as $(@($w.broken)[0])" } else { "works: $($t.Count) texts, $(($w | Measure-Object pictures -Sum).Sum) pictures" } }
Step 'launcher' 'typing narrows it' { Keys 'character' } 1.5 { param($b, $a) $t = @(Texts (Over $a)); if (($t -join '|') -notmatch 'Character Map') { "wrong: no Character Map among '$($t[0..3] -join ', ')'" } else { "works: '$($t[0..3] -join ', ')'" } }
Step 'launcher' 'Enter starts the app' { Keys '{ENTER}' } 2.5; Close-All
Step 'launcher' 'an app nobody has' { $null = Ipc omarchy.dock apps; Start-Sleep 1; Keys 'zzzqqq' } 1.5 { param($b, $a) $t = @(Texts (Over $a)); "works: says '$($t[0..3] -join ', ')'" }; Close-All

# The pickers, by hand: open, one to the right, Enter.
function Theme { ([IO.File]::ReadAllText("$state0\theme.name")).Trim() }
function Wallpaper { $i = Get-Item "$state0\background" -ErrorAction SilentlyContinue; if ($i) { "$(if ($i.Target) { $i.Target }) $((Get-FileHash $i.FullName).Hash.Substring(0, 12))" } else { 'none' } }
foreach ($pick in @('theme', 'themes'), @('background', 'backgrounds')) {
  if ($pick[0] -eq 'background') { $own = "C:\t\home\.config\omarchy\backgrounds\$(Theme)"; New-Item -ItemType Directory -Force $own | Out-Null; Copy-Item (Get-ChildItem C:\t\run\pictures\*.png | Select-Object -First 1).FullName "$own\second.png" } # most themes bring one picture only
  $what = $pick[0]; $now = { if ($what -eq 'theme') { Theme } else { Wallpaper } }
  Step "$what picker" 'opens' { & C:\t\cmds\omarchy-menu.exe summon "appearance.$what" 2>&1 | Out-Null } 4 { param($b, $a) $w = Over $a; $n = ($w | Measure-Object pictures -Sum).Sum; if (-not $w) { 'wrong: it does not open' } elseif (-not $n) { 'empty: no pictures in it' } elseif (@($w.broken).Count) { "wrong: $(@($w.broken).Count) pictures don't load" } else { "works: $n pictures, '$(@(Texts $w)[0..2] -join ', ')'" } }
  $was = & $now; $behind = [Desk]::Pixel(300, 300) -join ' '
  Step "$what picker" 'one to the right, Enter' { Keys '{RIGHT}'; Start-Sleep -Milliseconds 600; Keys '{ENTER}' } 7 { param($b, $a) $is = & $now; if (Over $a) { 'wrong: the picker stays open' } elseif ($is -eq $was) { "wrong: still $was" } else { "works: from $was to $is$(if ($what -eq 'background') { "; the screen behind went from $behind to $([Desk]::Pixel(300, 300) -join ' ')" })" } }; Close-All
}
# Every theme, as the picker sets it. The bar has to be there afterwards and the wallpaper has to be the theme's.
$themes = @(& C:\t\cmds\omarchy-theme-list.exe 2>$null | Where-Object { $_.Trim() }); Check 'there are themes' ($themes.Count -gt 5) "$($themes.Count)"
foreach ($name in $themes) {
  $slug = $name.Trim().ToLower() -replace ' ', '-'
  Step "theme $slug" 'is set' { $said = & C:\t\cmds\omarchy-theme-set.exe $name.Trim() 2>&1 | Out-String; $script:code = $LASTEXITCODE } 2.5 { param($b, $a) $paper = Get-Item "$state0\background" -ErrorAction SilentlyContinue; if ($code) { "errors: exit $code" } elseif ((Theme) -ne $slug) { "wrong: the theme is $(Theme)" } elseif (-not $paper) { 'wrong: no wallpaper' } elseif (@($a.bar | Where-Object { $_.shown }).Count -lt 8) { 'wrong: the bar is not whole' } else { "works: with its wallpaper $(if ($paper.Target) { Split-Path ([string]$paper.Target) -Leaf })" } }
}
& C:\t\cmds\omarchy-theme-set.exe tokyo-night 2>&1 | Out-Null; Plain-Wallpaper; Start-Sleep 2

# What else opens over the desktop.
foreach ($o in @('clipboard history', 'omarchy.clipboard'), @('emojis', 'omarchy.emojis'), @('reminder', 'omarchy.reminders'), @('wi-fi code', 'omarchy.wifiqr'), @('speed test', 'omarchy.speedtest'), @('disk speed test', 'omarchy.disk-speedtest')) {
  $id = $o[1]; Step $o[0] 'opens' { Ipc shell summon $id '{}' } 3; Close-All
}
Set-Clipboard 'ledger'; Start-Sleep 2
Step 'clipboard history' 'after something was copied' { Ipc shell summon omarchy.clipboard '{}' } 2 { param($b, $a) if (((Texts (Over $a)) -join '|') -match 'ledger') { 'works: it has it' } else { 'wrong: what was copied is not in it' } }; Close-All
Step 'notification' 'shows a card' { Ipc notifications notify 'Ledger' 'A card' normal } 2 { param($b, $a) if (((Texts $a.windows) -join '|') -match 'A card') { 'works: the card shows' } else { 'wrong: no card' } }
Step 'notification' 'is dismissed' { Ipc notifications dismissAll } 2 { param($b, $a) if (((Texts $a.windows) -join '|') -match 'A card') { 'wrong: the card stays' } else { 'works: the card is gone' } }
Step 'notification' 'the history' { Ipc notifications showHistory } 2 { param($b, $a) if (((Texts $a.windows) -join '|') -match 'A card') { 'works: it has the card' } else { 'wrong: the card is not in it' } }; Close-All
Step 'on-screen display' 'volume' { & C:\t\cmds\omarchy-osd.exe -i volume -p 40 2>&1 | Out-Null } 0.6
Step 'keybindings list' 'opens' { & C:\t\cmds\omarchy-menu.exe summon learn.keybindings 2>&1 | Out-Null } 3 { param($b, $a) $t = @(Texts (Over $a)); if ($t.Count -lt 10) { "empty: $($t.Count) texts" } else { "works: $($t.Count) texts in view" } }; Close-All
Close-Ledger
