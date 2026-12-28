# Waits on the desktop of the rig's own virtual machine for work, as a scenario has to run where the windows are. The host leaves
# C:\box\job.txt, "run<TAB>scenario", and finds C:\box\ended.txt when the scenario's program has ended. Started by a scheduled task at sign-in.
$ErrorActionPreference = 'Stop'; $rig = 'C:\Users\WDAGUtilityAccount\Desktop\kit\rig\rig.ps1'
[IO.File]::WriteAllText('C:\box\waits.txt', "$PID")
while ($true) {
  if ([IO.File]::Exists('C:\box\job.txt')) {
    $run, $name = [IO.File]::ReadAllText('C:\box\job.txt').Trim().Split([char]9); [IO.File]::Delete('C:\box\job.txt')
    $i = New-Object Diagnostics.ProcessStartInfo 'powershell.exe', "-NoProfile -ExecutionPolicy Bypass -File $rig -Run $run -Scenario $name"; $i.UseShellExecute = $false; $i.CreateNoWindow = $true
    $p = [Diagnostics.Process]::Start($i); $p.WaitForExit(); [IO.File]::WriteAllText('C:\box\ended.txt', "$run$([char]9)$($p.ExitCode)")
  }
  Start-Sleep -Milliseconds 100
}
