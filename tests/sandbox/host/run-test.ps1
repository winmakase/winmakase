#Requires -Version 7
# What run.ps1 says when a set can't be laid out: before there is a ticket if it can be seen, and otherwise in the result, by its real reason. And whose a machine is that a run left up. A pretend lab, a pretend PC, nothing starts.  pwsh -File tests/sandbox/host/run-test.ps1
$ErrorActionPreference = 'Stop'; $t = "$([IO.Path]::GetTempPath())run-$PID"; $lab = "$t/lab"; $rig = "$t/tests/sandbox"; $bad = 0; $n = 0
function Lay([string]$File, [string]$Text = $File) { $null = [IO.Directory]::CreateDirectory((Split-Path "$t/$File")); [IO.File]::WriteAllText("$t/$File", $Text) }
function So([string]$What, [bool]$Ok, [string]$Said) { $script:n++; if (-not $Ok) { $script:bad++; "RED   $($What): $Said" } }
function Run([string[]]$More, [string]$As = 'me') {
  $i = [Diagnostics.ProcessStartInfo]::new([Environment]::ProcessPath); foreach ($a in @('-NoProfile', '-File', "$rig/run.ps1", '-Scenario', 'x', '-Place', 'vm', '-As', $As, '-Trunk', '-WaitMinutes', '0', '-Lab', $lab) + $More) { $i.ArgumentList.Add($a) }; $i.CreateNoWindow = $i.RedirectStandardOutput = $i.RedirectStandardError = $true
  $p = [Diagnostics.Process]::Start($i); $err = $p.StandardError.ReadToEndAsync(); $said = $p.StandardOutput.ReadToEnd() + $err.Result; $p.WaitForExit(); @{ said = $said; code = $p.ExitCode; ticket = Test-Path "$lab/box-vm/queue" }
}
try {
  foreach ($f in Get-ChildItem "$PSScriptRoot/..", $PSScriptRoot -Filter *.ps1 -File) { $to = "$rig/$([IO.Path]::GetRelativePath("$PSScriptRoot/..", $f.FullName))"; $null = [IO.Directory]::CreateDirectory((Split-Path $to)); [IO.File]::Copy($f.FullName, $to) }
  Lay 'tests/sandbox/host/box-hyperv.ps1' "function Place-Closed { }; function Place-Away { }; function Boxes { }; function Place-Name { 'nowhere' }; function End-Box(`$Id) { }; function Reset-Box { throw 'this pretend PC has no machine. Close it first' }"; Lay 'tests/sandbox/scenarios/x.ps1' "Check 'one' `$true"
  $kit = 'artifacts/port/qs/bin/quickshell.exe', 'artifacts/cmds/winmakase-omarchy.exe', 'artifacts/omarchy/a', 'artifacts/zip-next/a.zip', 'zip/standins/a', 'zip/tools/a', 'zip/fonts/a', 'artifacts/ZIP.txt'; $noren = 'artifacts/noren/winmakase-hypr.exe'
  foreach ($f in $kit + $noren) { Lay "lab/artifacts/rig/sets/whole/$f" }; foreach ($f in $kit) { Lay "lab/artifacts/rig/sets/bare/$f" }; foreach ($f in @($kit[0..1]) + $noren) { Lay "lab/artifacts/rig/sets/no-zip/$f" }; Lay 'lab/artifacts/tiler/desk-1/winmakase-hypr.exe'
  $its = (Get-FileHash "$lab/artifacts/rig/sets/whole/$noren").Hash.Substring(0, 16)
  foreach ($c in @('a -Noren beside a kit that has its own', "no ticket: .*-Noren desk-1 would be passed over: winmakase-hypr\.exe $its would run", @('-Set', 'whole', '-Noren', 'desk-1')), @('a kit without its Noren', 'no ticket: the set bare lacks artifacts/noren/winmakase-hypr\.exe', @('-Set', 'bare')),
    @('and a -Noren beside it', 'no ticket: .*-Noren desk-1 would be passed over: and its artifacts/noren is not there', @('-Set', 'bare', '-Noren', 'desk-1')), @('a Noren that would not be laid out', 'no ticket: the set no-zip has a Noren', @('-Set', 'no-zip'))) {
    $r = Run $c[2]; So $c[0] ($r.code -eq 3 -and $r.said -match $c[1] -and -not $r.ticket) "exit $($r.code), a ticket: $($r.ticket), $($r.said)"
  }
  # The lab has no artifacts/port/standins, so prepare.ps1 throws. What an older turn left in the kit is there, as it always is.
  Lay 'lab/box-vm/kit/scenarios/x.ps1'; Lay 'lab/box-vm/kit/rig/rig.ps1'; $r = Run @(); $f = @(Get-ChildItem "$lab/out/x-*/result.json")[0]; $j = if ($f) { Get-Content $f -Raw | ConvertFrom-Json }
  So 'the real reason is the result''s' ($r.code -eq 3 -and $j.notResult -match 'Cannot find path .*standins.* does not exist\. \(prepare\.ps1, line \d+\)$' -and "$($j.ran)" -match 'standins') "exit $($r.code), $($j ? $j.notResult : 'no result'), $($r.said)"
  So 'and the last line''s' (@($r.said.Trim() -split '\r?\n')[-1] -match 'no Sandbox came up in this turn, as .*standins') $r.said
  # A machine that somebody's run opened and never closed. On 26 December one that was ended before its first scenario began held lane2's lane for twelve minutes, until its owner was asked to close it. The place's own file, on a pretend machine.
  Lay 'tests/sandbox/prepare.ps1' "[pscustomobject]@{ scenarios = @('x'); version = 'one'; omarchy = 'aaaaaaaa' }"
  Lay 'tests/sandbox/host/box-hyperv.ps1' ([IO.File]::ReadAllText("$PSScriptRoot/box-hyperv.ps1") + @'

function Place-Closed { }; function Wait-Place { }; function Use-Box { $true }; function Box-Ready { $true }
function Kit-Key { 'this kit' }
function Machine([string]$Word, [hashtable]$With) {
  $up = "$Lab/up"; $made = @{ name = 'a pretend machine' }
  switch ($Word) { 'state' { @{ state = (Test-Path $up) ? 'Running' : 'Off'; made = $made } } 'back' { [IO.File]::WriteAllText($up, ''); @{ runs = 1; answers = 1; busy = 1; kept = (Test-Path "$Lab/kept") -and [IO.File]::ReadAllText("$Lab/kept") -eq "$($With.for)" } } 'keep' { [IO.File]::WriteAllText("$Lab/kept", $With.for); 1 } 'off' { [IO.File]::Delete($up) } }
}
function Put-Box { if (Test-Path "$Lab/dies") { [Diagnostics.Process]::GetCurrentProcess().Kill() } }
function Start-InBox { 1 }; function Box-Has { $true }; function Box-Ended { $true }
function Take-Box($Id, [string]$To) { $null = [IO.Directory]::CreateDirectory($To); $none = Test-Path "$Lab/none"; foreach ($f in @('done.txt', ''), @('run.txt', 'scenario x, kit one'), @('checks.json', $(if ($none) { '{ "checks": [{ "name": "set-up: one", "pass": false, "value": "" }], "notes": [], "notResult": "set-up: one" }' } else { '{ "checks": [{ "name": "one", "pass": true, "value": "" }], "notes": [] }' }))) { [IO.File]::WriteAllText("$To/$($f[0])", $f[1]) } }
'@)
  Lay 'lab/dies' ''; $r = Run @(); So 'set-up: a run was ended with its machine open' ((Test-Path "$lab/up") -and $r.code -ne 0) "exit $($r.code), $($r.said)"
  [IO.File]::Delete("$lab/dies"); $r = Run @() 'you'; So 'the next builder doesn''t wait for it' ($r.code -eq 0 -and $r.said -notmatch 'has to close it') "exit $($r.code), $($r.said)"
  $r = Run @('-Keep'); So 'set-up: one that is kept is still up' ((Test-Path "$lab/up") -and $r.code -eq 0) "exit $($r.code), $($r.said)"
  $r = Run @() 'you'; So 'and waits for its owner' ($r.code -ne 0 -and $r.said -match 'has to close it') "exit $($r.code), $($r.said)"
  $r = Run @(); So 'who goes on in it' ($r.code -eq 0 -and $r.said -match 'reusing Sandbox') "exit $($r.code), $($r.said)"
  # A gate keeps its machine from one of its turns to the next, and only while the next one waits in the lane.
  $g = @('-Gate', 'g'); $next = "$lab/box-vm/queue/2-1-gate"; $r = Run $g; So 'a gate with nothing behind it closes its machine' ($r.code -eq 0 -and -not (Test-Path "$lab/up")) "exit $($r.code), $($r.said)"
  So 'and its first one kept the kit as a checkpoint' ($r.said -match 'kept it as a checkpoint') $r.said
  [IO.File]::WriteAllText($next, 'x'); $r = Run $g; So 'one whose next ticket waits keeps it' ($r.code -eq 0 -and (Test-Path "$lab/up")) "exit $($r.code), $($r.said)"
  $r = Run $g; So 'and goes on in it' ($r.code -eq 0 -and $r.said -match 'reusing Sandbox' -and (Test-Path "$lab/up")) "exit $($r.code), $($r.said)"
  $o = "$lab/box-vm/owner.json"; $was = [IO.File]::ReadAllText($o) | ConvertFrom-Json; $was.born = [DateTime]::UtcNow.AddMinutes(-46).ToString('o'); [IO.File]::WriteAllText($o, (ConvertTo-Json $was)); $r = Run $g; So 'unless that Windows would end itself on the way' ($r.code -eq 0 -and $r.said -match 'closing Sandbox .*: it runs since 46 minutes' -and (Test-Path "$lab/up")) "exit $($r.code), $($r.said)"
  $r = Run ($g + '-Fresh'); So 'or it wants a new one, which has the kit in it' ($r.code -eq 0 -and $r.said -match 'closing Sandbox .*: this run wants a new one' -and $r.said -match 'its checkpoint with this kit' -and $r.said -notmatch 'kept it as a checkpoint') "exit $($r.code), $($r.said)"
  # A window of Windows' own that nobody could close lay over the desktop on 26 December, and three scenarios after it had no result in the same Windows.
  Lay 'lab/none' ''; $r = Run $g; So 'set-up: one that has no result' ($r.code -eq 3 -and $r.said -match 'NOT A RESULT x') "exit $($r.code), $($r.said)"; [IO.File]::Delete("$lab/none")
  So 'after which nobody goes on in that Windows' (-not (Test-Path "$lab/up")) $r.said; $r = Run $g; So 'and the next one has a new one' ($r.code -eq 0 -and $r.said -notmatch 'reusing Sandbox') "exit $($r.code), $($r.said)"
  [IO.File]::Delete($next); $r = Run @() 'you'; So 'and nobody waits for a gate that is gone' ($r.code -eq 0 -and $r.said -match 'closing Sandbox .*: the gate has no more to run here') "exit $($r.code), $($r.said)"
} finally { foreach ($f in [IO.Directory]::GetFiles($t, '*', 'AllDirectories')) { [IO.File]::Delete($f) }; foreach ($d in [IO.Directory]::GetDirectories($t, '*', 'AllDirectories') | Sort-Object Length -Descending) { [IO.Directory]::Delete($d) }; [IO.Directory]::Delete($t) }
if ($bad) { "$bad of $n not so"; exit 1 }; "what run.ps1 says of a set that can't be laid out, and whose a machine is that was left up: $n as they should be"
