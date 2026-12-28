# Presses every key that Omarchy binds, with real keys and the Windows key as Super, and looks whether the right thing came of it: the window that should have the keyboard has it,
# the workspace that was asked for shows, the menu that opens is the one the key is for. What is right for each is in tests/keys/guest/right.ps1, by Omarchy's own description.
# Red means: the walk did not get to its end, or a key was still down after it. What each key did is in ledger.json, and LAB/builders/keys/keys.md has the table.
# Must have run: quickshell, winmakase-hypr
# Takes long: some 240 keys, one after the other, and a look at the desktop before and after each
# Not in the gate, as it is a count and not yet a guard: keys that do nothing are in it by choice
. C:\kit\rig\ledger-keys.ps1 -JudgedBy C:\t\keys\right.ps1
. C:\kit\rig\ledger-keys.ps1 -JudgedBy C:\t\keys\right.ps1 -Asks -GoOn
. C:\t\keys\width.ps1
. C:\t\keys\given.ps1
$null = Until 3 { -not @([Desk]::Held()).Count }; $held = @([Desk]::Held() | ForEach-Object { '0x{0:X2}' -f $_ })
Check 'no key stays down, and Caps Lock is off' (-not $held -and -not [Desk]::Light(0x14)) "held: $($held -join ' '); Caps Lock $([Desk]::Light(0x14))"
$keys = @($items | Where-Object { $_.item -like 'key *' }); Note 'keys' "$($keys.Count): $(($keys | Group-Object { $_.verdict } | Sort-Object Count -Descending | ForEach-Object { "$($_.Count) $($_.Name)" }) -join ', ')"
foreach ($k in $keys | Where-Object { $_.verdict -in 'wrong', 'errors', 'not judged' }) { "$($k.verdict): $($k.item), $($k.action). $($k.why)" | Out-Host }
