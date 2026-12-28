#Requires -Version 7
<#
.SYNOPSIS
The one process that may speak to the PC with the rig's virtual machine. Whoever holds that PC's key starts it and ends it; the builders' runs never see the key.
It takes a fixed list of words for that ONE machine, from the run that has the lane's turn and from nobody else, and writes every order down with its time and its
owner in LAB/box-<lane>/broker.log.
  state   whether the machine is there and runs          back     to its checkpoint, running
  ready   whether somebody is signed in in it            off      switches it off
  keep    the machine as it is now as a second checkpoint, for one kit: back goes there for whoever wants that very kit
  inside  runs a command INSIDE the machine              into, outof   one file between LAB/box-<lane> and the machine
  hand    Win+L, the Windows key held, and signing in again, at the machine's own keyboard
  have, unpack, settle   the kit in there: its list, one more packet, the new list and what goes
Anything else is refused by name. No word runs a command on that PC itself. End it with Ctrl+C or by closing its window: the lane is closed then, and runs that
wait keep their ticket. One line in LAB/box-<lane>/paused.txt lets no new turn begin.
.EXAMPLE
pwsh -NoProfile -File tests/sandbox/host/broker.ps1 -To name@pc -Key ~/.ssh/key
#>
param(
  [string]$To, [string]$Key,
  [string]$Lane = 'vm', # the machine of our own. lane1, lane2: a Windows Sandbox on that PC, with machine-sandbox.ps1 there as agent/machine.ps1. One broker for each
  [string]$Here, # instead of another PC: the machine's folder on this one, with agent/agent.ps1 in it
  [string]$There = "D:/vm/winmakase-rig$(if ($Lane -match '^vm(\d)$') { $Matches[1] })", # the machine's folder on the other PC
  [string]$Lab = (& "$PSScriptRoot/lab.ps1")
)
$ErrorActionPreference = 'Stop'; $boxDir = "$Lab/box-$Lane"; $log = "$boxDir/broker.log"; $null = New-Item -ItemType Directory -Force $boxDir
if (-not $Here -and -not ($To -and $Key)) { throw 'say -To name@pc and -Key file, or -Here folder' }
$words = 'state', 'ready', 'back', 'keep', 'off', 'inside', 'hand', 'into', 'outof', 'have', 'unpack', 'settle'; $utf8 = [Text.UTF8Encoding]::new($false); $agent = $null; $n = 0
Add-Type -Namespace Rig -Name Pipe -MemberDefinition '[DllImport("kernel32", SetLastError = true)] public static extern bool GetNamedPipeClientProcessId(IntPtr pipe, out uint id);'
# Windows' own two, by name, wherever it is started from: from a Git Bash the first ssh.exe is Git's.
$sshExe, $scpExe = 'ssh.exe', 'scp.exe' | ForEach-Object { "$env:WINDIR/System32/OpenSSH/$_" }; if (-not $Here -and -not (Test-Path $sshExe)) { throw "there is no $sshExe" }
$limits = @{ state = 40; ready = 100; back = 240; keep = 240; off = 90; have = 60; settle = 60; hand = 90 } # seconds; the rest may take 600
function Log([string]$Text) { $l = "$([DateTime]::Now.ToString('yyyy-MM-ddTHH:mm:ss.fff')) $Text"; [IO.File]::AppendAllText($log, "$l`n"); Write-Host $l }
$ssh = @('-i', $Key, '-o', 'BatchMode=yes', '-o', 'ServerAliveInterval=15')

function End-Agent { if ($script:agent -and -not $script:agent.HasExited) { try { $script:agent.StandardInput.Close(); if (-not $script:agent.WaitForExit(5000)) { $script:agent.Kill() } } catch { } }; $script:agent = $null }
function Read-Agent([int]$Seconds) {
  $l = $script:agent.StandardOutput.ReadLineAsync(); if (-not $l.Wait($Seconds * 1000)) { End-Agent; throw "the other PC said nothing for $Seconds s" }
  if ($null -eq $l.Result) { $why = "$($script:agent.StandardError.ReadToEnd())".Trim(); End-Agent; throw "the connection ended$(if ($why) { ": $why" })" }
  $utf8.GetString([Convert]::FromBase64String($l.Result.Trim())) | ConvertFrom-Json
}
function Start-Agent {
  $i = [Diagnostics.ProcessStartInfo]::new($Here ? 'powershell.exe' : $sshExe); $i.UseShellExecute = $false; $i.CreateNoWindow = $true; $i.RedirectStandardInput = $i.RedirectStandardOutput = $i.RedirectStandardError = $true
  $a = $Here ? @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "$Here/agent/agent.ps1") : ($ssh + $To + "powershell -NoProfile -ExecutionPolicy Bypass -File $There/agent/agent.ps1"); $a | ForEach-Object { $i.ArgumentList.Add($_) }
  $script:agent = [Diagnostics.Process]::Start($i)
}
function Greet { $hello = (Read-Agent 40).gave; Log "connected to $($hello.hello), PowerShell $($hello.powershell), machine $($hello.machine)" }
function Ask-Agent([string]$Word, $With) {
  if (-not $script:agent -or $script:agent.HasExited) { Start-Agent; Greet }
  $script:n++; $script:agent.StandardInput.WriteLine([Convert]::ToBase64String($utf8.GetBytes((ConvertTo-Json @{ id = $script:n; word = $Word; with = $With } -Depth 8 -Compress)))); $script:agent.StandardInput.Flush()
  $r = Read-Agent ($limits[$Word] ?? 600); if ($r.id -ne $script:n) { End-Agent; throw "an answer to $($r.id) came for $($script:n)" }; if ($r.wrong) { throw $r.wrong }; $r.gave
}
# One file to or from the machine's folder on the other PC.
function Carry([string]$From, [string]$Into) { if ($Here) { Copy-Item $From $Into -Force; return }; $said = & $scpExe -q @ssh $From $Into 2>&1 | Out-String; if ($LASTEXITCODE) { throw "copying failed: $($said.Trim())" } }
function Far([string]$Path) { $Here ? "$Here/$Path" : "${To}:$There/$Path" }

