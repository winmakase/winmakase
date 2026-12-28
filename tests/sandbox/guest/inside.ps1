# Runs in a Windows Sandbox on another PC (host/machine-sandbox.ps1), started when it signs in. Orders come as files into C:\box and their answers go back the same way.
# Windows gives what it remembers of a folder of another computer, and a new file was seen up to 20 s late. Once a file has been made and deleted there it looks anew: 0.1 s.
# screen.txt says how large the screen in here is, as only desk.ps1 outside can change that.
# A scenario starts as on the rig's own machine (waiter.ps1): job.txt, "run<TAB>scenario", and ended.txt when its program has ended.
param([string]$Where)
if ($env:USERNAME -ne 'WDAGUtilityAccount') { throw 'this runs in a Windows Sandbox only' } # it says to others that they are on a test machine
$ErrorActionPreference = 'Stop'; $desktop = 'C:\Users\WDAGUtilityAccount\Desktop'; $utf8 = New-Object Text.UTF8Encoding $false; $p = $null
$null = [IO.Directory]::CreateDirectory("$desktop\out"); $env:WINMAKASE_FAR = $Where; [IO.File]::WriteAllText('C:\box\winmakase-test-machine.txt', "a Windows Sandbox on $Where"); [IO.File]::WriteAllText('C:\box\waits.txt', "$PID")
Add-Type -Name Here -Namespace Box -MemberDefinition '[DllImport("user32")] public static extern bool SetProcessDPIAware(); [DllImport("user32")] public static extern int GetSystemMetrics(int i);'
$null = [Box.Here]::SetProcessDPIAware(); $screen = ''
while ($true) {
  $s = "$([Box.Here]::GetSystemMetrics(0))x$([Box.Here]::GetSystemMetrics(1))"; if ($s -ne $screen) { $screen = $s; [IO.File]::WriteAllText('C:\box\screen.txt', $s) }
  try { [IO.File]::WriteAllText('C:\box\look.tmp', ''); [IO.File]::Delete('C:\box\look.tmp') } catch { }
  $there = [IO.Directory]::GetFiles('C:\box')
  foreach ($f in $there | Where-Object { $_ -match '\\order-[\w-]+\.json$' }) {
    $a = try { $q = [IO.File]::ReadAllText($f, $utf8) | ConvertFrom-Json; $with = @($q.with); $r = & { $ErrorActionPreference = 'Continue'; & ([scriptblock]::Create($q.do)) @with }; @{ gave = $(if ($null -ne $r) { ConvertTo-Json -InputObject $r -Depth 5 -Compress }) } } catch { @{ wrong = "$_" } }
    [IO.File]::Delete($f); $to = $f.Replace('order-', 'answer-'); [IO.File]::WriteAllText("$to.new", (ConvertTo-Json $a -Compress), $utf8); [IO.File]::Move("$to.new", $to)
  }
  if ($p -and $p.HasExited) { [IO.File]::WriteAllText('C:\box\ended.txt', "$run$([char]9)$($p.ExitCode)"); $p = $null }
  if (-not $p -and $there -contains 'C:\box\job.txt') {
    $run, $name = [IO.File]::ReadAllText('C:\box\job.txt').Trim().Split([char]9); [IO.File]::Delete('C:\box\job.txt')
    $i = New-Object Diagnostics.ProcessStartInfo 'powershell.exe', "-NoProfile -ExecutionPolicy Bypass -File $desktop\kit\rig\rig.ps1 -Run $run -Scenario $name"; $i.UseShellExecute = $false; $i.CreateNoWindow = $true; $p = [Diagnostics.Process]::Start($i)
  }
  Start-Sleep -Milliseconds 60
}
