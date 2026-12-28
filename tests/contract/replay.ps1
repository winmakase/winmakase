#Requires -Version 7
<#
.SYNOPSIS
Plays the shell's side of a recorded session at winmakase-hypr and checks what comes back. No Sandbox, about 5 seconds.
Only on a PC where Winmakase doesn't run: where it does, this starts nothing and ends with 2.
.DESCRIPTION
The stand-in runs with --mock: pretend windows, no keyboard hook, no window touched, commands logged instead of run. Its
pipes, home and log live in a temporary folder of their own. Replies are compared by shape (which keys, which types), never
by value; the only values that count are names both sides have to agree on. Exit 0 is pass, 1 is fail.
.EXAMPLE
pwsh -File tests/contract/replay.ps1 -Hypr target/debug/winmakase-hypr.exe
#>
param(
  [string]$Lab = (& "$PSScriptRoot/../sandbox/host/lab.ps1"),
  [string]$Hypr = "$Lab/artifacts/hypr/winmakase-hypr.exe",
  [string]$Omarchy = "$Lab/src/omarchy",
  [string]$Keeper = 'winmakase-session' # the program that means a session runs here. Another only to try the refusal
)
$ErrorActionPreference = 'Stop'
if (& "$PSScriptRoot/../keeper-here.ps1" $Keeper) { exit 2 }
$clock = [Diagnostics.Stopwatch]::StartNew(); $failed = 0
$session = Get-Content "$PSScriptRoot/fixtures/session.json" -Raw | ConvertFrom-Json
$recorded = [Text.Json.JsonDocument]::Parse((Get-Content "$PSScriptRoot/fixtures/replies.json" -Raw)).RootElement.GetProperty('replies')

function Check($Name, $Wrong) { $Wrong = @($Wrong | Where-Object { $_ }); if ($Wrong) { $script:failed++; "FAIL $Name"; $Wrong | Select-Object -First 8 | ForEach-Object { "       $_" } } else { "PASS $Name" } }

# What is missing from a reply, or of another type than recorded. More than was recorded is fine.
function Compare-Shape($Want, $Got, [string]$At = 'reply') {
  $kind = { param($e) switch ("$($e.ValueKind)") { 'True' { 'Boolean' } 'False' { 'Boolean' } default { $_ } } }
  $w = & $kind $Want; $g = & $kind $Got
  if ($w -in 'Null', 'Undefined') { return }
  if ($w -ne $g) { return "$At is $g, was $w" }
  if ($w -eq 'Object') {
    foreach ($p in $Want.EnumerateObject()) { $v = [Text.Json.JsonElement]::new(); if ($Got.TryGetProperty($p.Name, [ref]$v)) { Compare-Shape $p.Value $v "$At.$($p.Name)" } else { "$At.$($p.Name) is gone" } }
  } elseif ($w -eq 'Array' -and $Want.GetArrayLength()) {
    if (-not $Got.GetArrayLength()) { return "$At is empty" }
    $n = 0; foreach ($e in $Got.EnumerateArray()) { Compare-Shape $Want[0] $e "$At[$n]"; $n++ }
  }
}

# ---- The stand-in, on pipes nobody else has ----

