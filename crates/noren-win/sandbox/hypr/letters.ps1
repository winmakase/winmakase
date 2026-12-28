# Letters typed right behind a chord that moves the focus, by the stand-in's Typing. No key waits for a chord, so a letter that is faster than the focus is
# in the window before. None may be lost, come twice or out of turn: what Typing says of each letter, put together window by window, has to be
# what stands in the windows then.
function Type-Behind([string]$Name, [string[]]$Chords, [int]$Tries, [string]$What) {
  $texts = { $all = @{}; foreach ($w in [Desk]::Visible()) { if ($w.Class -like 'WindowsForms*') { $all[$w.Title] = [Hyp]::Text($w.Handle) } }; $all }
  $before = & $texts; $r = Typing $Name $Chords $Tries; $after = & $texts
  $want = @{}; $late = @(); $early = @(); $n = 0
  foreach ($line in Get-Content "$Out\typing-$Name.txt") {
    if ($line -match 'letter at ([\d.]+) ms: .*, letter (new|old) \((.+?)\); in front') {
      $at = [double]$Matches[1]; if ($Matches[2] -eq 'new') { $early += $at } else { $late += $at }; $want[$Matches[3]] += [string][char](97 + $n % 26)
    }
    $n++
  }
  $wrong = @($after.Keys | Where-Object { $after[$_] -ne "$($before[$_])$($want[$_])" } | ForEach-Object { "$_ has '$($after[$_])' and not '$($before[$_])$($want[$_])'" })
  Check "a letter right after $What is in the new window or the one before it, never lost" ($r.Count.new + $r.Count.old -eq $Tries) $r.Said
  Check "and those after $What stand there in turn, none twice" ($wrong.Count -eq 0 -and $n -eq $Tries) "$n letters; $($wrong -join '; ')"
  $last = if ($late) { "$($late.Count) of $Tries, the last of them $(($late | Measure-Object -Maximum).Maximum) ms behind the chord" } else { "none of $Tries" }
  $first = if ($early) { "$(($early | Measure-Object -Minimum).Minimum) ms behind it" } else { 'never' }
  Note "letters after $What that went to the window before" "$last; the first in the new window $first"
}
