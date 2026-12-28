# The keys of Omarchy's that we give to Windows (crates/winmakase-hypr-core/src/windows.lua and win_keys.rs), and those of the volume, which keys-sound asks for by name. They are in no list of the stand-in's, so ledger-keys.ps1 never presses them.
# To be run after it, with its functions. What Windows does with each is written down: who is in front afterwards, what was started, and the volume.
# -Only takes those whose name it fits.
param([string]$Only)
$super = 0x5B; $ctrl = 0xA2; $alt = 0xA4; $shift = 0xA0
$given = @(
  @('Super+D', 'Omavoice', @($super, 0x44)), @('Super+G', 'Toggle window grouping', @($super, 0x47)), @('Super+Alt+G', 'Move active window out of group', @($super, $alt, 0x47)), @('Super+Alt+K', 'Tmux keybindings', @($super, $alt, 0x4B)), @('Super+Ctrl+Return', 'Herdr', @($super, $ctrl, 13)),
  @('Print', 'Screenshot', @(, 0x2C)), @('XF86Calculator', 'Calculator', @(, 0xB7)),
  @('XF86AudioRaiseVolume', 'Volume up', @(, 0xAF)), @('XF86AudioLowerVolume', 'Volume down', @(, 0xAE)), @('Alt+XF86AudioRaiseVolume', 'Volume up precise', @($alt, 0xAF)), @('Alt+XF86AudioLowerVolume', 'Volume down precise', @($alt, 0xAE)), @('XF86AudioMute', 'Mute', @(, 0xAD)), @('Shift+XF86AudioMute', 'Switch audio output', @($shift, 0xAD)),
  @('XF86AudioNext', 'Next track', @(, 0xB0)), @('XF86AudioPrev', 'Previous track', @(, 0xB1)), @('XF86AudioPlay', 'Play', @(, 0xB3)))
$its = 'Narrator', 'SnippingTool', 'ScreenClippingHost', 'ScreenSketch', 'CalculatorApp', 'Calculator', 'GameBar', 'GameBarFTServer'
function Sound-Is { $v = try { [Sound]::Now() } catch { }; if ($v) { "$($v[0])$(if ($v[1]) { ' muted' })" } else { 'no device' } }
$had = @(Get-Process $its -ErrorAction SilentlyContinue | ForEach-Object { $_.Id }) # one that ran before is not ours to end
Close-Demos; Hypr-Do 'hl.dsp.focus({ workspace = "1" })'; Open-Demo 'one' 'SteelBlue' | Out-Null
foreach ($g in $given | Where-Object { -not $Only -or $_[0] -match $Only }) {
  if ($items | Where-Object { $_.item -eq "key $($g[0])" }) { continue } # the stand-in has this one itself by now, and the ledger has pressed it
  if ((Foreground) -ne 'one') { Hypr-Do 'hl.dsp.focus({ window = "title:^one$" })'; $null = Until 2 { (Foreground) -eq 'one' } }
  $loud = $g[0] -match 'Volume|AudioMute' -and (Sound-Is) -ne 'no device'; if ($loud) { $null = Until 5 { (Ipc osd state) -match 'closed' } }
  $from = Get-Date; $sound = Sound-Is; $was = Foreground; $clip = [Windows.Forms.Clipboard]::ContainsImage(); if ($clip) { [Windows.Forms.Clipboard]::Clear() }
  Chord ([int[]]$g[2]); $null = Until 4 { (Foreground) -ne $was -or (Sound-Is) -ne $sound -or [Windows.Forms.Clipboard]::ContainsImage() }; $osd = $loud -and (Until 1 { (Ipc osd state) -match 'open' }) -ge 0; Pause 500 'Windows has it on the screen'
  $front = Front; $ran = @(Starts $from | Where-Object { $_.exe -notmatch '\\(conhost|svchost|taskhostw|auditpol|RuntimeBroker|backgroundTaskHost|dllhost|qs)\.exe$' -and -not $usual.Contains($_.line) } | ForEach-Object { [IO.Path]::GetFileName($_.exe) } | Select-Object -Unique)
  $did = @(); if ((Foreground) -ne $was) { $did += "in front: $(Say-Front $front)" }; if ((Sound-Is) -ne $sound) { $did += "the volume went from $sound to $(Sound-Is)" }; if ($osd) { $did += "Omarchy's display shows it" }; if ([Windows.Forms.Clipboard]::ContainsImage()) { $did += 'a picture is on the clipboard' }; if ($ran) { $did += "started: $($ran -join ', ')" }
  $shot = "given-$($g[0] -replace '\W+', '-')".ToLower(); Shot $shot
  Record "key $($g[0])" $g[1] 'Windows has it' $(if ($did) { $did -join '. ' } else { "nothing to be seen in 4 s; sound: $sound" }) @{ behind = @('given to Windows by us'); shot = $shot }
  Get-Process $its -ErrorAction SilentlyContinue | Where-Object { $_.Id -notin $had } | Stop-Process -Force -ErrorAction SilentlyContinue; if ($g[0] -eq 'Super+D') { Chord ([int[]]$g[2]); $null = Until 2 { (Foreground) -eq 'one' } }
}
Close-Demos
