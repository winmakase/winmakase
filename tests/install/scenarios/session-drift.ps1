# Windows are where they were: tiles from one session to the next, and floating ones after each. On 2026-12-24 a floating one was lower by the bar's height each time.
# Somebody who was away from the desk is session-other-user's.
# Must have run: winmakase-session, winmakase-hypr, quickshell
. C:\kit\rig\session-tools.ps1
. C:\t\install\session.ps1
# One that tiles, and writes down each time it is moved or has another size.
function Open-Tile([string]$Name) {
  if (-not (Test-Path C:\probe\tile.exe)) { Add-Type -OutputAssembly C:\probe\tile.exe -OutputType WindowsApplication -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition 'using System; using System.Windows.Forms; class T : Form { static string file; protected override void WndProc(ref Message m) { base.WndProc(ref m); if (m.Msg == 3 || m.Msg == 5) System.IO.File.AppendAllText(file, DateTime.Now.ToString("HH:mm:ss.fff") + " " + Bounds + Environment.NewLine); } static void Main(string[] a) { file = "C:\\probe\\" + a[0] + ".txt"; System.IO.File.WriteAllText(file, ""); Application.Run(new T { Text = a[0], Width = 700, Height = 500 }); } }' }
  $p = Start-Process C:\probe\tile.exe $Name -PassThru; Until 15 { $p.Refresh(); $p.MainWindowHandle -ne 0 } | Out-Null; [pscustomobject]@{ Handle = [long]$p.MainWindowHandle; File = "C:\probe\$Name.txt" }
}
function Moves { ($tiles | ForEach-Object { @([IO.File]::ReadAllLines($_.File)).Count }) -join ' ' }
# One placement can send both WM_MOVE and WM_SIZE. Count changes of bounds, including
# a trip away and back. The baseline is after any adjustment by Windows at the last stop.
function Check-FirstLayout([string]$Before, [int]$Round) {
  $counts = $Before -split ' '
  for ($i = 0; $i -lt $tiles.Count; $i++) {
    $lines = [IO.File]::ReadAllLines($tiles[$i].File)
    $from = [int]$counts[$i]
    $changes = 0
    for ($j = $from; $j -lt $lines.Count; $j++) {
      if ($j -gt 0 -and $lines[$j].Substring(13) -ne $lines[$j-1].Substring(13)) { $changes++ }
    }
    $trace = ($lines | Select-Object -Skip ([Math]::Max(0, $from - 1))) -join ' / '
    $want = if ($Round -eq 1) { 1 } elseif ($lines[-1].Substring(13) -eq $lines[$from-1].Substring(13)) { 0 } else { 1 }
    Check "tile $i goes straight to its place at start $Round" ($from -gt 0 -and $changes -eq $want) "$changes changes, expected $want. $trace"
  }
}
function Tiles { ($tiles | ForEach-Object { $w = [Desk]::Describe([IntPtr]$_.Handle); "$($w.X),$($w.Y) $($w.W)x$($w.H)" }) -join '; ' }
function Told([int]$From) { ([IO.File]::ReadAllLines($tiles[0].File) | Select-Object -Skip $From) -join ' / ' }
function Rects { foreach ($t in $tiles) { $w = [Desk]::Describe([IntPtr]$t.Handle); [pscustomobject]@{ L = $w.X; T = $w.Y; R = $w.X + $w.W; B = $w.Y + $w.H } } }
# All of each within what is free, but for the 7 px at the sides and below that a window has beyond its border, and nobody sees.
function Fits($Rects, $Free) { $all = @($Rects); $all.Count -eq 2 -and @($all | Where-Object { $_.L -lt $Free.L - 7 -or $_.T -lt $Free.T -or $_.R -gt $Free.R + 7 -or $_.B -gt $Free.B + 7 }).Count -eq 0 }
# What was written down later than this, for each of the two.
function Late([string]$End) { foreach ($t in $tiles) { [IO.File]::ReadAllLines($t.File) | Where-Object { [string]::CompareOrdinal($_.Substring(0, 12), $End) -gt 0 } } }
function Places { ($mine | ForEach-Object { $w = [Desk]::Describe([IntPtr]$_); "$($w.X),$($w.Y)" }) -join ' ' }
try {
  Lay-Out; Open-Mine
  # Noren's last act at a stop is to lay the tiles in the room that is left, once. Left to Windows, which has its taskbar back only later, they were pushed one over the other (step4-start-away-1231-185252).
  $tiles = @(Open-Tile 'one') + @(Open-Tile 'two'); $first = ''; $at = Places; $stops = @()
  if ($Loaded) { Start-Load } # only now: what this asks is the start and the stop, and under load setup's perl does not answer within its 20 s (session-drift-1231-151212)
  foreach ($n in 1, 2) {
    $before = Moves; $began = Get-Date -Format 'HH:mm:ss.fff'; Start-It "session $n"; Pause 3000 'a move that comes late counts as well'; if ($n -eq 1) { $seen = @(Late $began); Check 'set-up: what the start moves is seen by the look that is for after the stop' ($seen.Count -gt 0) "$($seen.Count) moves, the first $($seen[0])" }; $up = Places; $tiled = Tiles; Note "start $n" "moved the tiles from $before to $(Moves) times, to $tiled; the first one: $(Told ($before -split ' ')[0])"
    Check-FirstLayout $before $n
    $barHeight = Strip
    if ($first) { Check 'the next session has them in the same tiles' ($tiled -eq $first) "$first, then $tiled" }; $first = $tiled; $moves = Moves
    $lay = @(Rects); $asked = Get-Date -Format 'yyyy-MM-ddTHH:mm:ss.fff'
    $r = Say-To 'stop'; $over = Get-Date; $end = $over.ToString('HH:mm:ss.fff'); Check "stop session $n" ($r.code -eq 0) "exit $($r.code) after $($r.seconds) s"; Pause 3000 'nothing may move after our end'; $late = @(Late $end); $s = [Desk]::Screen(); $after = @(Rects); $now = Places
    $other = @(0..($tiles.Count - 1) | Where-Object { "$($lay[$_])" -ne "$($after[$_])" }).Count; $stops += [pscustomobject]@{ From = $asked; To = $over.ToString('yyyy-MM-ddTHH:mm:ss.fff'); Other = $other }
    Check "after stop $n no window lies behind the taskbar or off the screen" (Fits $after $s[1]) "$(Tiles); free $($s[1].L),$($s[1].T) to $($s[1].R),$($s[1].B)"; Check "nothing moves after stop $n" ($late.Count -eq 0) "ended $($end): $($late -join ' / ')"
    Note "what stop $n did to the first tile" (Told ($moves -split ' ')[0]); Check "every floating window is where it was after session $n" ($now -eq $at) "before $at; during $up; after $now"; Check-Back "after session $n"
    $saved = @((Rec).bars | Where-Object { $_.x -eq 0 -and $_.y -eq 0 -and $_.edges[1] -eq $barHeight })
    Check "stop $n kept the measured bar for the next start" ($barHeight -gt 0 -and $saved.Count -eq 1) "height $barHeight, $($saved.Count) matching records"
  }
  $events = @(Get-ChildItem "$data\home\.local\state\winmakase\logs\hypr-*.log" | Get-Content)
  $starts = @($events -match ' hypr start ')
  $placed = @($events -match ' noren-place ')
  $moved = @($events -match ' noren-moved .* why=monitors\b')
  # By the log's own times: whatever lies outside the two stops was a start's, or came when the stop was over.
  $each = @(foreach ($s in $stops) { @($moved | Where-Object { $t = $_.Substring(0, 23); [string]::CompareOrdinal($t, $s.From) -ge 0 -and [string]::CompareOrdinal($t, $s.To) -le 0 }).Count })
  $outside = $moved.Count - ($each | Measure-Object -Sum).Sum; $wrong = @(0..($stops.Count - 1) | Where-Object { $stops[$_].Other -ne $tiles.Count -or $each[$_] -ne $tiles.Count })
  Check 'each stop lays out every tile once for the taskbar, before it is over, and no start does' ($starts.Count -eq 2 -and $placed.Count -gt 0 -and $stops.Count -eq 2 -and $wrong.Count -eq 0 -and $outside -eq 0) "$($starts.Count) starts, $($placed.Count) placement batches; by stop, laid out $($each -join ' and '), elsewhere than before $(@($stops | ForEach-Object Other) -join ' and '), of $($tiles.Count); $outside outside the stops"
} finally {
  # The rig reads the sum of each program that ran, at the lowest rank. Under load it had not come to the shell's before the clean-up took the file away (session-drift-1231-161614).
  if ($rigLoad) { Stop-Load; if ($rigSees) { [void][Started]::Settle(30000) } }
  Clean-Up
}
