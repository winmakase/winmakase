# A game that is played while our session comes and goes, for port-game and port-game-hide. It is a stand-in (Game.cs) that goes small when it loses the front and when the space for windows
# on its monitor changes, and writes down each thing that happens to it, into game-<round>.txt.
. C:\kit\rig\session-tools.ps1
. C:\t\install\session.ps1
. C:\t\install\monitors.ps1
$alt = 0xA4; $tab = 0x09
# Takes so much of the screen's top from Windows' work area, and has everybody told.
Add-Type 'using System; using System.Runtime.InteropServices; public static class Space { [StructLayout(LayoutKind.Sequential)] struct R { public int L, T, Rt, B; } [DllImport("user32")] static extern bool SystemParametersInfoW(uint a, uint b, ref R r, uint f); public static void Take(int top) { var r = new R(); SystemParametersInfoW(0x30, 0, ref r, 0); r.T = top; SystemParametersInfoW(0x2f, 0, ref r, 2); }
  [DllImport("user32")] static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int hh, uint f); public static void Put(long h, int x, int y) { SetWindowPos(new IntPtr(h), IntPtr.Zero, x, y, 0, 0, 0x15); } }'
# Read anew each time: of a file that a program holds open, Windows' own list tells the length late or never, which the rig's Still goes by.
function Told([int]$Since = 0) {
  if (-not (Test-Path $told)) { return @() }; $r = New-Object IO.StreamReader (New-Object IO.FileStream $told, 'Open', 'Read', 'ReadWrite, Delete')
  try { @($r.ReadToEnd() -split "\r?\n" | Where-Object { $_ } | Select-Object -Skip $Since) } finally { $r.Dispose() }
}
function Of([string]$What, [int]$Since) { @(Told $Since | Where-Object { $_ -match $What }) }
function In-Front { (Front).Class -eq 'GameStandIn' }
# On which part of the screen it is played, and which changes of the space for windows it minds.
function Play([int]$X, [int]$W, [string]$Minds) {
  $script:told = "$Out\game-$round.txt"; $script:game = Start-Process C:\game\game.exe "$told $X 0 $W $(Height) $Minds" -PassThru; $script:gx = $X; $script:gw = $W; $script:full = "$($W)x$(Height) at $X,0"
  if ((Until 3 { In-Front }) -lt 0) { Click ($X + 200) 500; $null = Until 3 { In-Front } }
}
# Whether the game is in front and as big as it was.
function Playing { $f = Front; $f.Class -eq 'GameStandIn' -and "$($f.W)x$($f.H) at $($f.X),$($f.Y)" -eq $full }
# What of ours can be seen on a part of the screen, in front of the game or behind it.
function Ours-On([int]$X, [int]$W, [int]$Y = 0, [int]$H = (Height)) {
  $ids = @(Ours | ForEach-Object Id)
  @([Desk]::Visible() | Where-Object { [int]$_.Process -in $ids -and $_.W -gt 1 -and $_.H -gt 1 -and $_.X -lt $X + $W -and $_.X + $_.W -gt $X -and $_.Y -lt $Y + $H -and $_.Y + $_.H -gt $Y -and -not [Rough]::Cloaked($_.Handle) } | ForEach-Object { "$($_.Class) $($_.W)x$($_.H) at $($_.X),$($_.Y)" })
}
function Bar-And-Wallpaper([int]$X, [int]$W, [int]$Y = 0, [int]$H = (Height)) { $o = Ours-On $X $W $Y $H; [bool]($o -match '^Qt\S* \d+x26 ') -and [bool]($o -match "^Qt\S* \d+x$H at $X,$Y") }
function Judge([string]$When, [int]$Since) {
  $lost = Of ' LOST ' $Since; Check "the game never loses the front $When" ($lost.Count -eq 0) "$($lost.Count) times: $((Told $Since | Select-Object -First 16) -join ' | ')"
  # Where three strips are one screen to Windows, it moves every window down by itself when a bar takes room at the top.
  $strip = $gw -lt (Width); $moved = Of $(if ($strip) { ' WENT SMALL' } else { ' (WENT SMALL|WAS PUT)' }) $Since
  Check "it is not made small$(if (-not $strip) { ' and not moved' }) $When" ($moved.Count -eq 0 -and $(if ($strip) { In-Front } else { Playing })) "$($moved -join ' | '); in front: $(Say-Front (Front)), $((Front).W)x$((Front).H)"
  Note "the game's mouse, monitors and settings $When" "mouse let out $((Of ' THE MOUSE ' $Since).Count) times, monitors changed $((Of ' monitors changed' $Since).Count); $((Of ' (space for windows|another setting|WAS PUT)' $Since) -join ' | ')" | Out-Host
}
# What the window manager writes down as it goes.
function Noren { @(Get-ChildItem "$data\home\.local\state\winmakase\logs\hypr-*.log" -ErrorAction SilentlyContinue | Sort-Object CreationTime | Get-Content) }
function Game-Win { @([Desk]::Visible() | Where-Object { $_.Process -eq $game.Id })[0] }
# What of ours lies over the game, from the top down to it. What lies behind it nobody sees, and it stays there for when the game ends. While the game is small, nothing lies over it.
function Over-It {
  $ids = @(Ours | ForEach-Object Id); $over = @()
  foreach ($w in [Desk]::Visible()) {
    if ($w.Process -eq $game.Id) { if ($w.W -gt 1) { return $over } else { return } }
    if ([int]$w.Process -in $ids -and $w.W -gt 1 -and $w.H -gt 1 -and $w.X -lt $gx + $gw -and $w.X + $w.W -gt $gx -and -not [Rough]::Cloaked($w.Handle)) { $over += "$($w.Class) $($w.W)x$($w.H) at $($w.X),$($w.Y)" }
  }
}
# Our session comes while the game is played. Judged is every moment until 10 s after it runs: on lane1 the last of ours came after 6 s. Omarchy's start picture (BackgroundIntro.qml) stays until the desktop is ready, however long that takes: until
# kit thirteen it lay over the game for 5.6 s on a slow PC (step4-game-1226-141818), and the bar for 0.07 s (-151252).
function Come([string]$When) {
  $mark = (Told).Count; $was = @(Noren).Count; $seen = [ordered]@{}; $at = @{ up = -1 }; $clock = [Diagnostics.Stopwatch]::StartNew(); $null = In-Background 'start'
  $null = Until 100 { foreach ($o in Over-It) { $now = $clock.ElapsedMilliseconds; if (-not $seen[$o]) { $seen[$o] = @($now, $now) } else { $seen[$o][1] = $now } }; if ($at.up -lt 0 -and (Phase) -eq 'running') { $at.up = $clock.ElapsedMilliseconds }; $at.up -ge 0 -and $clock.ElapsedMilliseconds -gt $at.up + 10000 }
  Shot "playing-$round"; Must "set-up: the session runs $When" ((Phase) -eq 'running') "after $($at.up) ms, $(Phase)"; Judge "as we start, $When" $mark
  Check "nothing of ours lies over the game at any moment $When" ($seen.Count -eq 0) (($seen.Keys | ForEach-Object { "$_ from $($seen[$_][0]) to $($seen[$_][1]) ms" }) -join ' | ')
  $new = @(Noren | Select-Object -Skip $was); $left = @($new -match 'what=left-to-program .*class=game '); $asks = @($new -match ' noren-focus '); $fronts = @($new -match ' noren-front .*class=(game|GameStandIn) ')
  if (-not $new) { Must 'the window manager recorded this start' $false 'hypr timing log off or missing, expected profile = true in session.toml' }
  Check "the window manager leaves the game its monitor $When" ($left.Count -eq 1) "$($left.Count) times: $($left -join ' | ')"
  Check "and asks for the keyboard for nobody $When" ($asks.Count -eq 0 -and $fronts.Count -eq 0) "asked $($asks.Count) times, the game came to the front $($fronts.Count) times: $((@($asks) + $fronts) -join ' | ')"
}
# Away from the game with Alt+Tab and back again, as a person does.
function There-And-Back {
  $mark = (Told).Count; Chord $alt, $tab; $away = Until 5 { -not (In-Front) }; $null = Until 5 { (Of ' WENT SMALL' $mark).Count }; Pause 1000 'he looks at something'; Chord $alt, $tab; $back = Until 5 { Playing }
  [pscustomobject]@{ Away = $away; Back = $back; Lost = (Of ' LOST ' $mark).Count; Said = "away after $away ms, back after $back ms: $((Told $mark) -join ' | ')" }
}
# A window of somebody's whose size nobody can change, as a game's launcher has.
function Open-Other { $script:other = Start-Process charmap.exe -PassThru; $null = Until 15 { $other.Refresh(); $other.MainWindowHandle -ne 0 }; $script:under = [long]$other.MainWindowHandle }
function Under { $w = [Desk]::Describe([IntPtr]$under); "$($w.W)x$($w.H) at $($w.X),$($w.Y)" }
function Down { @([Desk]::Held()) -join ' ' }
function Lay-Game([string]$Taskbar) {
  New-Item -ItemType Directory -Force C:\game | Out-Null; & C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe /nologo /target:winexe /out:C:\game\game.exe C:\t\port\Game.cs | Out-Host
  Lay-Out; Add-Content "$data\config.toml" '', '[keys]', 'alt_tab = "windows"' # as in the try for his game
  $r = Say-To "taskbar $Taskbar"; Must "set-up: Windows' taskbar: $Taskbar" ($r.code -eq 0) $r.said.Trim(); Open-Other
}
# The game on the main monitor, which is the only one but on vm2. First, without us, both that it minds are done to it, so that its lines and the way back are known to work.
function One-Monitor {
  $script:round = 1; Play 0 (Width) own; Must 'set-up: the game is in front' (Playing) ((Told) -join ' | '); $t = There-And-Back
  Must 'set-up: without us Alt+Tab goes away from the game and back, and it writes down that it lost the front' ($t.Away -ge 0 -and $t.Back -ge 0 -and $t.Lost -eq 1) $t.Said
  $mark = (Told).Count; [Space]::Take(40); $small = Until 5 { (Of ' WENT SMALL' $mark).Count -and -not (In-Front) }; [Space]::Take(0); Pause 500 'it is told of the way back too'; Chord $alt, $tab; $ms = Until 5 { Playing }
  Must 'set-up: it goes small when the space on its monitor changes, and Alt+Tab brings it back' ($small -ge 0 -and $ms -ge 0) ((Told $mark) -join ' | ')
  Add-Type -AssemblyName System.Windows.Forms; $beside = @([Windows.Forms.Screen]::AllScreens | Where-Object { -not $_.Primary } | ForEach-Object Bounds); Come "with $(1 + $beside.Count) real monitor(s)"
  foreach ($b in $beside) { Check 'the monitor beside it has its bar and its wallpaper meanwhile' (Bar-And-Wallpaper $b.X $b.Width $b.Y $b.Height) "$b : $((Ours-On $b.X $b.Width $b.Y $b.Height) -join ' | ')" }
  $t = There-And-Back; Shot 'back'; Check 'Alt+Tab goes away from the game and comes back to it' ($t.Away -ge 0 -and $t.Back -ge 0) $t.Said
  # Win+Ctrl+Right, Omarchy's "Move grouped window focus right": without a group of windows it does nothing.
  $was = @(Noren).Count; $before = Down; Chord 0x5B, 0xA2, 0x27; $ms = Until 5 { @(Noren | Select-Object -Skip $was) -match ' hypr chord name=' }; Pause 500 'all of it is over'
  Check 'a chord of ours is heard beside the game, and leaves no key down' ($ms -ge 0 -and -not (Down) -and (Playing)) "heard after $ms ms, down: $(Down), and before it: $before"
  Stop-Process -Id $game.Id -Force; $ms = Until 20 { Bar-And-Wallpaper 0 (Width) }; Shot 'over'; Check 'when the game ends, its monitor has our bar and our wallpaper' ($ms -ge 0) "after $ms ms: $((Ours-On 0 (Width)) -join ' | '); $(@(Noren) -match 'what=comes-from-program ' -join ' | ')"
  $null = Say-To 'stop'; Must 'set-up: the session is over' ((Until 60 { (Phase) -eq 'stopped' }) -ge 0) (Phase)
}
# The game on the middle one of three, which are strips of the one screen. They have one space for windows in common, so here it minds only the front.
function Three-Monitors {
  $script:round = 3; Use-Screens "2 DEL40A3 Panel_0001 0 0 640 $(Height)", "1 GSM7714 Panel_00002+ 640 0 640 $(Height)", "3 GSM5B09 Panel_03 1280 0 $((Width) - 1280) $(Height)"
  # As on a PC that has had these three from the first. What the round before has written down gives the numbers from 1 on to a monitor that is not there now, and with that the window on the middle one has nowhere to go to.
  $numbers = "$data\home\.local\state\omarchy\monitors"; $had = Test-Path "$numbers\workspaces"; Remove-Item $numbers -Recurse -Force -ErrorAction SilentlyContinue; Must 'set-up: the numbers of the monitor before are forgotten' ($had -and -not (Test-Path $numbers)) $numbers
  Stop-Process -Id $other.Id -Force; Open-Other; [Space]::Put($under, 720, 300); $was = Under
  Play 640 640 none; Must 'set-up: the game is in front, on the middle one of three' (Playing) ((Told) -join ' | '); Come 'with three monitors'
  Must 'the other two have their bar and their wallpaper meanwhile' ((Bar-And-Wallpaper 0 600) -and (Bar-And-Wallpaper 1280 600)) "left: $((Ours-On 0 600) -join ' | ') ; right: $((Ours-On 1280 600) -join ' | ')"
  if (-not (In-Front)) { Stop-Process -Id $game.Id -Force -ErrorAction SilentlyContinue; $script:round = '3-again'; Play 640 640 none }
  $mark = (Told).Count; Chord 0xA2, 0x20, 0x1B; $ms = Until 60 { (Phase) -eq 'stopped' }; Check 'left Ctrl+Space+Escape ends it all beside the game' ($ms -ge 0) "$(Phase) after $ms ms"; Pause 2000 'what comes late, comes by then'; Judge 'as we go, with three monitors' $mark; Shot 'gone'
  # Its monitor comes back to us when it ends, with what lay under it.
  $null = In-Background 'start'; Must 'set-up: the session runs beside the game again' ((Until 100 { (Phase) -eq 'running' }) -ge 0) (Phase); $null = Until 20 { Bar-And-Wallpaper 1280 600 }; $covered = Under
  Stop-Process -Id $game.Id -Force; $ms = Until 20 { Bar-And-Wallpaper 640 640 }; Pause 2000 'what comes late, comes by then'; Shot 'over-3'
  Check 'when the game ends, its monitor has our bar, and a window that lay under it has not moved' ($ms -ge 0 -and (Under) -eq $was) "bar after $ms ms; $(Under), was $was before we came and $covered beside the game; numbers: $((Get-Content "$numbers\workspaces" -ErrorAction SilentlyContinue) -join ' | ')"
  $null = Say-To 'stop'; $ms = Until 60 { (Phase) -eq 'stopped' }; Pause 1000 'the windows go back to their places'; Check 'nor has it when our session has ended, and no key is down' ($ms -ge 0 -and (Under) -eq $was -and -not (Down)) "$(Under), was $was; down: $(Down)"
}
function End-Game {
  # What the window manager and the shell did, with the time, beside the game's lines.
  Copy-Item "$data\home\.local\state\winmakase\logs" "$Out\profile" -Recurse -ErrorAction SilentlyContinue
  Get-Process game -ErrorAction SilentlyContinue | Stop-Process -Force; Remove-Item C:\screens\screens.txt -ErrorAction SilentlyContinue; Clean-Up
}
