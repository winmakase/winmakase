# Pretend monitors for an installed session. The Sandbox has one screen, and the rig's guest/screens.rs shows our programs strips of it
# instead: the shell by a vcruntime140.dll beside it, the stand-in and the keeper by a wtsapi32.dll, as those two have the
# C runtime inside. Both libraries come with this lane's files, built from the rig's bb22fbe: with an older one Direct3D doesn't start.
function Use-Screens([string[]]$Lines) {
  New-Item -ItemType Directory -Force C:\screens | Out-Null; [IO.File]::WriteAllLines('C:\screens\screens.txt', $Lines); $real = "$from\qs\bin\vcruntime140.dll"
  $d = "$app\qs\bin"; Copy-Item $real "$d\vcruntime_real.dll" -Force; Copy-Item "$from\install\screens\vcruntime140.dll" $d -Force; foreach ($d in $app, "$app\hypr") { Copy-Item "$from\install\screens\wtsapi32.dll" $d -Force }
}
function Shell-Windows { $s = Shell-Id; @([Desk]::Visible() | Where-Object { $_.Process -eq $s }) }
function Bars { @(Shell-Windows | Where-Object { $_.H -eq 26 -and $_.Y -lt 200 } | Sort-Object X) }
# Before anything is judged: Windows' own list has the shell's windows, a bar along each monitor. Without Direct3D there is none at all.
function Prove-Screens([int]$Count) {
  $ms = Until 30 { @(Bars).Count -eq $Count -and @(Shell-Windows).Count -gt $Count }; $all = @(Shell-Windows); Check "set-up: Direct3D started, and Windows lists a bar on each of $Count pretend monitors" ($ms -ge 0 -and $all.Count -gt $Count) "after $ms ms, $($all.Count) windows of the shell, bars: $((Bars | ForEach-Object { "$($_.W)x$($_.H) at $($_.X),$($_.Y)" }) -join ', ')"
}
