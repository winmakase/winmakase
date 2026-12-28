# Not in the gate, as it takes 130 MB of strangers' code that changes only when we take newer: ten plugins more, and the commands that nobody calls. Its builder runs it when crates/winmakase-omarchy/src/plugins.rs or git.rs, or the shell's plugin side, changes.
# The packs lie in the lab, artifacts/cmds-plugins/guest, each with the commit that community/PINNED.txt names. Their code runs in a test machine and nowhere else.
# Red means: one of these plugins can't be added, turned on with one question and taken away again, or a command that is left to Omarchy's script no longer answers.
# Runs once: nothing here is a matter of chance.
# Must have run: quickshell, winmakase-hypr, omarchy
# Takes long: eleven plugins, five seconds each
. C:\t\cmds\plugins.ps1
$env:WINMAKASE_MOUNT = 'C:/t'; $kept = 'C:\t\home\.local\state\omarchy'; $packs = @(Get-ChildItem C:\t\cmds-plugins\*.pack); Must 'set-up: the ten packs are there' ($packs.Count -eq 10) $packs.Count
try {
Put-Git; Check-Omarchy 'before'; Limit 'the shell answers' (Start-Shell) 30000; Plain-Wallpaper

# ---- Commands of Omarchy's that nobody calls, and that we leave to its scripts ----
$name = [IO.File]::ReadAllText("$kept\current\theme.name").Trim(); $should = (Get-Culture).TextInfo.ToTitleCase($name.Replace('-', ' ')); $said = Bash 'omarchy-theme-current'; Check 'the theme''s name' ($code -eq 0 -and $said -ceq $should) "'$said' for $name"
# Omarchy's script does nothing on a PC that can't sleep, but for a card that says so. Windows says whether this one can; a test machine can't.
$flag = "$kept\toggles\suspend-off"; function Cards { -join $(foreach ($f in 'live.json', 'history.json') { try { Still "$kept\notifications\$f" } catch { } }) }
$sleeps = (powercfg.exe /a | Out-String) -match '(?s)are available on this system:(.*?)(are not available on this system|$)' -and $Matches[1] -match 'Standby'
$had = Test-Path $flag; $null = Bash 'omarchy-toggle-suspend'; $first = $code; $a = Test-Path $flag; $word = if ($sleeps) { 'menu' } else { 'turned off on this machine' }; $ms = Until 10 { (Cards) -match $word }; $null = Bash 'omarchy-toggle-suspend'
Check 'the switch for suspend does what Omarchy''s does on this PC' ($first -eq 0 -and $code -eq 0 -and ($a -ne $had) -eq $sleeps -and (Test-Path $flag) -eq $had -and $ms -ge 0) "Windows can sleep here: $sleeps; exit $first and $code; set: $had, $a, $(Test-Path $flag); a card with '$word' after $ms ms"
$null = Bash 'omarchy-toggle suspend-off'; $a = Test-Path $flag; $null = Bash 'omarchy-toggle suspend-off'; Check 'what it switches can be switched, there and back' ($a -ne $had -and (Test-Path $flag) -eq $had) "set: $had, $a, $(Test-Path $flag)"
function Folders { @((New-Object -ComObject Shell.Application).Windows()).Count }
foreach ($n in 'omarchy-launch-nautilus', 'omarchy-launch-nautilus-cwd') { $was = Folders; $said = Bash $n; $c = $code; $ms = Until 20 { (Folders) -gt $was }; Check "$n opens a folder" ($c -eq 0 -and $ms -ge 0) "exit $c $said, after $ms ms" }
foreach ($w in @((New-Object -ComObject Shell.Application).Windows())) { $w.Quit() }
foreach ($n in 'omarchy-power-present', 'omarchy-system-stats-memory') { $said = Bash $n; Note "$n answers" "exit $code, $($said -replace "`n", ' / ')" }

# ---- Plugins ----
foreach ($pack in @('C:\t\cmds\plugins\omastats-next.pack') + $packs.FullName) {
  $it = Bring $pack $(if ($pack -like '*omastats-next.pack') { 'd1963745d3300c11db503e0c15578644dc52d193' }); Add-It $it
  if ($it.id -like '*.commandbar') { # it uses Python, which isn't here: the one a second question used to come for
    $p = Start-Process "$cmds\omarchy-menu-plugin.exe" enable -PassThru -WindowStyle Hidden; $null = $p.Handle; $up = Until 10 { (Front).Process -eq $shell.Id }; Must 'the menu lists what can be turned on' ($up -ge 0) (Say-Front (Front)); Keys $it.name; Pause 700 'the shell writes nothing down when the list has followed what is typed'; Shot "menu-commandbar"; Keys '{ENTER}'
    $ms = Until 10 { Is-On $it.id }; Shot "menu-commandbar-after"; Check 'picking one in the menu turns it on, with no second question' ($ms -ge 0 -and $p.WaitForExit(5000)) "on after $ms ms"
    if (-not $p.HasExited) { Keys '{ESC}'; [void]$p.WaitForExit(5000) }
  } else { Turn-On $it }
  if ($it.id -like '*.omasettings') { $said = Bash ". /t/home/.config/omarchy/plugins/$($it.id)/lib/core.sh; . /t/home/.config/omarchy/plugins/$($it.id)/lib/state.sh; state_theme"; Check 'OmaSettings gets the theme''s name' ($said -ceq $should) "'$said'" }
  Take-Away $it
}
Check-Omarchy 'after'
} finally { Take-Git }
