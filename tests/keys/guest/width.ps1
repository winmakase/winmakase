# Super+Home brings back the width that Super+Alt+Home saved. The ledger has one window, and it has its width still, so there the key has nothing to do: here two lie side by side, and the line between them is moved in between.
# To be run after ledger-keys.ps1, with its functions. It writes the result over what the ledger said of the key.
$super = 0x5B; $alt = 0xA4
Close-Demos; $null = Until 5 { -not (Place 'one') }; Hypr-Do 'hl.dsp.focus({ workspace = "1" })'; Open-Demo 'one' 'SteelBlue' | Out-Null; Open-Demo 'two' 'SeaGreen' | Out-Null; $null = Until 5 { (Foreground) -eq 'two' }
# Both are tiles beside each other. Before that a new one still has its own width, which nobody would want back (keys-walk-1226-191637: 700).
$null = Until 10 { $a = Place 'one'; $b = Place 'two'; $a -and $b -and [math]::Abs($a.W - $b.W) -le 2 -and [math]::Abs($a.X - $b.X) -gt 60 }
$saved = 'C:\t\home\.local\state\omarchy\windows'; Remove-Item "$saved\*" -Force -ErrorAction SilentlyContinue; $wide = (Place 'two').W
Chord ([int[]]@($super, $alt, 0x24)); $kept = Until 8 { @(Get-ChildItem "$saved\*.width" -ErrorAction SilentlyContinue).Count -gt 0 }; Pause 500 'the script ends'
Chord ([int[]]@($super, 0xBD)); $moved = Until 3 { [math]::Abs((Place 'two').W - $wide) -gt 60 }; $between = (Place 'two').W
Chord ([int[]]@($super, 0x24)); $back = Until 10 { [math]::Abs((Place 'two').W - $wide) -le 2 }
$says = "$wide wide, $between after the line was moved, $((Place 'two').W) after Super+Home"; Shot 'width-restored'
$r = @($items | Where-Object { $_.item -eq 'key Super+Home' })[0]
if ($r) { $r.verdict = if ($kept -lt 0 -or $moved -lt 0) { 'not judged' } elseif ($back -ge 0) { 'works' } else { 'wrong' }; $r.why = $says; $r.shot = 'width-restored'; "JUDGED $($r.item), $($r.action): $($r.verdict). $says" | Out-Host; [IO.File]::WriteAllText("$Out\ledger.json", (ConvertTo-Json @{ scenario = $Scenario; kit = $Kit.version; items = @($items) } -Depth 6)) }
Close-Demos
