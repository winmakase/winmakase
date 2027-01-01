# Red means that a stable pick missed its destination or a settled refusal typed or went unreported.
# Runs once: the competing switch during delivery is measured separately in cmds-pick-race.
# Must have run: quickshell, winmakase-hypr, wl-paste
. C:\t\cmds\picks.ps1
# Each history case starts with a different current value. Only putting
# the selected second entry back can make the clipboard assertion pass.
function Older-Entry([string]$Current) {
  $path = "$pickState\clipboard-history.json"
  [Clip]::Text($pickWords, '', 0, 0)
  $ms = Until 5 { (Read-It $path | ConvertFrom-Json)[0].text -ceq $pickWords }
  Must 'set-up: the pick is at the top of history' ($ms -ge 0)
  [Clip]::Text($Current, '', 0, 0)
  $ms = Until 5 {
    $rows = Read-It $path | ConvertFrom-Json
    $rows[0].text -ceq $Current -and $rows[1].text -ceq $pickWords
  }
  Must 'set-up: the pick is second in history' ($ms -ge 0)
}
Start-Pickers
foreach ($panel in $pickers.Keys) {
  foreach ($case in 'stable','moved','gone') {
    $historyPick = $panel -eq 'omarchy.clipboard'
    if ($historyPick) { Older-Entry "newer text for $case" }
    $meant = New-Box
    $other = New-Box
    try {
      # The panel keeps the keyboard while a workspace change changes its destination.
      if ($case -eq 'moved') {
        Ask "hl.dsp.window.move({ workspace = '2', follow = false, window = '$($other.Address)' })"
      }
      Open-Picker $meant $panel
      if ($case -eq 'moved') {
        Ask "hl.dsp.focus({ workspace = '2' })"
        Must 'set-up: the other box is active under the open picker' ((Until 5 { (Hyprctl activewindow).address -eq $other.Hwnd }) -ge 0)
      } elseif ($case -eq 'gone') {
        End-Box $meant
      }
      Must "set-up: $panel has the keyboard before $case selection" ((Front).Process -eq $shell.Id)
      $beforePick = [Windows.Forms.Clipboard]::GetText()
      if ($historyPick) {
        Must 'set-up: the clipboard still has the newer text' ($beforePick -ceq "newer text for $case")
        Keys '{DOWN}'
      }
      Keys '{ENTER}'
      $got = Pick-Result $meant $other $pickers[$panel]
      Shot "$panel-$case"
      if ($case -eq 'stable') {
        Check "$panel delivers exactly one complete pick to the intended box only, without a card" ($got.Kind -eq 'right') $got.Detail
      } else {
        Check "$panel $case leaves both boxes empty and shows the refusal card" ($got.Kind -eq 'refused with card') $got.Detail
        if ($historyPick) {
          Check "$panel $case puts the older pick on the clipboard" ((Until 3 { [Windows.Forms.Clipboard]::GetText() -ceq $pickWords }) -ge 0)
        } else {
          Check "$panel $case leaves the clipboard unchanged" ([Windows.Forms.Clipboard]::GetText() -ceq $beforePick)
        }
      }
    } finally {
      Clear-Pick $meant $other
      if ($case -eq 'moved') { Ask "hl.dsp.focus({ workspace = '1' })" }
    }
  }
}
Check 'the shell is still running' (Shell-Alive)
Check-Omarchy 'after'
