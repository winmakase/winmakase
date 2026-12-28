# Windows of noren-try's for scenarios of winmakase-hypr. Each writes down what is asked of it from the moment it is told to.
$tryApp = 'C:\t\tiler\noren-try.exe'
# With the rig's -Person it is one of that person's own programs, without an administrator's rights. The rig starts those with files for what they read and say: here two pipes.
# What they say has room to lie in. Without, a program hangs in its first line until somebody reads it, and takes no other size meanwhile (noren-hypr-over-1225-081043).
function Start-Theirs([string]$Line) {
  $n = "noren-try-$([guid]::NewGuid().ToString('N'))"; $in = New-Object IO.Pipes.NamedPipeServerStream "$n-in", 'Out'; $says = New-Object IO.Pipes.NamedPipeServerStream "$n-out", 'In', 1, 'Byte', 'None', 65536, 65536
  $p = [Person]::Run($Line, 'C:\Windows', $true, $false, "\\.\pipe\$n-in", "\\.\pipe\$n-out", [NullString]::Value); $in.WaitForConnection(); $says.WaitForConnection()
  $w = New-Object IO.StreamWriter $in; $w.AutoFlush = $true; Add-Member -InputObject $p StandardInput $w -Force; Add-Member -InputObject $p StandardOutput (New-Object IO.StreamReader $says) -Force; $p
}
# A coding agent is known by its program's name: this one is cmd.exe under that name, and it stays as long as what it has started. Builds up to kit six know it by
# a name in the environment.
$agentApp = 'C:\t\agents\claude.exe'
function Open-App([string]$Name, [string]$More = '', [switch]$Agent) {
  $exe = $tryApp; $words = "app $Name $More"; if ($Agent) { if (-not (Test-Path $agentApp)) { New-Item -ItemType Directory -Force (Split-Path $agentApp) | Out-Null; Copy-Item C:\Windows\System32\cmd.exe $agentApp }; $exe = $agentApp; $words = "/d /c $tryApp $words" }
  $p = if ('Person' -as [type]) { if ($Agent) { $env:CLAUDECODE = '1' }; try { Start-Theirs "$exe $words" } finally { if ($Agent) { $env:CLAUDECODE = $null } } } else {
    $i = New-Object Diagnostics.ProcessStartInfo $exe, $words; $i.UseShellExecute = $false; $i.CreateNoWindow = $true
    $i.RedirectStandardInput = $true; $i.RedirectStandardOutput = $true; $i.WorkingDirectory = 'C:\Windows'; if ($Agent) { $i.EnvironmentVariables['CLAUDECODE'] = '1' }; [Diagnostics.Process]::Start($i)
  }
  $a = [pscustomobject]@{ Name = $Name; Process = $p; Handle = [long]0 }
  $a.Process.StandardInput.WriteLine('go'); $a.Handle = [long](Hear $a 'HELLO').Split(' ')[1]; $a
}
# The next line that begins like this.
function Hear($App, [string]$What) {
  while ($true) { $r = $App.Process.StandardOutput.ReadLineAsync(); if (-not $r.Wait(15000)) { throw "$($App.Name) says no $What" }; if ($null -eq $r.Result) { throw "$($App.Name) has ended" }; if ($r.Result.StartsWith($What)) { return $r.Result } }
}
function Tell($App, [string]$Line) { $App.Process.StandardInput.WriteLine($Line); if ($Line -ne 'trace off') { Hear $App 'DONE' | Out-Null } }
# What a window wrote down: how often its place or its size changed, and how often anything about its place did. 0x47 is
# WM_WINDOWPOSCHANGED, which comes after a change, with WM_MOVE (0x3) or WM_SIZE (0x5) right behind it if it was one of those.
# "placed" is the message before a change. Windows leaves it out when Noren gives a place, so it cannot be what is counted.
# With flags 0x1080014, or 0x80014 on Windows 26300, it is Windows' own: each window hears it when the free area changes, whether it has to move for that or not
# (noren-probe-refit, noren-hypr-bar-late-1224-232818). It counts when something came of it.
function Counted([string]$Line) {
  $moves = $calls = 0; $before = $false; $seen = $Line.Split(' ')
  for ($n = 2; $n -lt $seen.Count; $n++) {
    if ($seen[$n] -match 'flags=0x(10)?80014\)$') { $before = $false }
    elseif ($seen[$n] -like 'placed(*') { $calls++; $before = $true }
    elseif ($seen[$n] -eq '0x47') { if (-not $before) { $calls++ }; $before = $false; if ($n + 1 -lt $seen.Count -and '0x3', '0x5' -contains $seen[$n + 1]) { $moves++ } }
  }
  [pscustomobject]@{ Moves = $moves; Calls = $calls }
}
# The same of each since "trace on".
function Traces($Apps) {
  foreach ($a in $Apps) { Tell $a 'trace off'; $line = Hear $a 'TRACE'; $c = Counted $line; [pscustomobject]@{ Name = $a.Name; Moves = $c.Moves; Calls = $c.Calls; Line = $line } }
}
function Spot($App) { $w = [Desk]::Describe([IntPtr]$App.Handle); "$($w.X),$($w.Y) $($w.W)x$($w.H)" }
# What is wrong with how these tiles were moved from where they were: once is right for one with another place now, and not at all for one
# that has its place already. And no two lie over each other, but for the borders nobody sees.
function Strays($Apps, [string[]]$From, $Traces) {
  $all = @($Apps); $traced = @($Traces); $spots = @($all | ForEach-Object { [Desk]::Describe([IntPtr]$_.Handle) })
  for ($n = 0; $n -lt $all.Count; $n++) {
    $to = Spot $all[$n]; if ($traced[$n].Moves -ne [int]($to -ne $From[$n])) { "$($all[$n].Name) moved $($traced[$n].Moves) times from $($From[$n]) to $($to): $($traced[$n].Line)" }
    for ($m = 0; $m -lt $n; $m++) {
      $p, $q = $spots[$n], $spots[$m]; $wide = [math]::Min($p.X + $p.W, $q.X + $q.W) - [math]::Max($p.X, $q.X); $high = [math]::Min($p.Y + $p.H, $q.Y + $q.H) - [math]::Max($p.Y, $q.Y)
      if ($wide -gt 20 -and $high -gt 20) { "$($all[$n].Name) and $($all[$m].Name) lie over each other" }
    }
  }
}
function Most($Traces, [string]$What) { ($Traces | Measure-Object $What -Maximum).Maximum }
# The window's own program: of an agent's window Process is the agent, which ends with it.
function Close-Apps($Apps) { foreach ($a in $Apps) { $id = [Desk]::Describe([IntPtr]$a.Handle).Process; if ($id -and $id -ne $a.Process.Id) { Stop-Process -Id $id -Force -ErrorAction SilentlyContinue }; if (-not $a.Process.HasExited) { $a.Process.Kill() } } }
function Sent($App, [string]$Workspace) { Hypr-Do "hl.dsp.window.move({ workspace = '$Workspace', follow = false, window = 'title:^noren-try $($App.Name)$' })" }
# A check that no window was let go, or that nothing odd was written, says something only where it would have found one. So at the end there is a window that takes
# itself back whenever it has its tile: Noren lets it go after a few times, and the look of that check has to find it.
function Must-Find([scriptblock]$Look) { $s = Open-App 'back' 'at=500,300,700,500'; $ms = Until 10 { Tell $s 'move 300,300,700,500'; & $Look }; Close-Apps @($s); Must 'set-up: a window that is let go is found by the look that found none' ($ms -ge 0) "after $ms ms" }
