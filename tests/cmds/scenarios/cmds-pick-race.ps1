# Not in the gate, as Windows can switch focus mid-paste. Read the counts beside the gate.
# Counted trial beside cmds-type-this, outside the gate. Allow 15 minutes for 200 picks.
# Takes long: each trial creates two empty boxes and makes the other take focus just after selection.
# Must have run: quickshell, winmakase-hypr, wl-paste
. C:\t\cmds\picks.ps1
Start-Pickers
foreach ($panel in $pickers.Keys) {
  $counts = [ordered]@{ 'right' = 0; 'refused with card' = 0; 'whole wrong' = 0; 'split' = 0; 'unexplained' = 0 }
  for ($trial = 1; $trial -le 100; $trial++) {
    $meant = New-Box
    $other = New-Box
    try {
      Open-Picker $meant $panel
      Keys '{ENTER}'
      if ((Until 5 { (Front).Process -ne $shell.Id }) -lt 0) { throw 'picker did not close' }
      Ask-For $other
      if ((Until 5 { Is-In-Front $other }) -lt 0) { throw 'competing box never took focus' }
      $got = Pick-Result $meant $other $pickers[$panel]
      $counts[$got.Kind]++
      Note "$panel pick $trial" "$($got.Kind), $($got.Detail)"
      if ($got.Kind -notin 'right','refused with card') { Shot "$panel-miss-$trial" }
    } catch {
      Note "$panel invalid fixture $trial" "$_"
      throw "NOT A RESULT: $panel did not complete 100 forced switches"
    } finally { Clear-Pick $meant $other }
  }
  $affected = $counts['whole wrong'] + $counts['split'] + $counts['unexplained']
  $summary = ($counts.Keys | ForEach-Object { "$_ $($counts[$_])" }) -join ', '
  Note "$panel totals" "$summary, affected $affected/100"
  # An investigation threshold for this forced race, never a delivery guarantee.
  Check "$panel review above two affected picks in 100" ($affected -le 2) $summary
}
Check 'the shell is still running' (Shell-Alive)
Check-Omarchy 'after'
