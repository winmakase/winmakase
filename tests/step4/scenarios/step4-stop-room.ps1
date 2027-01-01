# Two tiles above one another, of unequal height, beside a third. Our session ends and starts five times, as with five updates, then once while Explorer stands still, and once with a taskbar that hides by itself.
# In the kit of 31 December 2026 (3d04fc68) Noren ended before Windows had its taskbar back. Windows then pushed up each window that hung under it, the lower tile over the upper one, and where a monitor had come or gone the next start took that for
# the halves the user had chosen (step4-start-away-1231-185252). Since then Noren lays the tiles out in the room that will be left, as its last act, and waits for nobody.
# Red means: after a stop a tile lay under the taskbar or over another tile, or somebody moved it once more after us, or after a start a tile was not where it had been, to the pixel.
# Must have run: winmakase-session, winmakase-hypr, quickshell
# Takes long: a real install, and the session starts eight times
. C:\kit\rig\session-tools.ps1
. C:\t\install\session.ps1
. C:\t\step4\tiles.ps1
Add-Type -TypeDefinition 'using System; using System.Runtime.InteropServices; public static class Bar { [StructLayout(LayoutKind.Sequential)] struct Data { public int Size; public IntPtr Window; public uint Message, Edge; public int L, T, R, B; public IntPtr Word; } [DllImport("shell32")] static extern IntPtr SHAppBarMessage(uint what, ref Data data); public static void Hides(bool on) { var d = new Data(); d.Size = Marshal.SizeOf(d); d.Word = new IntPtr(on ? 1 : 2); SHAppBarMessage(10, ref d); } }'
$names = 'one', 'two', 'three'; $seconds = @()
function Rect-Of([string]$Name) { [Desk]::Describe([IntPtr]$tiles[$Name].Handle) }
function Lie { @($names | ForEach-Object { $r = Rect-Of $_; "$_ $($r.W)x$($r.H) at $($r.X),$($r.Y)" }) -join '; ' }
function Lie-At-Rest { $s = @{ last = ''; since = [Diagnostics.Stopwatch]::StartNew() }; $null = Until 20 { $now = "$(Lie); edges $(Edges)"; if ($now -ne $s.last) { $s.last = $now; $s.since.Restart() }; $s.since.ElapsedMilliseconds -ge 2000 }; $s.last }
function Round([string]$Which, [switch]$Hung) {
  $marks = Marks
  if ($Hung) { $did = [Outside]::HangFor((Taskbar-Of), 2500); Must "set-up: Explorer stands still, $Which" ($did -eq 0) "status $did" }
  $r = Say-To 'stop'; $script:seconds += "$Which $($r.seconds) s"; Must "set-up: it is over, $Which" ((Until 60 { (Phase) -eq 'stopped' }) -ge 0) "exit $($r.code) after $($r.seconds) s"
  Must "set-up: Windows' own room is back, $Which" ((Until 20 { (Edges) -eq $edges }) -ge 0) "$(Edges), and it was $edges"
  $lie = Lie-At-Rest; $moved = Moved $marks; Shot "stopped, $Which"
  $two = Rect-Of 'two'; $three = Rect-Of 'three'; $over = $two.Y + $two.H - $three.Y; $bottom = [Desk]::Screen()[1].B
  Check "no tile lies over another once it is over, $Which" ($over -le 0) "two and three $over points into one another; $lie"
  $under = @($names | Where-Object { $t = Rect-Of $_; $t.Y + $t.H -gt $bottom }); Check "no tile lies under the taskbar once it is over, $Which" (-not $under) "the room ends at $bottom; under it: $under; $lie"
  $twice = @($names | Where-Object { $n = $_; @($moved | Where-Object { $_ -like "$($n): *" }).Count -gt 1 }); Check "nobody moves a tile once more after us, $Which" (-not $twice) "$($moved -join ' | ')"
  Start-It $Which; $ms = Until 20 { (State $names) -eq $was }; $now = At-Rest-State $names; Check "each tile is where it was, to the pixel, $Which" ($now -eq $was) "after $ms ms: $now, and it was $was"
}
try {
  Lay-Out; $edges = Edges; Start-It 'for the first time'
  foreach ($n in $names) { $null = Open-Tile $n '00B48246'; Must "set-up: '$n' is a tile" ((Until 10 { Is-Tile $n }) -ge 0) (State $n); $null = At-Rest-State @($tiles.Keys) }
  [Desk]::Request($hyprPipe, "dispatch hl.dsp.window.resize({ window = 'address:0x$('{0:x}' -f $tiles['two'].Handle)', x = 0, y = -137, relative = true })") | Out-Null
  $uneven = { $a = Rect-Of 'two'; $b = Rect-Of 'three'; $a.X -eq $b.X -and $b.Y -gt $a.Y -and $b.H - $a.H -gt 100 }; $ms = Until 10 $uneven; $was = At-Rest-State $names
  Must 'set-up: two and three lie above one another and are not alike' ($ms -ge 0) $was
  foreach ($i in 1..5) { Round "time $i" }
  Round 'Explorer stands still' -Hung

  $null = Say-To 'stop'; Must 'set-up: it is over, before the taskbar hides by itself' ((Until 60 { (Phase) -eq 'stopped' }) -ge 0) (Phase)
  $shown = $edges; [Bar]::Hides($true); $ms = Until 15 { (Edges) -ne $shown }; $edges = Edges; Must 'set-up: the taskbar hides by itself' ($ms -ge 0) "$edges, and it was $shown"
  Start-It 'with a taskbar that hides by itself'; $null = Until 20 { (State $names) -eq $was }; $now = At-Rest-State $names; Check 'each tile is where it was with a taskbar that hides by itself' ($now -eq $was) "$now, and it was $was"
  Round 'the taskbar hides by itself'
  Note 'how long a stop took' ($seconds -join ', ')
} finally {
  $null = Say-To 'stop'; if ([Outside]::Taskbar() -band 1) { [Bar]::Hides($false) }
  foreach ($n in @($tiles.Keys)) { Close-Tile $n }; Copy-Item "$data\home\.local\state\winmakase\logs" "$Out\profile" -Recurse -ErrorAction SilentlyContinue; Clean-Up
}
