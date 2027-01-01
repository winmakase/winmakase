# Three places that said something was so when it wasn't: the list of keys, the key for the layout, and the switch for the screensaver.
# Red means: Super+Alt+L stops at scrolling, a layout that isn't built, and its card says so while the windows are tiles; or the layout it names isn't the one on the screen; or the screensaver's command flips a mark that nothing reads, instead of opening Windows' dialog; or the list of keys, on Super+K, offers one that does nothing here, or one that Windows keeps, or says Omarchy's word for a key that does Windows' own. So it was in every kit up to db97b98.
# Runs once: nothing in it is a matter of time.
# Must have run: winmakase-hypr, omarchy-menu-keybindings, omarchy-hyprland-workspace-layout-toggle, omarchy-toggle-screensaver
. C:\t\hypr\tools.ps1
$state = 'C:\t\home\.local\state\omarchy'; if (-not (Test-Path C:\t\home\.config\hypr\hyprland.lua)) { $null = New-Item -ItemType Directory -Force C:\t\home\.config; Copy-Item -Recurse -Force C:\t\omarchy\config\hypr C:\t\home\.config }
function Clients { @(Hyprctl clients | ForEach-Object { $_ }) }
# The file is replaced as a whole. In that moment nobody can read it, and what it said before still holds; and whoever reads it may not stand in the way.
$saved = ''
function Layout {
  $t = try { $r = New-Object IO.StreamReader (New-Object IO.FileStream "$state\workspace-layouts\1.lua", 'Open', 'Read', 'ReadWrite, Delete'); try { $r.ReadToEnd() } finally { $r.Dispose() } } catch [IO.FileNotFoundException], [IO.DirectoryNotFoundException] { '' } catch { $saved }
  $script:saved = $t; if ($t -match 'mode = "(\w+)"') { $Matches[1] } else { 'dwindle' }
}
function Say { "saved: $(Layout); $(@(Clients | ForEach-Object { "$($_.class) $(if ($_.floating) { 'floats' } else { 'is a tile' })" }) -join ', ')" }
Plain-Wallpaper; Start-Hypr | Out-Host
$does = @{}; & C:\t\cmds\omarchy-menu-keybindings.exe --print | ForEach-Object { if ($_ -match '^(.{35}) \S+ (.*)$') { $does[$Matches[1].Trim()] = $Matches[2] } }; Must 'set-up: there is a list of keys' ($does.Count -gt 150) "$($does.Count) of them"
$offers = @('SUPER + L', 'XF86Display', 'XF86MonBrightnessUp', 'SUPER ALT + 1', 'SUPER ALT + UP', 'SUPER CTRL + LEFT' | Where-Object { $does[$_] } | ForEach-Object { "$($_): $($does[$_])" })
Check 'the list of keys leaves out what Windows keeps and what does nothing here' ($offers.Count -eq 0) "$($offers -join '; ')"
# noren-hypr-resize exercises the binding in both focus modes.
$resize = $does['SUPER + RIGHT MOUSE BUTTON']
Check 'Super and the right mouse button are listed for resizing' ($resize -ceq 'Resize window') "listed as '$resize'"
$here = @{ 'SUPER CTRL + R' = 'Clock'; 'SUPER CTRL ALT + R' = 'Clock'; 'SUPER SHIFT CTRL + R' = 'Clock'; 'SUPER CTRL + Z' = 'Magnifier'; 'SUPER CTRL ALT + Z' = 'Magnifier'; 'SUPER CTRL + H' = 'Settings'; 'SUPER CTRL + Delete' = 'Settings'; 'SUPER + SLASH' = 'Settings'; 'SUPER ALT + SLASH' = 'Settings'; 'SUPER CTRL + RETURN' = 'Narrator'; 'SUPER ALT + RETURN' = 'a new tab'; 'SUPER CTRL + S' = 'not on Windows'; 'SUPER CTRL + F' = 'not on Windows'; 'SUPER CTRL + PERIOD' = 'not on Windows' }
$wrong = @($here.Keys | Where-Object { "$($does[$_])" -notlike "*$($here[$_])*" } | ForEach-Object { "$($_): '$($does[$_])', not $($here[$_])" })
Check 'and says what each of the others does on Windows' ($wrong.Count -eq 0) "$($wrong -join '; ')"
Open-Demo 'one' 'SteelBlue'; Open-Demo 'two' 'DarkOrange'; Must 'set-up: two windows are there' ((Until 20 { @(Clients).Count -eq 2 }) -ge 0) (Say)
$went = @(foreach ($n in 1..4) {
  $was = Layout; Chord @(0x5B, 0xA4, 0x4C); $ms = Until 20 { (Layout) -ne $was }; if ($ms -lt 0) { throw "NOT A RESULT: Super+Alt+L changed no layout within 20 s, press $n; $(Say)" }
  $now = Layout; $right = Until 5 { @(Clients | Where-Object { [bool]$_.floating -eq ($now -eq 'floating') }).Count -eq 2 }; Shot "press-$n-$now" | Out-Null
  [pscustomobject]@{ Name = $now; Right = $right -ge 0; Said = "$ms ms: $(Say)" } })
Check 'Super+Alt+L never stops at scrolling' ($went.Name -notcontains 'scrolling') "$($went.Name -join ', ')"
Check 'it goes between floating and tiling' ("$($went.Name)" -eq 'floating dwindle floating dwindle') "$($went.Name -join ', ')"
Check 'and each time both windows are what it says' (@($went | Where-Object { -not $_.Right -or $_.Name -notin 'floating', 'dwindle' }).Count -eq 0) "$($went.Said -join ' | ')"
$before = @(Clients).Count; & C:\t\cmds\omarchy-toggle-screensaver.exe | Out-Null; $ms = Until 15 { @(Clients).Count -gt $before }; Pause 1000 'it has drawn itself, for the picture'; Shot 'screen-saver' | Out-Null
Check 'the screensaver''s command opens Windows'' dialog' ($ms -ge 0) "$ms ms; $(@(Clients | ForEach-Object { "$($_.class) '$($_.title)'" }) -join ', ')"
Check 'and leaves no mark that says it is off' (-not (Test-Path "$state\toggles\screensaver-off")) "$(Get-ChildItem "$state\toggles" -ErrorAction SilentlyContinue)"
