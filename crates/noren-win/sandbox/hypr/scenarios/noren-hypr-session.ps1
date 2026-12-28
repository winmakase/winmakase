# Noren in a whole session, where it sees every window there is: which it takes for tiles, that it can start after the shell, and
# what it costs when nothing happens.
. C:\t\tiler\behind.ps1
. C:\t\hypr\tools.ps1; . $asNoren
function Titles { (@(Hyprctl clients | ForEach-Object { $_ } | ForEach-Object { if ($_.title) { $_.title } else { "($($_.class))" } }) | Sort-Object) -join ' ' }
# What the user sees in the middle of a window.
function Shows([string]$Title, [int[]]$Colour) { $p = Place $Title; $c = [Desk]::Pixel($p.X + $p.W / 2, $p.Y + $p.H - 60); [math]::Abs($c[0] - $Colour[0]) + [math]::Abs($c[1] - $Colour[1]) + [math]::Abs($c[2] - $Colour[2]) -lt 12 }
# The style bits of the shell's own windows, which are all that Noren goes by.
Add-Type 'using System; using System.Runtime.InteropServices; public static class Bits { [DllImport("user32", EntryPoint = "GetWindowLongPtrW")] static extern IntPtr Get(IntPtr h, int i); [DllImport("user32")] public static extern bool ShowWindow(IntPtr h, int c); public static string Of(long h) { return string.Format("style {0:x8} ex {1:x8}", Get((IntPtr)h, -16).ToInt64() & 0xFFFFFFFF, Get((IntPtr)h, -20).ToInt64() & 0xFFFFFFFF); } }'
function Shell-Windows { (@([Desk]::Visible() | Where-Object { $_.Class -like 'Qt6*' } | ForEach-Object { "$($_.W)x$($_.H) at $($_.X),$($_.Y) $([Bits]::Of([long]$_.Handle))" })) -join '; ' }
$blue = 70, 130, 180; $orange = 255, 140, 0; $green = 46, 139, 87
$env:WINMAKASE_PROFILE = '1'; Start-Hypr; Limit 'shell answers' (Start-Shell) 30000
Check 'nothing of the shell or of Explorer is a tile' (-not (Titles)) (Titles)
Note 'the shell' (Shell-Windows)
Press 'Caps+Space'; $ms = Until 10 { (Foreground) -eq 'quickshell' }; Start-Sleep 1; Note 'the shell with its menu open' (Shell-Windows); Shot 'menu'
Check 'the menu has the keyboard and is no tile' ($ms -ge 0 -and -not (Titles)) "in front: $(Foreground); $(Titles)"; Keys '{ESC}'; Until 5 { (Foreground) -ne 'quickshell' } | Out-Null
Open-Demo 'one' 'SteelBlue'; Open-Demo 'two' 'DarkOrange'; Start-Sleep 1
Check 'the windows are over the wallpaper' ((Shows 'one' $blue) -and (Shows 'two' $orange)) (Titles)
$at = Active; $n = [Desk]::Visible().Count; Keys '^{ESC}'; Start-Sleep 2; Shot 'start'; $f = Foreground; Check 'Start is not a tile, and has the keyboard' ((Titles) -eq 'one two' -and $f -notin 'one', 'two') "in front: $f; $(Titles)"
Keys '{ESC}'; $ms = Until 3 { (Foreground) -eq $at }; Check 'and gives it back' ($ms -ge 0) "in front: $(Foreground)"
Start-Process explorer.exe 'C:\Windows\Web'; $ms = Until 15 { (Titles) -match 'Web' }; Start-Sleep 1; Shot 'folder'; Check 'a folder is a tile' ($ms -ge 0) (Titles)
$folder = @(Hyprctl clients | ForEach-Object { $_ } | Where-Object { $_.title -match 'Web' })[0]; if ($folder) { [Desk]::Request($hyprPipe, "dispatch closewindow address:$($folder.address)") | Out-Null }; $ms = Until 5 { (Titles) -eq 'one two' }; Check 'and closes when asked' ($ms -ge 0) (Titles)
Add-Type 'using System; using System.Runtime.InteropServices; public static class Top { [DllImport("user32")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int w, int hh, uint f); }'
Press 'Caps+Shift+2'; Until 3 { (Workspace) -eq 2 } | Out-Null; $moved = Active; Press 'Caps+1'; Until 3 { (Workspace) -eq 1 } | Out-Null; $stays = Active; Start-Sleep -Milliseconds 300
Check 'a window on another workspace is out of sight' ((Hidden $moved) -and -not (Hidden $stays)) "$moved $(Hidden $moved), $stays $(Hidden $stays)"
$h = [IntPtr](Place $stays).Handle; [Top]::SetWindowPos($h, [IntPtr](-1), 0, 0, 0, 0, 0x13) | Out-Null; $ms = Until 3 { (Client $stays).pinned }; Check 'one that is always on top is pinned' ($ms -ge 80) "after $ms ms"
Press 'Caps+2'; Start-Sleep -Milliseconds 500; Check 'and shows on every workspace' (-not (Hidden $stays) -and -not (Hidden $moved)) "$stays $(Hidden $stays), $moved $(Hidden $moved)"
$said = [Desk]::Request($hyprPipe, "dispatch movetoworkspace 4,address:$((Client $stays).address)"); Note 'asked to move the pinned one' $said
[Top]::SetWindowPos($h, [IntPtr](-2), 0, 0, 0, 0, 0x13) | Out-Null; Until 3 { -not (Client $stays).pinned } | Out-Null; Press 'Caps+1'; Start-Sleep 1

