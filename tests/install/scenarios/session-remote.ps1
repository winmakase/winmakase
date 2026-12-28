# The desk goes to another screen and comes back: somebody takes their own PC over with Remote Desktop, from a laptop with a smaller screen, and sits at the PC again later. Windows has no screen at all
# in between. A Sandbox is shown by Remote Desktop itself, so its window closed and opened again is just that.
# Red means: whoever takes their PC over from elsewhere, or comes back to it, has no bar, no keys, or other programs of ours than before, or a stop that leaves Windows changed.
# Not in the gate, as the screen changes on purpose and nothing in such a run can be compared. lane2's Sandbox alone can do it.
# Must have run: winmakase-session, winmakase-hypr, quickshell
. C:\kit\rig\session-tools.ps1
. C:\t\install\session.ps1
. C:\t\install\away.ps1
try {
  Lay-Out; Open-Mine; Start-It 'at the PC itself'; Check-Up 'at the PC itself'; Spread | Out-Null; $ids = Main-Ids; $places = Places-Only; $was = Where-Mine; $since = @(Get-Content $log).Count
  Ask-Host 'disconnect'; Pause 8000 'nobody is there, and whoever thinks that a bar is missing says so'; Note 'with no screen' (Where-All)
  Ask-Host 'connect'; Ask-Host 'resize 1500 900'; Same-As-Before 'on a smaller screen elsewhere'; Note 'on the smaller screen' (Where-All); Shot 'elsewhere'
  Ask-Host 'disconnect'; Pause 3000 'nobody is there'; Ask-Host 'connect'; Same-As-Before 'at the PC again'; $ms = Until 10 { (Where-Mine) -eq $was }; Check 'and each window is in its old place' ($ms -ge 0) "$(Where-Mine); before $was"
  $said = @(Get-Content $log | Select-Object -Skip $since) -match 'have not answered|started them again|ended'; Check 'and the keeper found nothing to mend' (-not $said) ($said -join ' | ')
  End-It 'at the PC again'
} finally { Copy-Item "$data\home\.local\state\winmakase\logs\*" $Out -Force -ErrorAction SilentlyContinue; Clean-Up }
