# How long a workspace switch takes from the key until every window is where it belongs, and where a letter typed right after a
# chord ends up. The same for either window manager: $backend says which.
. C:\t\hypr\tools.ps1
. C:\t\tiler\timing.ps1
. C:\t\tiler\letters.ps1
function Fill([string]$With, [int]$From, [int]$To) { foreach ($n in $From..$To) { if ($n -le $To) { Open-Demo "$With$n" $(if ($With -eq 'a') { 'SteelBlue' } else { 'SeaGreen' }) } } }
function Handles([string]$With) { @([Desk]::Visible() | Where-Object { $_.Class -like 'WindowsForms*' -and $_.Title -match "^$With\d+$" } | ForEach-Object { $_.Handle }) }

$env:WINMAKASE_HYPR_TRACE = ''; Start-Hypr; [Desk]::SetCursorPos((Width) - 2, (Height) - 2) | Out-Null
$have = 0
foreach ($count in 3, 10) {
  Go 1; Fill 'a' ($have + 1) $count; Go 2; Fill 'b' ($have + 1) $count; $have = $count; Start-Sleep 3
  $a = Handles 'a'; $b = Handles 'b'; $all = @(); $bad = 0
  foreach ($i in 1..30) {
    $to = if ($i % 2) { 1 } else { 2 }; $come, $leave = if ($i % 2) { $a, $b } else { $b, $a }
    $r = [Timing]::Switch(48 + $to, $come, $leave, 700); if ($r[3] -ne $count -or $r[4] -ne $count) { $bad++ }; $all += , $r; Start-Sleep -Milliseconds 200
  }
  $all | ForEach-Object { ($_ | ForEach-Object { '{0:0.0}' -f $_ }) -join ' ' } | Set-Content "$Out\switch-$count.txt"
  Check "$count windows a workspace: 30 switches end with the right windows on screen" ($bad -eq 0 -and $a.Count -eq $count -and $b.Count -eq $count) "$bad wrong; $($a.Count) and $($b.Count) windows"
  Note "$count windows a workspace: key to the last window in place" (Say @($all | ForEach-Object { $_[0] }))
  Note "$count windows a workspace: key to the first window that moves" (Say @($all | ForEach-Object { $_[1] }))
  Note "$count windows a workspace: key to the new window in front" (Say @($all | ForEach-Object { $_[2] }))
  Note "$count windows a workspace: looked every" "$('{0:0.00}' -f (Middle @($all | ForEach-Object { $_[5] }))) ms"
  Note "$count windows a workspace: the look that saw the last change took" (Say @($all | ForEach-Object { $_[6] }))
  Shot "switch-$count"
  if ($count -eq 3) {
    Go 1; Type-Behind 'direction' @('Caps+Left', 'Caps+Right') 100 'Super+Left or Right'
    Type-Behind 'workspace' @('Caps+2', 'Caps+1') 100 'Super+1 or 2'
  }
}
Copy-Item C:\t\run\hypr\rig\hyprland.log $Out; Close-Demos
