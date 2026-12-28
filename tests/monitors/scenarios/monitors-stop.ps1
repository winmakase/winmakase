# How often a stop right after a KVM switch there and back leaves Windows' own taskbar otherwise than it was. Seen once with real monitors (27 December 2026, 08:36): they were gone for 0.6 s, the stop came 2 s later, our log said "as it was",
# and from then on the taskbar hid by itself and Explorer gave no bar any room, until Explorer was started anew.
# Not in the gate, as it asks how often and not whether: 25 sessions, each ended 0.5 to 8 s after the monitors are back.
# Red means: after a stop the taskbar hides by itself, a monitor has another room than before our first start, or a maximised window of somebody's isn't as large as then.
# Must have run: winmakase-session, winmakase-hypr, quickshell
# Takes long: a real install, and 25 sessions
. C:\kit\rig\session-tools.ps1
. C:\t\install\session.ps1
. C:\t\install\monitors.ps1
. C:\t\step4\tiles.ps1
. C:\t\monitors\Monitors.ps1
Add-Type -TypeDefinition 'using System; using System.Runtime.InteropServices; public static class Shelf { [StructLayout(LayoutKind.Sequential)] struct D { public int Size; public IntPtr Window; public uint Message, Edge; public int L, T, R, B; public IntPtr Param; } [DllImport("shell32")] static extern IntPtr SHAppBarMessage(uint m, ref D d); public static void Set(long state) { var d = new D(); d.Size = Marshal.SizeOf(typeof(D)); d.Param = new IntPtr(state); SHAppBarMessage(10, ref d); } }'
$after = 500, 1000, 2000, 4000, 8000; $rounds = 5; $found = @(); $clock = [Diagnostics.Stopwatch]::StartNew(); $minutes = 11 # what is not done by then is not counted
function Desk-Is { "taskbar $([Outside]::Taskbar()); $([Mon]::Rooms())" }
# How large a window of somebody's gets that is maximised, which is what a person sees of all this.
function Largest { $h = [IntPtr]$tiles['plain'].Handle; $null = [Mon]::ShowWindow($h, 3); $size = At-Rest { ([Mon]::Lies($h) -split ' at ')[0] } 300 5; $null = [Mon]::ShowWindow($h, 9); $size }
function With-Room { @([Mon]::Rooms() -split ' ; ' | Where-Object { [int]($_ -split ' ')[2] -gt 0 }).Count }
try {
  Monitors-Make; Monitors-Desk 1920 1080; $desk = [Mon]::Now(); $bar = [Outside]::Taskbar(); $was = At-Rest { Desk-Is } 2000 20
  Must 'set-up: the taskbar is always there, and has its room on each of the three' (-not ($bar -band 1) -and @([Mon]::Rooms() -split ' ; ' | Where-Object { $_ -match ' 0 0 0 [1-9]\d*$' }).Count -eq 3) $was
  $null = Open-Tile 'plain' '00B48246'; $large = Largest
  # The judge has to see it when it is so. Here the test does it.
  [Shelf]::Set(1); $ms = Until 10 { (Desk-Is) -ne $was }; $seen = Desk-Is; $size = Largest; [Shelf]::Set($bar); $back = Until 10 { (Desk-Is) -eq $was }
  Must 'set-up: a taskbar that hides by itself is seen, and that it does so no more' ($ms -ge 0 -and $seen -match '^taskbar 1;' -and $size -ne $large -and $back -ge 0 -and (Largest) -eq $large) "$seen, a maximised window $size; it was $was, $large"
  Lay-Out

  :all foreach ($round in 1..$rounds) { foreach ($n in $after) {
    if ($clock.Elapsed.TotalMinutes -gt $minutes) { Note 'the time is over' "after $($found.Count) stops"; break all }
    $lines = @(Lines $log).Count; $s = Say-To 'start'; $ms = Until 30 { @(Bars).Count -eq 3 -and (With-Room) -eq 3 }; Must 'set-up: a session, with a bar and its room on each of the three' ($s.code -eq 0 -and $ms -ge 0) "exit $($s.code); $(@(Bars).Count) bars; $([Mon]::Rooms())"
    Pause 1500 'a person changes over from a session that stands, and not from one that is still coming up'
    $null = Monitors-Set 0; $left = Until 10 { [Mon]::Now() -notmatch 'RIG' }; $gone = [Diagnostics.Stopwatch]::StartNew(); Pause 600 'as long as they were gone with the real ones'; $null = Monitors-Set 7; $came = Until 20 { [Mon]::Now() -eq $desk }; [Desk]::OwnChange(); $gone.Stop(); $since = [Diagnostics.Stopwatch]::StartNew()
    Must 'set-up: they went, and came back as they were' ($left -ge 0 -and $came -ge 0) ([Mon]::Now())
    Pause ([math]::Max(1, $n - $since.ElapsedMilliseconds)) 'the stop after this long is what is asked'; $asked = $since.ElapsedMilliseconds; $s = Say-To 'stop'; $at = Desk-Is
    $over = Until 20 { (Phase) -eq 'stopped' -and -not @(Ours).Count }; $null = Until 5 { (Desk-Is) -eq $was }; Pause 3000 'Explorer may still change it after our last word'; $now = Desk-Is; $size = Largest
    $said = (@(Lines $log $lines) -match 'looked at, as it was asked to stop' | Select-Object -Last 1) -replace '^.*?(taskbar .*?)(; of \d+ windows.*)?$', '$1'; $trouble = @((Rec).trouble | Where-Object { $_ }) -join ' | '
    $wrong = @(if ($now -ne $was) { "it is $now" }; if ($size -ne $large) { "a maximised window is $size and was $large" }; if ($over -lt 0) { "it is not over: $(Phase), $(Ids (Ours))" })
    $found += [pscustomobject]@{ n = $n; wrong = $wrong -join ', ' }
    Note "stop $($found.Count), $n ms after they are back" "$(if ($wrong) { "WRONG: $($wrong -join ', ')" } else { 'as it was' }); gone for $($gone.ElapsedMilliseconds) ms, asked after $asked, exit $($s.code) after $($s.seconds) s; at once: $at; our log: $said$(if ($trouble) { "; trouble: $trouble" })"
    if ($wrong) {
      # What the next session makes of it, then the desktop as it was for the next stop.
      Shot-All "wrong-$($found.Count)"; $s = Say-To 'start'; $ms = Until 15 { @(Bars).Count -eq 3 -and (With-Room) -eq 3 }; Note "the next session after stop $($found.Count)" "$(@(Bars).Count) bars, $(if ($ms -ge 0) { "all with room after $ms ms" } else { "room on $(With-Room)" }); $([Mon]::Rooms())"; $null = Say-To 'stop'; $null = Until 20 { (Phase) -eq 'stopped' -and -not @(Ours).Count }
      Restart-Explorer; [Shelf]::Set($bar); $ms = Until 20 { (Desk-Is) -eq $was }; Note "put right by the test, with a new Explorer" "after $ms ms: $(Desk-Is)"; if ($ms -lt 0) { break all }
    }
  } }
} finally {
  foreach ($n in $after) { $of = @($found | Where-Object n -eq $n); $bad = @($of | Where-Object wrong); if ($of.Count) { Check "a stop $n ms after the monitors are back leaves the taskbar and the room as they were" (-not $bad.Count) "$($of.Count - $bad.Count) of $($of.Count)$(if ($bad) { ": $(@($bad.wrong | Select-Object -Unique) -join ' | ')" })" } }
  $null = Say-To 'stop'; foreach ($n in @($tiles.Keys)) { Close-Tile $n }; Copy-Item "$data\home\.local\state\winmakase\logs" "$Out\profile" -Recurse -ErrorAction SilentlyContinue; Clean-Up
}