function Handle($Q, [int]$From) {
  $word = "$($Q.word)"; if ($word -cnotin $words) { throw "refused: '$word' is not on the list" }
  # Only the run whose turn it is, which has written its process into the lane's lock. Whether the machine runs, anybody may ask.
  if ($word -ne 'state') { $holder = try { $f = [IO.StreamReader]::new([IO.FileStream]::new("$boxDir/place.lock", 'Open', 'Read', 'ReadWrite, Delete')); $f.ReadToEnd(); $f.Dispose() } catch { '' }; if ("$holder" -notmatch "process $From\b") { throw "refused: process $From does not have the lane's turn" } }
  $name = "$($Q.with.name)"; if ($word -in 'into', 'outof', 'unpack' -and $name -notmatch '^[\w-][\w.-]*$') { throw "refused: '$name' is not a plain file name" }
  switch ($word) {
    'into' { Carry "$boxDir/$name" (Far "in/$name"); return Ask-Agent 'into' @{ name = $name } }
    'outof' { $null = Ask-Agent 'outof' @{ name = $name }; Carry (Far "out/$name") "$boxDir/$name"; return Ask-Agent 'fetched' @{ name = $name } }
  }
  Ask-Agent $word $Q.with
}

$server = try { [IO.Pipes.NamedPipeServerStream]::new(($env:WINMAKASE_VM_LANE ?? "winmakase-$Lane-lane"), 'InOut', 1, 'Byte', 'Asynchronous, CurrentUserOnly') } catch { throw 'a broker is running already' }
Log "the $Lane lane opens, process $PID, for $($Here ? $Here : $To)"
try {
  Log "the machine is $((Ask-Agent 'state' $null).state)" # one question at once, so that a line that only talks and doesn't listen shows before a run needs it
  while ($true) {
    $wait = $server.WaitForConnectionAsync(); while (-not $wait.Wait(250)) { }
    try {
      $line = [IO.StreamReader]::new($server, $utf8, $false, 65536, $true).ReadLineAsync(); if (-not $line.Wait(10000) -or -not $line.Result) { continue }
      $q = $line.Result | ConvertFrom-Json; $id = [uint32]0; $null = [Rig.Pipe]::GetNamedPipeClientProcessId($server.SafePipeHandle.DangerousGetHandle(), [ref]$id); $w = [Diagnostics.Stopwatch]::StartNew()
      $about = switch ("$($q.word)") { 'inside' { $d = "$($q.with.do)" -replace '\s+', ' '; $d.Trim().Substring(0, [math]::Min(110, $d.Trim().Length)) } { $_ -in 'into', 'outof' } { "$($q.with.name)" } 'hand' { "$($q.with.does)" } }
      $answer = try { @{ gave = Handle $q ([int]$id) } } catch { @{ wrong = "$_" } }
      Log "$($q.who) ($id): $($q.word)$(if ($about) { " $about" }) -> $($answer.wrong ? $answer.wrong : 'done'), $($w.ElapsedMilliseconds) ms"
      $out = [IO.StreamWriter]::new($server, $utf8, 65536, $true); $out.WriteLine((ConvertTo-Json $answer -Depth 8 -Compress)); $out.Flush(); $server.WaitForPipeDrain()
    } catch { Log "somebody went away in the middle: $_" } finally { if ($server.IsConnected) { $server.Disconnect() } else { try { $server.Disconnect() } catch { } } }
  }
} finally { End-Agent; $server.Dispose(); Log "the $Lane lane is closed" }
