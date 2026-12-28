# Whether the walk over the keys (keys-walk) can see a wrong one. Six keys are given another job in the user's own file, each with Omarchy's description left as it was. Before
# 25 December the ledger called every one of these "works", as something did change. Beside them two that are left alone, which have to be right.
# Red means: a key that does the wrong thing would be counted as working, so the count of the keys says nothing.
# Must have run: quickshell, winmakase-hypr
# Takes long: the shell starts and eight keys are pressed, with the look at rest before them
# Not in the gate, as it guards the count and not the kit
$its = 'C:\t\home\.config\hypr'; if (-not (Test-Path $its)) { Copy-Item -Recurse C:\t\omarchy\config\hypr $its }
[IO.File]::AppendAllText("$its\bindings.lua", @'

o.rebind("SUPER + code:12", "Switch to workspace 3", hl.dsp.focus({ workspace = "4" }))
o.rebind("SUPER + LEFT", "Focus on left window", hl.dsp.focus({ direction = "u" }))
o.rebind("SUPER + F", "Full screen", hl.dsp.window.fullscreen({ mode = "maximized" }))
o.rebind("SUPER + code:20", "Expand window left", hl.dsp.window.resize({ x = -25, y = 0, relative = true }))
o.rebind("SUPER + CTRL + C", "Capture menu", { menu = "toggle" })
o.rebind("SUPER + SHIFT + N", "Editor", { omarchy = "files" })
'@)
$these = '^(Switch to workspace [23]|Focus on (left|right) window|Full screen|Expand window left|Capture menu|Editor)$'
. C:\kit\rig\ledger-keys.ps1 -JudgedBy C:\t\keys\right.ps1 -OnlyThese $these
. C:\kit\rig\ledger-keys.ps1 -JudgedBy C:\t\keys\right.ps1 -OnlyThese $these -Asks -GoOn
$said = @{}; foreach ($i in $items | Where-Object { $_.item -like 'key *' }) { $said[$i.action] = "$($i.verdict): $($i.why)" }
foreach ($w in 'Switch to workspace 3', 'Focus on left window', 'Full screen', 'Expand window left', 'Capture menu', 'Editor') { Check "called wrong: $w" ("$($said[$w])" -like 'wrong: *') "$($said[$w])" }
foreach ($w in 'Switch to workspace 2', 'Focus on right window') { Check "called right: $w" ("$($said[$w])" -like 'works: *') "$($said[$w])" }
