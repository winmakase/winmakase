# A loaded run: run.ps1 -Loaded, or a scenario that calls Start-Load and Stop-Load itself. While it is on, the guest's Windows
# may use 8 of its processors and 16 programs of normal priority want them all the time. The guest has as many processors as its PC, so without the 8 it
# would compete with everything there for every one of them.
# A limit is held at twice its value meanwhile, always the same, so that a builder knows beforehand what is asked: starting cmd.exe takes twice as long
# under it, measured in two loads of one run (42 ms, then 86 and 86, the half of fifteen each). What mostly waits is hardly slower.
$rigLoad = $null; $loads = 0; $stretched = New-Object Collections.ArrayList
function Load-Ready {
  if (-not ('Load' -as [type])) { Add-Type -Path C:\kit\rig\Load.cs -ReferencedAssemblies System.Core }
  $script:busyExe = "C:\load\busy-$((Get-FileHash C:\kit\rig\busy.cs).Hash.Substring(0, 8)).exe"; New-Item -ItemType Directory -Force C:\load | Out-Null
  if (-not (Test-Path $busyExe)) { Add-Type -OutputAssembly $busyExe -OutputType WindowsApplication -Path C:\kit\rig\busy.cs }
}
function Start-Load {
  if ($script:rigLoad) { throw 'the load is on already' }; Load-Ready
  $use = [math]::Min(8, [Load]::Processors); $r = [Load]::KeepTo($use); if ($r) { throw "NOT A RESULT: the guest's Windows would not keep to $use processors, 0x$($r.ToString('X8'))" }
  $l = @{ use = $use; from = Get-Date; stretched = $stretched.Count; programs = @(1..(2 * $use) | ForEach-Object { Start-Process $busyExe -ArgumentList $PID -PassThru }) }
  Start-Sleep 1; [Load]::Begin(); $script:rigLoad = $l; $script:loads++; "the load is on: $(2 * $use) programs on $use processors" | Out-Host
}
# Ends the load and gives what was wrong with it, or nothing. Stop-Load says it as a check.
function End-Load {
  $l = $script:rigLoad; $script:rigLoad = $null; [Load]::End()
  $l.alive = @($l.programs | Where-Object { -not $_.HasExited }).Count; @($l.programs) | Where-Object { $_ -and -not $_.HasExited } | ForEach-Object { try { $_.Kill() } catch { } }
  $l.said = [Load]::Say(); $l.fell = [Load]::Fell(97, 5); $l.back = [Load]::KeepTo([Load]::Processors); [IO.File]::WriteAllLines("$Out\load-$loads.txt", [Load]::Seconds()); $l
}
function Stop-Load {
  if (-not $script:rigLoad) { return }; $l = End-Load; $more = @($stretched | Select-Object -Skip $l.stretched)
  Check 'the load held' (-not $l.fell) "$($l.said)$(if ($l.fell) { ". So this run proves nothing: $($l.fell); $($l.alive) of $($l.programs.Count) programs were left at the end" })"
  Note 'load' "$($l.said). $($l.programs.Count) programs of normal priority"
  Note 'limits that were stretched for the load' $(if ($more) { $more -join ', ' } else { 'none. No check but one made with Limit ever is' })
}
# Makes every window of a program (its name, or its process id) answer whatever another program sends it so many milliseconds late, until Slow-App-Ends.
function Slow-App($Program, [int]$Ms = 150) {
  Load-Ready; $ids = @(if ($Program -is [int]) { $Program } else { (Get-Process $Program -ErrorAction Stop).Id }); $dll = "C:\load\slow-$((Get-FileHash C:\kit\rig\slow.dll).Hash.Substring(0, 8)).dll"; if (-not (Test-Path $dll)) { Copy-Item C:\kit\rig\slow.dll $dll }
  $w = @([Desk]::Visible() | Where-Object { $ids -contains $_.Process })[0]; if (-not $w) { throw "$Program has no window to be slow in" }
  $before = [Load]::Answers($w.Handle); $n = [Load]::Slow($dll, [int[]]$ids, $Ms); $after = @(1..3 | ForEach-Object { [Load]::Answers($w.Handle) }); if (@($after | Where-Object { $_ -lt $Ms - 5 }).Count) { throw "NOT A RESULT: $Program is not slow, it answers after $($after -join ', ') ms" }
  Note "$Program answers late" "a message took $before ms before and $($after -join ', ') ms now, asked for $Ms, in $n windows of $($ids.Count) programs"
}
function Slow-App-Ends { if ('Load' -as [type]) { [Load]::NotSlow() } }