$home_ = Join-Path ([IO.Path]::GetTempPath()) "winmakase-contract-$PID"; New-Item -ItemType Directory -Force "$home_/run", "$home_/home" | Out-Null
$i = [Diagnostics.ProcessStartInfo]::new((Resolve-Path $Hypr).Path); '--mock', '1', '--no-keys', '--log', "$home_/hypr.log" | ForEach-Object { $i.ArgumentList.Add($_) }
$i.UseShellExecute = $false; $i.CreateNoWindow = $true
$posix = { param($p) '/' + $p.Substring(0, 1).ToLower() + $p.Substring(2).Replace('\', '/') }
$i.Environment['HOME'] = & $posix "$home_\home"; $i.Environment['XDG_CONFIG_HOME'] = & $posix "$home_\home\.config"; $i.Environment['XDG_STATE_HOME'] = & $posix "$home_\home\.local\state"
$i.Environment['OMARCHY_PATH'] = & $posix (Resolve-Path $Omarchy).Path
$i.Environment['XDG_RUNTIME_DIR'] = "$home_\run".Replace('\', '/'); $i.Environment['HYPRLAND_INSTANCE_SIGNATURE'] = 'contract'; $i.Environment['WINMAKASE_HYPR_TRACE'] = '1'
$pipes = "$($i.Environment['XDG_RUNTIME_DIR'])/hypr/contract"

# As the shell's client does it: connect, write, read until the stand-in closes the pipe.
function Ask([string]$Request) {
  $pipe = [IO.Pipes.NamedPipeClientStream]::new('.', "$pipes/.socket.sock", 'InOut', 'Asynchronous')
  try {
    $pipe.Connect(3000); $pipe.Write([Text.Encoding]::UTF8.GetBytes($Request)); $all = [IO.MemoryStream]::new()
    if (-not $pipe.CopyToAsync($all).Wait(5000)) { throw "no end to the reply to '$Request' after 5 s" }
    [Text.Encoding]::UTF8.GetString($all.ToArray())
  } finally { $pipe.Dispose() }
}
$heard = [Collections.Generic.List[string]]::new()
function Listen { while ($script:line.IsCompleted -and $null -ne $script:line.Result) { $heard.Add($script:line.Result); $script:line = $events.ReadLineAsync() } }
# Which of these events did not come within 3 s, in this order.
function Missing([string[]]$Want) {
  $w = [Diagnostics.Stopwatch]::StartNew()
  do { Listen; $n = 0; foreach ($e in $heard) { if ($n -lt $Want.Count -and $e -eq $Want[$n]) { $n++ } }; if ($n -eq $Want.Count) { return }; Start-Sleep -Milliseconds 10 } while ($w.ElapsedMilliseconds -lt 3000)
  "'$($Want[$n])' did not come$(if ($n) { " after '$($Want[$n - 1])'" }). Heard: $($heard -join ' | ')"
}

# On somebody's desktop: a stand-in that fails to start must not put a dialog there.
Add-Type -Namespace Win -Name Errors -MemberDefinition '[DllImport("kernel32")] public static extern uint GetErrorMode(); [DllImport("kernel32")] public static extern uint SetErrorMode(uint m);'; $null = [Win.Errors]::SetErrorMode([Win.Errors]::GetErrorMode() -bor 3)
$process = [Diagnostics.Process]::Start($i); $eventPipe = $null
try {
  $eventPipe = [IO.Pipes.NamedPipeClientStream]::new('.', "$pipes/.socket2.sock", 'In', 'Asynchronous')
  try { $eventPipe.Connect(8000) } catch { throw "the stand-in opened no pipes$(if ($process.HasExited) { " and exited with $($process.ExitCode)" })" }
  $events = [IO.StreamReader]::new($eventPipe); $script:line = $events.ReadLineAsync()

  # ---- The session ----

  $name = $null
  foreach ($step in $session.steps) {
    $ask = $step.ask; $heard.Clear()
    if ($ask -like 'winmakase/screens*') { $name = ($ask.Substring(18) | ConvertFrom-Json)[0].name }
    $reply = Ask $ask
    $parts = if ($ask.StartsWith('[[BATCH]]')) { , @($ask.Substring(9).Split(';').Trim()) } else { , @($ask) }
    $answers = if ($parts.Count -gt 1) { $reply.Split("`n`n`n") } else { , @($reply) }
    if ($ask -match '^(dispatch|reload|winmakase/screens)') {
      # Events that name what the order was about: the workspace, or the shortcut.
      $about = if ($ask -match 'focus\((\d+)') { "^(workspacev2|createworkspacev2|focusedmon)>>(.*,)?$($Matches[1])\b" } elseif ($ask -match 'global\("(.+?)"') { "^globalshortcut>>$([regex]::Escape($Matches[1]))," } else { '^configreloaded>>' }
      $want = @($step.events | Where-Object { $_ -match $about })
      Check "$ask$(if ($want) { ", then $($want.Count) event(s)" })" @($(if ($reply -ne 'ok') { "said '$reply'" }), $(if ($want) { Missing $want }))
      continue
    }
    $wrong = if ($answers.Count -ne $parts.Count) { "$($answers.Count) answers to $($parts.Count) questions" } else {
      foreach ($n in 0..($parts.Count - 1)) {
        $want = [Text.Json.JsonElement]::new(); if (-not $recorded.TryGetProperty($parts[$n], [ref]$want)) { "no recorded answer to $($parts[$n])"; continue }
        if ("$($want.ValueKind)" -eq 'String') { if ([bool]$want.GetString() -ne [bool]$answers[$n] -or $answers[$n] -match '^(unknown request|error)') { "said '$($answers[$n])', was '$($want.GetString())'" }; continue }
        try { $got = [Text.Json.JsonDocument]::Parse($answers[$n]).RootElement } catch { "not JSON: $($answers[$n])"; continue }
        Compare-Shape $want $got $parts[$n]
      }
    }
    Check $ask $wrong
  }

  # ---- Names, contract C3 ----

  # On a real desk a screen has a name of its own, which the recording's did not. This request is the shell's with one filled in.
  function Names { $m = (Ask 'j/monitors' | ConvertFrom-Json); $w = (Ask 'j/workspaces' | ConvertFrom-Json); $c = (Ask 'j/clients' | ConvertFrom-Json)
    if (@($m.name) -ne $name) { "monitors go by $($m.name -join ', '), the shell calls it $name" }
    $w | Where-Object { $_.monitor -notin $m.name } | ForEach-Object { "workspace $($_.id) is on '$($_.monitor)', which is no monitor" }
    $m | Where-Object { $_.activeWorkspace.id -notin $w.id } | ForEach-Object { "$($_.name) shows workspace $($_.activeWorkspace.id), which is not listed" }
    $c | Where-Object { $_.workspace.id -notin $w.id } | ForEach-Object { "window $($_.address) is on workspace $($_.workspace.id), which is not listed" } }
  Check 'everything goes by the name the shell gave the screen' (Names)
  $screens = @(@($session.steps.ask | Where-Object { $_ -like 'winmakase/screens*' })[0].Substring(18) | ConvertFrom-Json); $old = $screens[0].name; $name = $screens[0].name = 'Some Monitor'; $heard.Clear()
  Check 'a screen with a name of its own' @($(if (($r = Ask "winmakase/screens $(ConvertTo-Json $screens -Compress)") -ne 'ok') { "said '$r'" }), (Names))
  $added = { $heard | Where-Object { $_ -like "monitoraddedv2>>*,$name,*" } }; $w = [Diagnostics.Stopwatch]::StartNew(); while (-not (& $added) -and $w.ElapsedMilliseconds -lt 3000) { Listen; Start-Sleep -Milliseconds 10 }
  Check 'and the shell hears of the new name before the old one goes' $(if (-not (& $added)) { "no monitoraddedv2 for $name. Heard: $($heard -join ' | ')" } else { Missing @(@(& $added)[0], "monitorremoved>>$old") })
  if ($process.HasExited) { Check 'the stand-in is still running' "exit code $($process.ExitCode)" }
} catch { Check 'the replay ran to its end' "$_" }
finally {
  if ($eventPipe) { $eventPipe.Dispose() }
  if (-not $process.HasExited) { $process.Kill(); $process.WaitForExit(3000) | Out-Null }
}
"$($failed ? "FAIL, $failed wrong" : 'PASS') in $([math]::Round($clock.Elapsed.TotalSeconds, 1)) s: the stand-in $Hypr against $($session.from.run)$(if ($failed) { ". Its log: $home_\hypr.log" })"
if (-not $failed) { [IO.Directory]::Delete($home_, $true) }
exit ($failed ? 1 : 0)