# The stand-in ends, and what was hidden is on screen. It starts again under a shell whose wallpaper is there already.
function On { ('one', 'two' | ForEach-Object { "$_ on $((Client $_).workspace.name)" }) -join ', ' }; $was = On
Get-Process winmakase-hypr | Stop-Process -Force; $ms = Until 3 { -not (Hidden 'one') -and -not (Hidden 'two') }; Check 'killed, it hides nothing' ($ms -ge 0) "$ms ms"
Start-Sleep 1; Start-Hypr; Until 5 { (Titles) -eq 'one two' } | Out-Null; Start-Sleep 2; $now = On; Check 'started after the shell, each window is on the workspace it had' ($now -eq $was) "$was, then $now"
foreach ($t in 'one', 'two') { Hypr-Do "hl.dsp.window.move({ workspace = '1', follow = false, window = 'address:$((Client $t).address)' })" }; Hypr-Do 'hl.dsp.focus({ workspace = 1 })'; Until 5 { -not (Hidden 'one') -and -not (Hidden 'two') } | Out-Null; Start-Sleep 1; Shot 'after-the-shell'
Check 'and they are over its wallpaper' ((Titles) -eq 'one two' -and (Shows 'one' $blue) -and (Shows 'two' $orange)) (Titles)
$stack = @([Desk]::Visible() | Where-Object { $_.W -ge (Width) -and $_.H -ge 500 -and -not $_.Topmost } | ForEach-Object { $_.Class }); Check 'and the wallpaper is under the backdrop' ($stack.Count -ge 2 -and $stack[0] -eq 'noren-backdrop') ($stack -join ', ')
Press 'Caps+3'; Start-Sleep 1; $c = [Desk]::Pixel((Width) / 2, (Height) / 2); Check 'an empty workspace hides them' ((Hidden 'one') -and (Hidden 'two') -and $c[0] -eq 36 -and $c[1] -eq 40 -and $c[2] -eq 59) "$($c -join ',')"; Shot 'empty'
Press 'Caps+1'; Start-Sleep 1

# Nothing happens.
function Placed { @(Get-ChildItem C:\t\home\.local\state\winmakase\logs\hypr-*.log | Get-Content | Where-Object { $_ -match ' noren-place ' }).Count }
$placed = Placed; $p = Get-Process winmakase-hypr; $p.Refresh(); $from = $p.TotalProcessorTime.TotalMilliseconds; Start-Sleep 20; $p.Refresh(); $still = $p.TotalProcessorTime.TotalMilliseconds - $from; $more = (Placed) - $placed
Check 'it does nothing while nothing happens' ($still -le 50) "$still ms of processor time in 20 s"
Check 'and asks nothing of any window' ($placed -gt 0 -and $more -eq 0) "$more times in those 20 s, $placed times before"
$from = $p.TotalProcessorTime.TotalMilliseconds; $w = [Diagnostics.Stopwatch]::StartNew(); $n = 0; while ($w.ElapsedMilliseconds -lt 5000) { [Desk]::mouse_event(1, $(if ($n % 2) { 3 } else { -3 }), 0, 0, [UIntPtr]::Zero); $n++; Start-Sleep -Milliseconds 1 }; $p.Refresh()
Note 'a mouse that never rests' "$n movements in 5 s cost $($p.TotalProcessorTime.TotalMilliseconds - $from) ms of processor time"
Note 'memory' "$([int]($p.PrivateMemorySize64 / 1MB)) MB, handles $($p.HandleCount)"

# One that is minimised when Noren first sees it. Windows says 160 by 28 of such a window.
$was = Place 'one'; $h = [IntPtr]$was.Handle; Get-Process winmakase-hypr | Stop-Process -Force; Start-Sleep 1; [Bits]::ShowWindow($h, 6) | Out-Null; Start-Sleep 1; Start-Hypr; Until 10 { [bool](Client 'two') } | Out-Null; Start-Sleep 2
$c = Client 'one'; Note 'minimised before Noren came: it was' "$($was.W)x$($was.H) at $($was.X),$($was.Y)"; Note 'minimised before Noren came: it is told of as' $(if ($c) { "$($c.size -join 'x') at $($c.at -join ',') on $($c.workspace.name), hidden $($c.hidden)" } else { 'not listed' })
Check 'a minimised one is not told of with its minimised size' (-not $c -or $c.size[0] -gt 300) "$(if ($c) { $c.size -join 'x' })"
[Bits]::ShowWindow($h, 9) | Out-Null; Start-Sleep 1; $p = Place 'one'; Note 'and once it is up' "$($p.W)x$($p.H) at $($p.X),$($p.Y)"
Copy-Item C:\t\run\hypr\rig\hyprland.log $Out; Close-Demos
