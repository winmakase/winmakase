# OmaStats, a plugin by Carmine Paolino (MIT), github.com/crmne/omastats at 9ef8233 (1.10.0): refused on a PC without Git, then added, turned on, at work, updated to d196374 (1.11.0) and taken away again. Its code is a stranger's: it runs in a test machine and nowhere else.
# Red means: somebody can't add a plugin from a repository, turn it on, update it or take it away, or is told of an update that it failed when it didn't. Or OmaStats has no numbers to show. Or on a PC without Git, which most are, nothing says what is missing, or something half done is left.
# Runs once: nothing here is a matter of chance.
# Must have run: quickshell, winmakase-hypr, omarchy
. C:\t\cmds\plugins.ps1
$env:WINMAKASE_MOUNT = 'C:/t' # as in an installation: the folder that Qt, bash and our programs all find by the same path
function Laid { @(Get-ChildItem C:\t\home\.config\omarchy -Recurse -Force | Where-Object { $_.FullName -like '*\omarchy\plugins*' } | ForEach-Object { $_.FullName.Substring(26) } | Sort-Object) -join "`n" }
try {
  Check-Omarchy 'before'; Limit 'the shell answers' (Start-Shell) 30000
  # First as on most PCs. Our command looks for Git where the user has his programs, and beside bash.
  $places = @('Machine', 'User' | ForEach-Object { "$([Environment]::GetEnvironmentVariable('Path', $_))".Split(';') } | Where-Object { $_ }) + 'C:\git\cmd'; Must 'set-up: no Git is on this PC yet' (-not @($places | Where-Object { Test-Path "$_\git.exe" })) "looked in $($places.Count) folders"
  $was = Laid; $said = Native "$cmds\omarchy.exe" 'plugin add file:///C:/repos/omastats --yes'; $now = Laid
  Check 'without Git it says that it needs Git, and ends' ($code -eq 1 -and $said -match 'needs Git, which is not on this PC') "exit $code, $said"
  Check 'and leaves nothing behind' ($now -eq $was) "$(@(Compare-Object $was.Split("`n") $now.Split("`n") | ForEach-Object { "$($_.SideIndicator) $($_.InputObject)" }) -join ', ')"

  Put-Git; $new = 'd1963745d3300c11db503e0c15578644dc52d193'; $it = Bring C:\t\cmds\plugins\omastats-next.pack 9ef8233a8a5b9fb8df6d8c50340e18dff7b90d13
  Add-It $it; Must 'set-up: what an add leaves is seen in the same look' ((Laid) -match 'plugins\\crmne\.omastats\\manifest\.json') "$(@((Laid).Split("`n")).Count) files and folders, $(@($was.Split("`n")).Count) before"; Turn-On $it ' --section left --index 0'
  # Its numbers come from a program of ours, as its own is for Linux. Windows is asked for the same.
  function Numbers([string]$Name) { $script:has = $null; $ms = Until 20 { $script:has = try { Native "$cmds\omarchy-shell.exe" 'crmne.omastats status' | ConvertFrom-Json } catch { }; $has.ready -and $has.memoryPercent -gt 0 }; $w = Get-CimInstance Win32_OperatingSystem; $should = [math]::Round(100 - 100 * $w.FreePhysicalMemory / $w.TotalVisibleMemorySize, 1)
  Check $Name ($ms -ge 0 -and [math]::Abs($has.memoryPercent - $should) -le 10) "after $ms ms: memory $($has.memoryPercent) %, Windows says $should %" }
  Numbers 'and has the numbers that Windows has'

  # Its repository goes on, and it is updated while it is on. The keeper isn't here, so the command starts the new shell itself.
  $null = Git-Says "-C $($it.at) update-ref refs/heads/main $new"; $was = $shell.Id; $w = [Diagnostics.Stopwatch]::StartNew(); $said = Native "$cmds\omarchy.exe" "plugin update $($it.id) --yes" 240; $exit = $code; $ms = $w.ElapsedMilliseconds
  $next = @(Get-Process quickshell -ErrorAction SilentlyContinue | Where-Object { $_.Id -ne $was -and -not $_.HasExited }); if ($next.Count) { $script:shell = $next[0]; $null = [Desk]::Keep($script:shell) }
  $has = try { (Still "C:\t\home\.config\omarchy\plugins\$($it.id)\manifest.json" | ConvertFrom-Json).version } catch { 'none' }
  Must 'an update brings the new one in, with a new shell, and says so' ($exit -eq 0 -and $has -eq '1.11.0' -and $next.Count -eq 1 -and (Is-On $it.id) -and $said -match "Updated $([regex]::Escape($it.id)); the shell was restarted to load it") "exit $exit after $ms ms, version $has, $($next.Count) new shells, on: $(Is-On $it.id), $($said -replace "`n", ' / ')"
  Numbers 'and the new one has them too'
  Take-Away $it
  Check-Omarchy 'after'
} finally { Take-Git }
