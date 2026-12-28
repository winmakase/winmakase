# Somebody's desk goes from the screen and comes back, for the scenarios that ask what of a session is still as it was. Dot-sourced after session.ps1. They set $ids and $places before.
function Where-All { "$(Where-Mine); $((Hyprctl monitors | ForEach-Object { $_ } | ForEach-Object { "$($_.description) $($_.width)x$($_.height)" }) -join ', ')" }
# From the moment that there is a screen again.
function Same-As-Before([string]$When) {
  # What it looked like on the way there, each time it was another.
  $clock = [Diagnostics.Stopwatch]::StartNew(); $script:way = @(); $script:last = ''
  $ms = Until 40 { $b = Bar-Now; $now = "screen $(Width), strip $(Strip), $(if ($b) { "bar $($b.W) at $($b.X),$($b.Y)" } else { 'no bar' })"; if ($now -ne $script:last) { $script:last = $now; $script:way += "$($clock.ElapsedMilliseconds) ms: $now" }; $b -and $b.W -eq (Width) -and (Strip) -eq 26 }; Note "on the way $When" "from $((Get-Date).AddMilliseconds(-$clock.ElapsedMilliseconds).ToString('HH:mm:ss.fff')): $($script:way -join '; ')"; $b = Bar-Now; Check "the bar is as wide as the screen, in room of its own, $When" ($ms -ge 0) "after $ms ms: $(if ($b) { "$($b.W) at $($b.X),$($b.Y)" } else { 'no bar' }), screen $(Width), strip $(Strip)"
  Check "the same programs of ours run $When" ((Main-Ids) -eq $ids) "$ids; now $(Main-Ids)"; Check-Hidden $When; Check-Keys $When
  Check "each window is on its workspace $When" ((Places-Only) -eq $places) "$(Places-Only); before $places"
}
# The shell's id is asked for once: that goes through every program, and asked for each window one look took 15 s (session-remote-1225-173529).
function Bar-Now { $s = (Rec).shell.id; @([Desk]::Visible() | Where-Object { $_.Process -eq $s -and $_.Y -eq 0 -and $_.H -eq 26 })[0] }
function Places-Only { ([regex]::Matches((Where-Mine), 'shown \S+;|on \S+| hidden') | ForEach-Object { $_.Value }) -join '' }
