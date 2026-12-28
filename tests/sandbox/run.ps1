#Requires -Version 7
<#
.SYNOPSIS
Runs scenarios in a Windows of their own on another PC, and comes back with pass (exit 0), fail (exit 1) or not comparable (exit 2: nothing red, but a time was missed while that Windows was slow) and the evidence.
Exit 3 is NOT A RESULT: a scenario's own set-up failed (a check named "set-up: ...", or throw "NOT A RESULT: why"), or the scenario can't be read. It says nothing about a build,
the scenario ended at that point, and a turn that gave nothing else is given back: mend it and run it again, and you are where you were in the line.
.EXAMPLE
pwsh -File tests/sandbox/run.ps1 -Place lane2 -Scenario shell -As port
.EXAMPLE
pwsh -File tests/sandbox/run.ps1 -Place vm -Scenario port,port-icons,port-flash -As port -Fresh
.EXAMPLE
pwsh -File tests/sandbox/run.ps1 -Place vm -Stop
#>
param(
  [string[]]$Scenario,           # one, or several with commas: they share one Sandbox and one turn, and each gets a result of its own
  [switch]$Stop,                 # close the Sandbox you left up with -Keep, and nothing else
  [switch]$Keep,                 # leave the Sandbox up for your own next run, which then starts in seconds, unless somebody else waits: only you can close it
  [switch]$Fresh,                # start in a new Sandbox, even if you left one up
  [string]$As = (Get-Location).Path, # who you are: turns go round by it, and a Sandbox is only ever used again or closed by the one who started it
  [switch]$Loaded,               # the scenario runs while 8 of the guest's processors are kept busy; red by name if they weren't
  [switch]$Person,               # with -Place vm: the kit's programs run as they do for somebody at his own desk, without an administrator's rights, above one window that has them (guest/person.ps1)
  [int]$TimeoutMinutes = 8,      # for each scenario, 45 at most, which is also the most that several get together in one turn
  [int]$WaitMinutes = 240,       # for the lock, or for somebody else's Sandbox to be closed
  [string]$Place,                # one of The-Lanes in host/lanes.ps1. vm, vm2 and on: a virtual machine of our own on another PC, with a line of its own: LAB/box-vm has its queue and its first.txt. lane1, lane2: a Windows Sandbox on that PC, LAB/box-lane1 and so on. Each is closed unless its host/broker.ps1 runs. The PC that somebody works at while he waits is none
  [switch]$ThroughPause,         # with -Place vm, for whoever mends that lane: his own run goes although paused.txt holds everybody else, and only when it is green does the lane open
  [long]$Since, [int]$Lost,      # the rig's own, for a run that waits again because the other PC went away under it: when it first came, and how often that has happened
  [string]$Asked,                # the rig's own too, for every run that waits again: what its scenarios were when they first came, name=sum
  [string]$Noren,                # which of the tiler's builds, by its folder in artifacts/tiler. It is C:\t\noren in there
  [string]$Set,                  # another shell and commands than the published ones: a folder in artifacts/rig/sets
  [switch]$Trunk,                # a scenario that lies here and in its builder's folder too is taken from here, with the helpers beside it, as a gate does. Otherwise his own copy runs
  [string]$Gate,                 # gate.ps1's own: the name of the gate that this run is part of. Its tickets go before all others but the coordinator's word, and take no turn from anybody
  [string]$Lab = (& "$PSScriptRoot/host/lab.ps1")
)
$ErrorActionPreference = 'Stop'
$names = @($Scenario -split ',' | ForEach-Object Trim | Where-Object { $_ }); $turnMinutes = 45 <# the machine's Windows, never activated, ends itself 52 minutes after going back to the checkpoint #>; $TimeoutMinutes = [math]::Min($TimeoutMinutes, $turnMinutes)
. "$PSScriptRoot/host/lanes.ps1"; if ($Place -notin (The-Lanes)) { Write-Host "Say where: -Place and one of $((The-Lanes) -join ', ')"; exit 3 }
if ($Set -and -not ($Set -match '^[\w-]+$' -and (Test-Path "$Lab/artifacts/rig/sets/$Set/artifacts"))) { throw "there is no set $Lab/artifacts/rig/sets/$Set" }
if ($Person -and (Lane-Kind $Place) -ne 'machine') { throw '-Person needs the machine with a second account, -Place vm: in a Sandbox everybody has all rights' }; if ($Loaded -and -not $PSBoundParameters.ContainsKey('TimeoutMinutes')) { $TimeoutMinutes = $turnMinutes }
if ($Noren -and -not ($Noren -match '^desk-[\w-]+$' -and (Test-Path "$Lab/artifacts/tiler/$Noren/winmakase-hypr.exe"))) { throw "say which build of Noren: -Noren desk-<commit>, a folder in $Lab/artifacts/tiler with winmakase-hypr.exe in it" }
if ($Gate) { $As = 'gate'; $Trunk = $true; $standsOnce = @{} }
$boxDir = "$Lab/box-$Place"
. "$PSScriptRoot/host/box-hyperv.ps1"
. "$PSScriptRoot/host/scenarios.ps1"

function Say($Text) { "$((Get-Date).ToString('HH:mm:ss')) $Text" }
if (-not $Stop -and ($wrong = Set-Wrong $Lab $Set $Noren)) { Say "no ticket: $wrong"; exit 3 }

# Who started the Sandbox that is up, and what speaks against another scenario in it. Each scenario begins by writing down that it never wrote
# its end, and takes that back when it has, so a run that was stopped or cut leaves it there.
# For a file that others read while the lane works: swapped in whole, and tried again while somebody has the old one open. A reader ended a turn once.
function Write-Whole([string]$File, [string]$Text) {
  $new = "$File.$PID.new"; [IO.File]::WriteAllText($new, $Text); $until = [DateTime]::UtcNow.AddSeconds(10)
  while ($true) { try { [IO.File]::Move($new, $File, $true); return } catch { if ([DateTime]::UtcNow -gt $until) { [IO.File]::Delete($new); throw "$File can't be written, somebody has had it open for 10 s: $_" }; Start-Sleep -Milliseconds 50 } }
}
# A limit that was missed while this PC was slower than at its best in the run is neither green nor red: its pass is null, and so is that of a run with nothing red.
# A red check that is not about the scenario's own ground keeps the run red, whatever came after it.
function Not-A-Result($Said, $Checks) { [bool]$Said.notResult -and -not @($Checks | Where-Object { $false -eq $_.pass -and $_.name -notmatch '^set-up\b|^the scenario ran to its end$' }).Count }
function Word-For($Pass) { if ($null -eq $Pass) { 'NOT COMPARABLE' } elseif ($Pass) { 'PASS' } else { 'FAIL' } }
function Worse([int]$A, [int]$B) { if ($A -eq 1 -or $B -notin 0, 2, 3) { 1 } else { [math]::Max($A, $B) } }
# A result as its caller reads it.
function Show-Result($R, [string]$Verdict, [string]$In) {
  $R.checks | ForEach-Object { '{0} {1}: {2}' -f (Word-For $_.pass), $_.name, $_.value }; $R.notes | ForEach-Object { 'NOTE {0}: {1}' -f $_.name, $_.value }
  Say "$Verdict $($R.scenario)$($R.host.loaded ? ', loaded,' : '')$($R.host.person ? ', as a person,' : '') in $($R.host.seconds) s, results in $In"
}
# The other side of it. Nothing, if there is no such file.
function Read-Whole([string]$File) {
  $until = [DateTime]::UtcNow.AddSeconds(10)
  while ($true) { try { $r = [IO.StreamReader]::new([IO.FileStream]::new($File, 'Open', 'Read', 'ReadWrite, Delete')); try { return $r.ReadToEnd().Trim() } finally { $r.Dispose() } } catch [IO.FileNotFoundException] { return } catch { if ([DateTime]::UtcNow -gt $until) { throw }; Start-Sleep -Milliseconds 50 } }
}
# Until its run has ended and left it up on purpose it is nobody's: a run can be ended at any moment, and nobody waits for an owner who isn't there any more.
$open = 'its run ended without closing it'
$born = [DateTime]::UtcNow; $endsItself = (Lane-Kind $Place) -eq 'machine' # since when the Windows of this turn runs, and whether it ends itself: after 52 minutes, so what runs in one, in however many turns, has 45
function Used($Id, [string]$Spoilt) { Write-Whole $ownerPath (ConvertTo-Json @{ id = $Id; who = $As; used = [DateTime]::UtcNow.ToString('o'); born = $born.ToString('o'); kit = $(if ($put -eq $Id) { "$($kit.forGate)" }); spoilt = $Spoilt }) }
# Who waits for a Sandbox of their own, as they wrote it down.
function Aside { foreach ($f in [IO.Directory]::GetFiles($asides)) { try { $r = [IO.StreamReader]::new([IO.FileStream]::new($f, 'Open', 'Read', 'ReadWrite, Delete')); $r.ReadToEnd(); $r.Dispose() } catch [IO.IOException] { } } }
function Whose($Id) { $o = Read-Whole $ownerPath; if ($o) { $o = $o | ConvertFrom-Json }; if ($o -and $o.id -eq $Id) { $o } }
function Owner($Id) { (Whose $Id).who ?? 'somebody unknown' }
# On the other PC one that nobody can go on in belongs to whoever has the turn. The PC may have restarted under its run, and it goes back to its checkpoint anyway.
function Mine($Id) { (Owner $Id) -eq $As -or [bool](Spoilt $Id) }
# Why nothing more may run in this Sandbox of one's own, or nothing.
# A gate's is kept while its next ticket waits in this lane, and no longer: a ticket is gone when its process is, however that ended.
function Spoilt($Id) { $o = Whose $Id; if ($null -eq $o.spoilt) { 'nobody wrote down how its last scenario ended' } elseif ($o.spoilt) { $o.spoilt } elseif ($o.who -eq 'gate' -and -not @(Tickets | Where-Object who -eq 'gate')) { 'the gate has no more to run here' } else { '' } }
function Stop-Box($Id) {
  if (-not (Mine $Id)) { throw "Sandbox $Id was started by $(Owner $Id), who has to close it (run.ps1 -Stop)" }
  End-Box $Id
  Remove-Item $record, $ownerPath -ErrorAction SilentlyContinue
}

# Moves what a run wrote out of the folder that the Sandbox sees, so that it isn't kept twice. What somebody still has open is copied.
function Take([string]$From, [string]$To) {
  foreach ($f in [IO.Directory]::GetFiles($From, '*', 'AllDirectories')) {
    $t = "$To$($f.Substring($From.Length))"; $null = [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($t))
    try { [IO.File]::Move($f, $t, $true) } catch { [IO.File]::Copy($f, $t, $true) }
  }
}
# Starts a scenario in the guest and returns what it wrote.
function Run-Scenario([string]$Name, [string]$guest, [double]$Minutes) {
  $run = Split-Path $guest -Leaf
  $how = "$($Loaded ? ' -Loaded' : '')$($Person ? ' -Person' : '')"; $started = Start-InBox $id $run $Name $how
  Say "running $Name" | Out-Host
  $until = (Get-Date).AddMinutes($Minutes); $part = 1; $notBack = ''
  while (-not (Box-Has "$guest/done.txt") -and (Get-Date) -lt $until) {
    if ((Box-Ended $started) -and $part -eq 1 -and (Box-Has "$guest/restart.txt")) {
      try { Say "restarted Windows in there, and somebody is signed in again after $(Restart-Box $id $run $Name) s" | Out-Host } catch { $null = Machine 'state' <# the other PC itself is there #>; $notBack = "$_"; break }
      $part = 2; $started = Start-InBox $id $run $Name "$how -Part 2"; continue
    }
    if (Box-Ended $started) { break } # the guest's side ended, whether or not it wrote a result
    Start-Sleep -Milliseconds 200
  }
  if ($notBack) { return @{ checks = @([ordered]@{ name = 'Windows came back after its restart, with somebody signed in'; pass = $false; value = $notBack }); notes = @() } }
  Take-Box $id $guest
  $said = if (Test-Path "$guest/checks.json") { Get-Content "$guest/checks.json" -Raw | ConvertFrom-Json } else { @{ checks = @(); notes = @() } }
  if (-not (Test-Path "$guest/done.txt")) {
    $why = (Box-Ended $started) ? 'it stopped without a result, see run.txt' : "no result after $([math]::Round($Minutes, 1)) minutes"; $told = try { [IO.File]::ReadAllLines("$guest/run.txt") } catch { }
    # Before that line the rig in there is still at its own work, and nothing of the build has run.
    if ($part -eq 1 -and -not @($told -match '^scenario \S+, kit ')) { return @{ checks = @([ordered]@{ name = 'set-up: the rig in there comes as far as the scenario'; pass = $false; value = "$why. Its last word: $(@($told | Where-Object { $_.Trim() -and $_ -notmatch '^\*+$' })[-1])" }); notes = @(); notResult = "the rig in there did not come as far as the scenario: $why" } }
    $last = "Its last word: $(@($told | Where-Object { $_.Trim() -and $_ -notmatch '^\*+$|^(Windows PowerShell transcript end|End time: )' })[-1])"
    if (Box-Ended $started) { $said.checks = @($said.checks) + [ordered]@{ name = 'the scenario ran to its end'; pass = $false; value = "$why. $last" }; $said.notResult = "the scenario's own program stopped without a result. $last" }
    else { $said.checks = @($said.checks) + [ordered]@{ name = 'the guest finished'; pass = $false; value = "$why. $last" } }
  }
  elseif (-not $said.notResult -and ($errors = @(Unhandled ([IO.File]::ReadAllText("$guest/run.txt")))) -and -not @($said.checks | Where-Object { -not $_.pass })) { $said.notResult = "the scenario went on after $($errors.Count) error$($errors.Count -gt 1 ? 's' : '') that nobody handled: $($errors[0])" } # a green after that says little
  elseif (-not $said.checks -and -not $said.notResult -and -not $said.startOver) { $said.checks = @([ordered]@{ name = 'checked something'; pass = $false; value = 'the scenario made no checks' }) }
  $said
}

# Our commands are windowed programs. PowerShell waits for one only in front of a pipe: without it, also in $x = & ..., there is
# no output and no exit code, and the scenario goes on while the command is still at work. The lines where that happens.
function Unwaited([string]$File) {
  $calls = [Management.Automation.Language.Parser]::ParseFile($File, [ref]$null, [ref]$null).FindAll({ param($n) $n -is [Management.Automation.Language.CommandAst] }, $true)
  $calls | Where-Object { "$($_.CommandElements[0])" -match '\\t\\(cmds|hypr)\\[\w-]+\.exe\W?$' -and "$($_.CommandElements[0])" -notmatch 'hyprctl' -and $_.Parent.PipelineElements[-1] -eq $_ } | ForEach-Object { $_.Extent.StartLineNumber } | Select-Object -Unique
}

# What keeps Windows PowerShell 5.1, which it runs in, from reading a scenario. Nothing, if it can.
function Unreadable([string]$File) { (& "$env:WINDIR/System32/WindowsPowerShell/v1.0/powershell.exe" -NoProfile -ExecutionPolicy Bypass -File "$PSScriptRoot/host/parses.ps1" $File) -join '; ' }

# ---- The lock ----
# Whoever has the file open for writing has the Sandbox. Windows closes it when a process dies, so a crashed run
# never blocks the next one, and a turn ends well before 20 minutes. Those who wait each have a ticket file, open and
# named after the time they came and who they are, which goes with them. Nobody goes on in somebody else's Sandbox:
# its windows and clean-up steps would be met in there. Windows allows only one, so whoever finds one keeps the
# front of the line until its owner has closed it, and lets only the owner by; -Keep keeps nothing while anybody else waits.
$lockPath = "$boxDir/place.lock"; $record = "$boxDir/sandbox.txt"; $ownerPath = "$boxDir/owner.json"; $turnsPath = "$boxDir/turns.json"; $lock = $null; $told = $false
if (-not $names -and -not $Stop) { throw 'Name a -Scenario, or use -Stop' }
New-Item -ItemType Directory -Force "$boxDir/out", "$Lab/out" | Out-Null
$owners = [ordered]@{}; $were = @{}
foreach ($name in $names) {
  # Nobody can sign back in to a locked Sandbox, so such a scenario gets one of its own that closes afterwards.
  # What can be known now is said now, and not after hours in the line.
  $script = The-Scenarios $PSScriptRoot $Lab $Trunk $name
  if (@($script.files).Count -ne 1) { Say $(if ($script.twice) { "two scenarios are called $name, so neither can run: $(@($script.twice[0].Group.FullName) -join ' and ')" } else { "there is no scenario called $name, neither here nor in $Lab/artifacts/*/scenarios" }); exit 3 }
  $script = @($script.files)[0]; $owners[$script.Directory.Parent.FullName] += @($name); if ($wrong = Unreadable $script.FullName) { Say "$name can't be read by Windows PowerShell 5.1, so it does not queue: $wrong"; exit 3 }
  $text = if ($script) { Get-Content $script -Raw; foreach ($l in Unwaited $script) { Say "$name, line ${l}: nothing waits for this command, and its output and exit code are lost. Put | Out-Null or | Out-String behind it" | Out-Host } }
  $locks = $text -match '^#[^\n]*\blocks Windows\b'
  if ($not = Not-On $Place $name $text (@(Get-ChildItem "$($script.Directory.Parent.FullName)/guest" -Recurse -Include *.ps1, *.psm1, *.cmd -File -ErrorAction SilentlyContinue | ForEach-Object { [IO.File]::ReadAllText($_.FullName) }) -join "`n")) { Say $not; exit 3 }
  if (Lacks-Noren $text ($Noren -or (Has-Zip $Lab $Set))) { Say "$name is about Noren, by its own head, and this run would have none: $(Set-Kind $Lab $Set $Noren). Name the set of a kit's zip, or a build with -Noren"; exit 3 }
  $were[$name] = try { Origin $PSScriptRoot $Lab $script.FullName } catch { @{ trouble = "$_" } }; if ($Asked) { $were[$name].sum = @($Asked -split ',' | Where-Object { $_ -like "$name=*" })[0] -replace '^.*=' }
  if ($locks -and $Keep) { Say "$name locks Windows, and nobody can sign back in: run it without -Keep"; exit 1 }
  if ($locks -and $names.Count -gt 1) { Say "$name locks Windows, and nobody can sign back in: run it by itself"; exit 1 }
  if ($locks) { $Fresh = $true }; if ($Gate) { $Keep = -not ($locks -or $Person) }
}
# What an owner wants looked at before his scenarios wait for hours: before-queueing.ps1 beside his folder scenarios, if there is one. It gets -Names a,b in Windows PowerShell
# and has two minutes. The rig doesn't know what it does: anything but 0 refuses the ticket, with what it said. A run that goes back into the line has been asked.
if (-not $Since) { foreach ($o in $owners.Keys) {
  $file = "$o/before-queueing.ps1"; if (-not (Test-Path $file)) { continue }
  $i = [Diagnostics.ProcessStartInfo]::new("$env:WINDIR/System32/WindowsPowerShell/v1.0/powershell.exe"); foreach ($a in '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $file, '-Names', ($owners[$o] -join ',')) { $i.ArgumentList.Add($a) }
  $i.WorkingDirectory = $o; $i.CreateNoWindow = $i.RedirectStandardOutput = $i.RedirectStandardError = $true; $null = $i.Environment.Remove('PSModulePath') # or it would load this PowerShell's own modules
  $p = [Diagnostics.Process]::Start($i); $out = $p.StandardOutput.ReadToEndAsync(); $err = $p.StandardError.ReadToEndAsync(); $ends = $p.WaitForExit(120000); if (-not $ends) { $p.Kill($true) }; $p.WaitForExit()
  if (-not $ends -or $p.ExitCode) { "$($out.Result)$($err.Result)".TrimEnd() | Out-Host; Say "$($owners[$o] -join ', ') does not queue: $file $($ends ? "says no, with $($p.ExitCode)" : 'did not end within 2 minutes'). That check is its owner's"; exit 3 }
} }

# When each builder last had a turn, as it was when their run began.
function Turns { try { $t = Read-Whole $turnsPath | ConvertFrom-Json -AsHashtable } catch { }; if ($t) { $t } else { @{} } }
# The coordinator's word, and nobody else writes it: the name of a scenario or of an owner in first.txt puts the oldest ticket with it before all others. Several, one a line, go in that order.
# A name can be both; then it is the scenario. While no such ticket waits, the file holds nobody up.
$firstPath = "$boxDir/first.txt"
function First-Words { try { @([IO.File]::ReadAllText($firstPath) -split '\r?\n' | ForEach-Object { $_.Trim() } | Where-Object { $_ }) } catch { } }
# The tickets that those words put first, in the words' order, each with its word.
function Said-First($All) {
  $words = @(First-Words); if (-not $words) { return }; $holds = @{}
  foreach ($t in $All) { $holds[$t.file] = try { $s = [IO.StreamReader]::new([IO.FileStream]::new("$tickets/$($t.file)", 'Open', 'Read', 'ReadWrite, Delete')); $s.ReadToEnd(); $s.Dispose() } catch { } }
  foreach ($word in $words) {
    $with = $All | Where-Object { $holds[$_.file] -eq $word -or "$($holds[$_.file])" -split ',' -contains $word } | Select-Object -First 1
    if (-not $with) { $with = $All | Where-Object who -eq ($word -replace '[^\w.]+', '_').Trim('_') | Select-Object -First 1 }
    if ($with) { @{ ticket = $with; word = $word }; $All = @($All | Where-Object { $_ -ne $with }) }
  }
}
function Tickets { [IO.Directory]::GetFiles($tickets) | ForEach-Object { $f = [IO.Path]::GetFileName($_); $p = $f.Split('-', 3); [pscustomobject]@{ file = $f; who = $p[2] } } | Sort-Object file }
# The tickets in the order they will be served, taking it that nobody else comes. Next is whoever has waited longest since
# their own last turn, and of theirs the oldest, so that one short run doesn't wait for a dozen of somebody else's. Runs
# that queued before this rule came have no name on their ticket and wait for the oldest to go first: while there is one,
# everybody does, or two could wait for each other for ever.
function Line {
  $all = @(Tickets)
  if ($all | Where-Object { -not $_.who }) { return $all }
  foreach ($s in Said-First $all) { $s.ticket; $all = @($all | Where-Object { $_ -ne $s.ticket }) }
  $last = @{}; $turns = Turns; foreach ($k in $turns.Keys) { $last[$k] = [long]$turns[$k] }; $now = [DateTime]::UtcNow.Ticks
  while ($all) {
    $next = $all | Sort-Object { [long]$last[$_.who] }, file | Select-Object -First 1; $next
    $last[$next.who] = $now++; $all = @($all | Where-Object { $_ -ne $next })
  }
}
# Whoever is at the front and finds somebody else's Sandbox still up waits for it there and keeps the ticket, so that nobody else gets by. Only that
# Sandbox's owner may, as closing it can take another turn.
function My-Turn {
  $all = @(Line); if ($all[0].file -eq $mine) { return $true }
  $up = try { (Read-Whole $ownerPath | ConvertFrom-Json).who } catch { }
  $up -eq $As -and @(Aside) -and @($all | Where-Object who -eq $who)[0].file -eq $mine
}
# What did not run says so for each scenario, as somebody may look only there. There is no run.txt, and it is NOT A RESULT.
function Not-Run([string[]]$Of, [string]$Check, [string]$Why) {
  foreach ($name in $Of) {
    $run = Own-Folder "$Lab/out" $name (Get-Date); $d = "$Lab/out/$run"
    [IO.File]::WriteAllText("$d/result.json", ([ordered]@{ scenario = $name; pass = $null; notResult = $true; checks = @([ordered]@{ name = $Check; pass = $null; value = $Why }); notes = @(); host = [ordered]@{ started = (Get-Date).ToString('s'); seconds = 0; with = @($names | Where-Object { $_ -ne $name }) }; kit = $null } | ConvertTo-Json -Depth 6)); Say "NOT A RESULT $name, written in $d"
  }
}
function Give-Up([string]$Why) {
  if (-not $Stop) {
    $n = @(@(Line) | ForEach-Object file).IndexOf($mine); $Why = "$Why. $(if ($n -ge 0) { "It had $n before it. " })Nothing has run, so this says nothing about any build: run it again, with a longer -WaitMinutes"
    Not-Run $names 'the run got a turn' $Why
  }
  Forget-Asks; Say $Why; exit ($Stop ? 1 : 3)
}
$until = (Get-Date).AddMinutes($WaitMinutes); $toldWhose = ''; $who = ($As -replace '[^\w.]+', '_').Trim('_').ToLowerInvariant()
# The gate never has a turn written down, so by Line its ticket is the next one, also for those who wait with an older run.ps1.
$tickets = "$boxDir/queue"; $mine = "$($Gate ? 1 : $Since ? $Since : [DateTime]::UtcNow.Ticks)-$PID-$who"; $ticket = $aside = $null; $asides = "$boxDir/aside"; New-Item -ItemType Directory -Force $tickets, $asides | Out-Null
# Whoever waits is told when a ticket comes or goes, when the turn's lock does, and when the coordinator's word, the pause or the Sandbox's owner changes. Two things tell nobody: a lane
# that opens or closes is a pipe, and a run that was killed leaves its lock where it is. For those it also looks every 20 s.
# One builder's tickets share a turn. Whoever has it takes in what else waits under his name, when it is of the same tests and programs and wants no Windows of its own. Such a ticket keeps its place
# meanwhile, is given its results, and goes on by itself with whatever it did not get, also when that turn was cut off. $asks/<ticket>.json says what it still asks for, <ticket>.have what it got.
$asks = "$boxDir/asks"; New-Item -ItemType Directory -Force $asks | Out-Null; $had = $endedThere = 0
$alone = [bool]($Fresh -or $Loaded -or $Person -or $Keep -or $Stop -or $ThroughPause -or $Gate); $kind = @([IO.Path]::GetFullPath($PSScriptRoot).ToLowerInvariant(), $Set, $Noren, [bool]$Trunk, $TimeoutMinutes) -join '|'
function Write-Ask { $sums = @{}; foreach ($n in $names) { $sums[$n] = $were[$n].sum }; Write-Whole "$asks/$mine.json" (ConvertTo-Json @{ names = @($names); kind = $kind; alone = $alone; sums = $sums }) }
function Forget-Asks { foreach ($f in [IO.Directory]::GetFiles($asks)) { $t = [IO.Path]::GetFileName($f) -replace '\.(json|have)(\.\d+\.new)?$'; if ($t -eq $mine -or -not [IO.File]::Exists("$tickets/$t")) { try { [IO.File]::Delete($f) } catch { } } } }
# Says what another turn has run for this ticket, once each. True when nothing is left to ask for.
function Got-All {
  $all = @(if (-not $alone) { Read-Whole "$asks/$mine.have" | ConvertFrom-Json }); if ($all.Count -le $had) { return $false }
  foreach ($h in $all[$had..($all.Count - 1)]) {
    Show-Result (Read-Whole "$($h.folder)/result.json" | ConvertFrom-Json) $h.verdict $h.folder | Out-Host; Say "$($h.name) went along in the turn of process $($h.by)" | Out-Host
    $script:endedThere = Worse $endedThere $h.code; $rest = [Collections.Generic.List[string]]@($names); $null = $rest.Remove($h.name); $script:names = @($rest)
  }
  $script:had = $all.Count; if (-not $names) { return $true }; Write-Ask; $b = [Text.Encoding]::UTF8.GetBytes($names -join ','); $ticket.SetLength(0); $ticket.Write($b); $ticket.Flush(); $false
}
$tells = @(foreach ($w in @($tickets, '*'), @($asks, '*.have'), @((Split-Path $lockPath), (Split-Path $lockPath -Leaf)), @($boxDir, 'first.txt', 'paused.txt', 'owner.json')) { $f = [IO.FileSystemWatcher]::new($w[0]); foreach ($n in $w[1..9]) { $f.Filters.Add($n) }; foreach ($e in 'Created', 'Deleted', 'Changed', 'Renamed') { $null = Register-ObjectEvent $f $e -SourceIdentifier "line $e $($w[1])" }; $f.EnableRaisingEvents = $true; $f })
function Wait-Line { $null = Wait-Event -Timeout 20 }
while (-not $lock) {
  Get-Event | Remove-Event -ErrorAction Ignore; $closed = Place-Closed # one can be gone between the two, and that ended a run that only waited
  if ($ticket -and (Got-All)) { $ticket.Dispose(); Forget-Asks; exit $endedThere }
  try {
    if (-not $ticket) { $ticket = [IO.FileStream]::new("$tickets/$mine", 'Create', 'Write', 'Read, Delete', 1, [IO.FileOptions]::DeleteOnClose); $ticket.Write([Text.Encoding]::UTF8.GetBytes($names -join ',')); $ticket.Flush(); if (-not $alone) { Write-Ask } }
    elseif (-not [IO.File]::Exists("$tickets/$mine")) { Say "this ticket was withdrawn: its file $tickets/$mine is gone. Nothing more runs for it"; Forget-Asks; exit ($had ? (Worse $endedThere 3) : 3) }
    if (-not $Stop -and -not $ThroughPause -and -not (My-Turn)) { throw [IO.IOException]::new('it is somebody else''s turn') }
    if ($closed) { throw [IO.IOException]::new($closed) }
    $lock = [IO.FileStream]::new($lockPath, 'OpenOrCreate', 'Write', 'Read')
    # Nobody's fault and nothing to mend: the other PC restarts, say. This run is at the front and stays there.
    if (-not $Stop -and ($away = Place-Away)) { $lock.Dispose(); $lock = $null; if ((Get-Date) -gt $until) { Give-Up "$away, after $WaitMinutes minutes of waiting" }; $same = $away -replace '\d+ s ago', 'a moment ago'; if ($toldWhose -ne $same) { $toldWhose = $same; $waitedFor = "at the front of the line since $(Get-Date -Format 'HH:mm:ss'): $same"; Say "$away. This run stays at the front and goes on when that is over" }; Wait-Place; continue }
    $word = if (-not $Stop) { $s = @(Said-First @(Line))[0]; if ($s -and $s.ticket.file -eq $mine) { $s.word } }
    $theirs = if (-not $Stop) { try { Boxes | Where-Object { (Whose $_) -and -not (Mine $_) } | Select-Object -First 1 } catch { } }
    if ($theirs) {
      $lock.Dispose(); $lock = $null; $o = Whose $theirs
      if (-not $aside) { $aside = [IO.FileStream]::new("$asides/$mine", 'Create', 'Write', 'Read, Delete', 1, [IO.FileOptions]::DeleteOnClose); $aside.Write([Text.Encoding]::UTF8.GetBytes("$($names -join ',') of $As since $((Get-Date).ToString('HH:mm'))")); $aside.Flush() }
      if ((Get-Date) -gt $until) { Give-Up "Sandbox $theirs is still up after $WaitMinutes minutes of waiting, and $($o.who), who started it, has to close it" }
      if ($toldWhose -ne $theirs) { $toldWhose = $theirs; Say "waiting for $($o.who) to close Sandbox $theirs (run.ps1 -Stop), last used at $(([DateTime]$o.used).ToLocalTime().ToString('HH:mm'))$(if ($o.spoilt) { ": $($o.spoilt)" })" }
      Wait-Line
    }
  }
  catch [IO.IOException] {
    if ((Get-Date) -gt $until) { Give-Up "no turn came in $WaitMinutes minutes of waiting" }
    if ($closed) { if ($toldWhose -ne $closed) { $toldWhose = $closed; Say "$closed. This run keeps its ticket and goes on when it opens" } }
    elseif (-not $told) { $told = $true; Say "waiting for $(try { $f = [IO.StreamReader]::new([IO.FileStream]::new($lockPath, 'Open', 'Read', 'ReadWrite')); $f.ReadToEnd(); $f.Dispose() } catch {}), then $([math]::Max(0, @(@(Line) | ForEach-Object file).IndexOf($mine))) before you, as things are" }
    Wait-Line
  }
}
Get-EventSubscriber | Unregister-Event; foreach ($f in $tells) { $f.Dispose() }
if ($aside) { $aside.Dispose() }; if ($Stop) { $ticket.Dispose() }
# The turn before this one may have run the last of it while this one reached for the lock.
if (Got-All) { $ticket.Dispose(); $lock.Dispose(); try { [IO.File]::Delete($lockPath) } catch { }; Forget-Asks; exit $endedThere }; Forget-Asks
# A turn counts from the moment there is a Sandbox to work in, so that one that never came up costs nobody their place.
# Written down before the ticket goes, so that nobody sees one without the other.
$counts = $useful = $false; $before = $null
function Count-Turn { if (-not $counts) { $script:counts = $true; $turns = Turns; $script:before = $turns[$who]; if (-not $Gate) { $turns[$who] = [DateTime]::UtcNow.Ticks; Write-Whole $turnsPath (ConvertTo-Json $turns) }; $ticket.Dispose(); if ($word) { try { $rest = [Collections.Generic.List[string]]@(First-Words); if ($rest.Remove($word)) { Write-Whole $firstPath ($rest -join "`n") } } catch { Say "$firstPath still has this word: $_" | Out-Host } } } }
$holder = [Text.Encoding]::UTF8.GetBytes("$($Stop ? 'closing a Sandbox' : $names -join ','), process $PID in $((Get-Location).Path), since $((Get-Date).ToString('HH:mm:ss'))"); $lock.SetLength(0); $lock.Write($holder); $lock.Flush()

if ($Stop) {
  $up = Boxes | Where-Object { Mine $_ } | Select-Object -First 1
  try { if ($up) { Stop-Box $up; Say "closed Sandbox $up" } else { Say 'no Sandbox of yours is up' } } finally { $lock.Dispose(); try { [IO.File]::Delete($lockPath) } catch {} }
  exit 0
}

# A turn in which nothing was learned about a build is given back, with the coordinator's word if it came by one, so that whoever mends his scenario doesn't wait for hours again.
function Give-Back {
  $turns = Turns; if ($null -eq $before) { $turns.Remove($who) } else { $turns[$who] = $before }; Write-Whole $turnsPath (ConvertTo-Json $turns); $script:counts = $false
  if ($word) { Write-Whole $firstPath ((@($word) + @(First-Words)) -join "`n") }
}

# ---- The turn ----
# Several scenarios run one after the other on one kit, in one Sandbox. Those the turn has no time for take another one.
# How long one took the last time it really ran, which leaves a run.txt.
function Seconds-Before([string]$Name) {
  foreach ($d in Get-ChildItem "$Lab/out/$Name-*/result.json" -ErrorAction SilentlyContinue | Where-Object { $_.Directory.Name -match "^$([regex]::Escape($Name))-\d{4}-\d{6}$" -and (Test-Path "$($_.DirectoryName)/run.txt") } | Sort-Object LastWriteTime -Descending) { $r = try { Get-Content $d -Raw | ConvertFrom-Json } catch { }; if ($r -and -not $r.notResult) { return [int]$r.host.seconds } }
}
# What ran and where, so that a result can stand for a build: the scenario and the rig by their sums, the kit by its own, and each build that the scenario can have
# used by its commit and its program's sum.
function What-Ran([string]$Name) {
  $k = "$boxDir/kit"; $sum = { param($f) (Get-FileHash $f).Hash.Substring(0, 16) }; $text = [IO.File]::ReadAllText("$k/scenarios/$Name.ps1")
  $builds = [ordered]@{}; foreach ($d in Get-ChildItem $k -Directory | Where-Object { $_.Name -in 'qs', 'hypr', 'noren', 'cmds' -or ($_.Name -notin 'rig', 'scenarios', 'omarchy', 'tools', 'fonts', 'standins', 'fake', 'home' -and $text -match "\b$([regex]::Escape($_.Name))[\\/]") }) {
    $builds[$d.Name] = Build-In $d
  }
  [ordered]@{ machine = Place-Name; from = $were[$Name]; set = Set-Kind $Lab $Set $Noren; scenario = & $sum "$k/scenarios/$Name.ps1"; rig = "$(& $sum "$k/rig/rig.ps1")$(if (Test-Path "$k/rig/Desk.cs") { " $(& $sum "$k/rig/Desk.cs")" })"; kit = $kit.version; omarchy = $kit.omarchy; builds = $builds }
}
# What the kit is brought for: a gate's turns share one Windows, so it gets at once what any line of that gate names.
$forNames = $names; if ($Gate) { try { $forNames = @((Get-Content "$Lab/out/gates/$Gate/gate.json" -Raw | ConvertFrom-Json).entries.name | Select-Object -Unique) } catch { } }
$put = '' # the Windows that this turn has brought its kit to
$wanted = $null; $fromKept = $false # box-hyperv.ps1's: what the kit has, and whether this Windows came with it
$turn = Get-Date; $id = $kit = $trouble = $fault = $went = $null; $left = @($names); $ended = $endedThere; $done = 0; $cold = $true; $tries = 0
# What else waits under this builder's name and can go along, for the first quarter of an hour of a turn: others wait too. It never holds up the gate or the coordinator's word.
$forTicket = ''; $tookIn = @($mine)
function Take-In {
  try {
    if ($alone -or $trouble -or ((Get-Date) - $turn).TotalMinutes -ge 15 -or @(Said-First @(Tickets)).Count -or @(Tickets | Where-Object who -eq 'gate').Count) { return }
    foreach ($t in @(Tickets | Where-Object { $_.who -eq $who -and $_.file -notin $tookIn })) {
      $ask = Read-Whole "$asks/$($t.file).json" | ConvertFrom-Json; if (-not (Goes-Along $kind $alone $ask)) { continue }; $script:tookIn += $t.file
      $script:put = ''; $script:wanted = $null; $script:kit = & "$PSScriptRoot/prepare.ps1" -Lab $Lab -Box $boxDir -Locked -Noren $Noren -Set $Set -Trunk:$Trunk # his folder may be one that he writes in
      $same = @(foreach ($n in $ask.names) { $o = try { Origin $PSScriptRoot $Lab @((The-Scenarios $PSScriptRoot $Lab $Trunk $n).files)[0].FullName } catch { }; if ($n -in $kit.scenarios -and $o.sum -and $o.sum -eq $ask.sums.$n) { $script:were[$n] = $o; $n } })
      if ($same) { $script:forTicket = $t.file; $script:names = $script:forNames = @($names) + $same; Say "$($same -join ', ') goes along in this turn, for process $($t.file.Split('-')[1])" | Out-Host; return $same }
    }
  } catch { Say "nothing goes along in this turn: $_" | Out-Host }
}
function Tell-Them([string]$Ticket, [string]$Name, [string]$Verdict, [int]$Code, [string]$Folder) {
  if (-not [IO.File]::Exists("$tickets/$Ticket")) { return }
  $all = @(Read-Whole "$asks/$Ticket.have" | ConvertFrom-Json) + @([ordered]@{ name = $Name; verdict = $Verdict; code = $Code; folder = $Folder; by = $PID }); Write-Whole "$asks/$Ticket.have" (ConvertTo-Json -InputObject @($all | Where-Object { $_ }))
}
function New-Box { $script:id = Reset-Box; $script:born = [DateTime]::UtcNow; Say 'logged in' }
function Get-Box {
  # When Windows loses a Sandbox or gives no answer, nobody has learned anything, and the next in line would fare no better: this turn stays where it
  # is, at the front, and tries again for eight minutes. No result is written meanwhile.
  $since = Get-Date
  while (-not $id) {
    try {
      $up = Boxes; $last = Read-Whole $record
      if ($up -and $up -notcontains $last) { throw "A Sandbox is up that the rig did not start ($up). Close it first." }
      if ($up) {
        $o = Whose $last; $age = if ($o.born) { ([DateTime]::UtcNow - ([DateTime]$o.born).ToUniversalTime()).TotalMinutes } else { 0 }; $needs = ($names | ForEach-Object { (Seconds-Before $_) ?? $TimeoutMinutes * 60 } | Measure-Object -Sum).Sum / 60
        $why = if ($Fresh) { 'this run wants a new one' } elseif ($endsItself -and $age + $needs -gt $turnMinutes) { "it runs since $([int]$age) minutes and this turn needs $([int]$needs)" } else { Spoilt $last }; if (-not $why -and -not (Use-Box $last)) { $why = 'nobody can log in to it any more' }
        if ($why) { Say "closing Sandbox ${last}: $why"; Stop-Box $last } else { $script:id = $last; $script:cold = $false; if ($o.born) { $script:born = ([DateTime]$o.born).ToUniversalTime() }; if ($o.kit -and $o.kit -eq $kit.forGate) { $script:put = $last } <# this gate's turn before brought it, and it is all that the gate wants #>; Used $id $open; Say "reusing Sandbox $id" }
      }
      if (-not $id) { New-Box }
    } catch { if (((Get-Date) - $since).TotalMinutes -gt 8 -or "$_" -match 'has to close it|Close it first') { throw }; Say "$_. Nothing has run, so this turn keeps its place and tries again in 20 s"; $script:tries++; Start-Sleep 20 }
  }
}
try {
  try {
    $kit = & "$PSScriptRoot/prepare.ps1" -Lab $Lab -Box $boxDir -Locked -Noren $Noren -Set $Set -Trunk:$Trunk -Gate $Gate
    # What lies there now, by its own sums, and not what was asked for.
    Say "laid out from $($Set ? "the set $Set" : 'what is published'): $((@('qs', 'shell'), @('cmds', 'commands'), @('noren', 'Noren') | ForEach-Object { "$($_[1]) $((Test-Path "$boxDir/kit/$($_[0])") ? (Build-In "$boxDir/kit/$($_[0])") : 'none')" }) -join '; ')"
    $unknown = @($names | Where-Object { $_ -notin $kit.scenarios }); if ($unknown) { throw "No scenario called $($unknown -join ', '). There are: $($kit.scenarios -join ', ')" }
    # What lies there now is what this turn would run. If that is not what was asked for, nobody could tell from the result.
    $now = @{}; foreach ($n in $names) { $now[$n] = try { (Origin $PSScriptRoot $Lab @((The-Scenarios $PSScriptRoot $Lab $Trunk $n).files)[0].FullName).sum } catch { "$_" } }
    if ($other = @($names | Where-Object { $were[$_].sum -and $were[$_].sum -ne $now[$_] })) { Not-Run $other 'set-up: it is the scenario that was asked for' "it, or a file it stands on, was changed while it waited for its turn. Nothing has run: ask for it again, from a folder that nobody writes in"; $left = @($left | Where-Object { $_ -notin $other }); $ended = Worse $ended 3 }
  } catch { $trouble = "the kit was not laid out: $_ ($(Split-Path "$($_.InvocationInfo.ScriptName)" -Leaf), line $($_.InvocationInfo.ScriptLineNumber))" }
  # A fault of the place comes out here, before any scenario has begun. It is no result, the next in line would fare no better, and builders
  # who watch for results would read a red. So it closes the lane, says why, and this run waits in line again.
  if (-not $trouble -and $left) { try { Get-Box; $new = $cold } catch { if ($Lost -lt 2 -and (Place-Away)) { $went = "$_" } else { $fault = "$_" } } }
  if ($fault) { Say "THE LANE IS AT FAULT and is paused now: $fault"; if (-not (Place-Closed)) { [IO.File]::WriteAllText("$boxDir/paused.txt", "the rig, $(Get-Date -Format 'HH:mm:ss'): $fault. Found by $As, $($names -join ','). No run is used up by it, all of them wait. Only the rig's builder opens this") } }
  while ($left -and -not $fault -and -not $went) {
    $former = $name; $name = $left[0]; $room = $turnMinutes - ($endsItself ? ([DateTime]::UtcNow - $born) : ((Get-Date) - $turn)).TotalMinutes
    if ($done -and -not $trouble -and $room * 60 -lt ((Seconds-Before $name) ?? $TimeoutMinutes * 60) + 30) { break }
    # The coordinator's word waits for one scenario and not for a dozen. What is left here goes on after it, as if this turn had not been. One word never cuts into another's turn.
    if ($done -and -not $trouble -and -not $word -and ($cutIn = @(Said-First @(Tickets))[0].word ?? ($Gate ? $null : @(Tickets | Where-Object who -eq 'gate').Count ? 'the gate' : $null))) { break }
    $for = $forTicket; if ($for -and -not [IO.File]::Exists("$tickets/$for")) { Say "the ticket that asked for $($left -join ', ') is gone, so nothing more of it runs"; break }
    $left = @($left | Select-Object -Skip 1)
    $started = Get-Date; $run = Own-Folder "$Lab/out" $name $started; $results = "$Lab/out/$run"; $guest = "$boxDir/out/$run"
    $checks = @(); $notes = @(); $said = $null; $cold = -not $id -or $new; if (-not $new) { $tries = 0 }; $new = $false; $restarts = @()
    try {
      if ($trouble) { throw $trouble }
      # A scenario can end the program in there that takes the orders: session-restart has Windows begin a restart and call it off. On 25 December cmds-mount stood 11 minutes behind it for nothing.
      if ($id -and $done -and -not (Box-Ready $id)) { Say ($why = "nobody in there takes an order any more after $former, so $name gets a new machine"); $notes += [ordered]@{ name = 'a new machine'; value = $why }; Stop-Box $id; $id = $null; $cold = $true }
      if (-not $id) { Get-Box }
      if (-not $done) { $turn = Get-Date }
      foreach ($try in 1..2) {
        if (-not $id) { New-Box }
        Count-Turn
        if ($put -ne $id) { Put-Box $id; $put = $id; if ($Gate -and $endsItself -and $cold -and -not $fromKept) { Keep-Box $id } }
        Used $id "$run was begun in it and has not written its end"
        $said = Run-Scenario $name $guest ($done ? [math]::Min($TimeoutMinutes, $room) : $TimeoutMinutes)
        $checks = @($said.checks); $notes = @($said.notes)
        if (-not $said.startOver) { break }
        if ($try -eq 2 -or ((Get-Date) - $started).TotalMinutes -gt 8) { $checks += [ordered]@{ name = 'set-up: the Sandbox held up'; pass = $false; value = $said.startOver }; if (-not $said.notResult) { $said.notResult = "the machine did not hold up, twice: $($said.startOver)" }; break }
        # The Sandbox's fault and not the shell's, so it gets one more go in a new one. The first go's files are kept.
        $restarts += $said.startOver; Say "starting over: $($said.startOver)"
        New-Item -ItemType Directory -Force "$results/first-go" | Out-Null; Take $guest "$results/first-go"
        Stop-Box $id; $id = $null; $cold = $true; $guest = "$guest-again"
      }
    } catch {
      # The line to another PC can break, or that PC restarts by itself. This run has learned nothing then and goes back to where it was in the line. After the third time it says so.
      if (-not $trouble -and $Lost -lt 2) { $went = "$_" }
      else { $checks += [ordered]@{ name = 'the rig itself'; pass = $null; value = "$_" }; if (-not $id) { $trouble = "$_" }; $said = @{ notResult = "$_" } }
    }
    finally { if (-not $went) {
      $finished = Test-Path "$guest/done.txt"; if (Test-Path $guest) { Take $guest $results }
      # A scenario can leave somebody else signed in, who may not do what the next one takes for granted: session-restart was red for that behind install-ordinary-150.
      $other = -not $Person -and $said.ground.elevated -eq $false ? "$name left somebody signed in who is no administrator" : ''
      # One without a result has met something in there that nobody understands yet, and the next would meet it too: a panel of Windows' own that no click closed, on 26 December, for three scenarios on end.
      $useless = ((Not-A-Result $said $checks) -or @($said.ground.wrong | Where-Object { $_ }).Count) ? "$name had no result in it" : ''
      if ($id -and $finished -and -not $said.startOver) { Used $id ($other ? $other : $useless ? $useless : $open) }
      if (-not $left) { $left = @(Take-In) }
      try {
        # One that never finished may still be at work in there, and one that lost its display leaves nothing to see.
        if ($left -and $id -and (-not $finished -or $said.startOver -or $other -or $useless)) { if ($other -or $useless) { Say "$($other ? $other : $useless): the next one gets a new machine" }; Stop-Box $id; $id = $null }
        if (-not $left) {
          # A gate keeps its Windows for its own next ticket, which waits in this lane already and goes before everybody's but the coordinator's word. With none there it closes it.
          $box = Boxes | Where-Object { Mine $_ } | Select-Object -First 1; $waiting = @(if (-not $Gate) { Aside; Line | Where-Object who -ne $who | ForEach-Object who } elseif ($s = @(Said-First @(Tickets))[0]) { $s.ticket.who } elseif (-not @(Tickets | Where-Object who -eq $who)) { 'nobody of this gate' })
          $why = if ($box -and $Keep) { if ($waiting) { "waiting for their turn: $($waiting -join ', ')" } else { $s = Spoilt $box; if ($s -ne $open) { $s } } }
          if ($box -and (-not $Keep -or $why)) { Stop-Box $box; if ($why -and -not $Gate) { $notes += [ordered]@{ name = 'your Sandbox was closed in spite of -Keep'; value = $why } } }
          elseif ($box) { Used $box; if (-not $Gate) { $notes += [ordered]@{ name = 'your Sandbox stays up'; value = 'close it with run.ps1 -Stop when you are done: everybody else waits for that, and nobody but you can' } } }
        }
      } catch { $notes += [ordered]@{ name = 'the machine was not switched off'; value = "$_. The next turn goes back to the checkpoint in any case" } }
      $pass = if (@($checks | Where-Object { $false -eq $_.pass }).Count) { $false } elseif (@($checks | Where-Object { $null -eq $_.pass }).Count) { $null } else { $true }; $none = Not-A-Result $said $checks
      # On a wrong ground neither a green nor a red is the build's.
      if ($wrongs = @($said.ground.wrong | Where-Object { $_ })) { $said.notResult = "ground: $($wrongs -join '; ')"; $none = $true }
      if ($none) { $pass = $null } else { $useful = $true }
      $verdict = $none ? 'NOT A RESULT' : (Word-For $pass); $code = @{ PASS = 0; FAIL = 1; 'NOT COMPARABLE' = 2; 'NOT A RESULT' = 3 }[$verdict]; if (-not $for) { $ended = Worse $ended $code }; $done++
      if ($waitedFor) { $notes += [ordered]@{ name = 'this turn waited'; value = $waitedFor } }
      if ($word) { $notes += [ordered]@{ name = 'this turn'; value = "served first by the coordinator's word: $word" }; if (Test-Path "$results/run.txt") { [IO.File]::AppendAllText("$results/run.txt", "`r`nNOTE this turn: served first by the coordinator's word: $word`r`n") } }
      $ran = if ($kit) { try { What-Ran $name } catch { "not known: $_" } } else { "nothing: $trouble" }; $notes += [ordered]@{ name = 'what ran'; value = if ($ran -is [string]) { $ran } else { "$(Origin-Says $ran.from); $($ran.set); on $($ran.machine): scenario $($ran.scenario), rig $($ran.rig), kit $($ran.kit), omarchy $("$($ran.omarchy)".Substring(0, 7)); $(($ran.builds.Keys | ForEach-Object { "$_ $($ran.builds[$_])" }) -join '; ')" } }
      $result = [ordered]@{
        scenario = $name; pass = $pass; notResult = $none ? "$($said.notResult)" : $null; checks = $checks; notes = $notes; paces = @($said.paces | Where-Object { $_ }); screen = $said.screen; ground = $said.ground
        host = [ordered]@{ started = $started.ToString('s'); seconds = [int]((Get-Date) - $started).TotalSeconds; cold = $cold; loaded = [bool]$Loaded; person = [bool]$Person; gate = $Gate; tries = $tries; restarts = $restarts; with = @($names | Where-Object { $_ -ne $name }); place = $Place }
        ran = $ran; kit = $kit
      }
      [IO.File]::WriteAllText("$results/result.json", ($result | ConvertTo-Json -Depth 6))
      # run.txt is the guest's own. One that was cut has nothing in it but what passed until then, so what failed on this side goes below:
      # the checks made here, which are tables and not objects out of the guest's file.
      $here = @($checks | Where-Object { $_ -is [Collections.IDictionary] -and -not $_.pass }); if ($here -and (Test-Path "$results/run.txt")) { [IO.File]::AppendAllText("$results/run.txt", "`r`n$(($here | ForEach-Object { "FAIL $($_.name): $("$($_.value)" -replace '\s+', ' ')" }) -join "`r`n")`r`n") }
    } }
    if ($went) { $left = @($name) + $left; try { [IO.Directory]::Delete($results) } catch { }; break } # with what a first go left in it, it stays
    if ($for) { Tell-Them $for $name $verdict $code $results; Say "$verdict $name in $($result.host.seconds) s, told to process $($for.Split('-')[1])" } else { Show-Result $result $verdict $results }
  }
} finally {
  if ($left) { try { $box = Boxes | Where-Object { Mine $_ } | Select-Object -First 1; if ($box -and -not $Keep) { Stop-Box $box } } catch { Say "$_" } }
  if ($forTicket) { $left = @() } # what went along and has not run is still asked for by its own ticket
  if ($cutIn -and -not $forTicket) { Give-Back } elseif ($counts -and -not $useful) { Give-Back; Say 'nothing was learned about a build in this turn, so it is given back: you are where you were in the line' }
  elseif (-not $counts) { if (-not $fault -and -not $went) { Say "no Sandbox came up in this turn$($trouble ? ", as $trouble" : ''). It does not count: run it again and you keep your place" }; $ticket.Dispose() }
  $lock.Dispose(); try { [IO.File]::Delete($lockPath) } catch {} # fails when the next run already has it
}
if (($fault -or $went) -and $ThroughPause) { if ($went) { Say "the other PC went away: $went" }; exit 3 }
if ($left) {
  Say $(if ($went) { "the other PC went away ($went). Nothing was learned, so $($left -join ', ') waits again, at the place it had" } elseif ($fault) { 'waiting in line again, until the lane opens' } elseif ($cutIn) { "$cutIn goes first$($cutIn -eq 'the gate' ? '' : ', by the coordinator''s word'). $($left -join ', ') waits again, at the place it had" } else { "no time left in this turn for $($left -join ', '): waiting for another one" })
  $again = @('-Scenario', ($left -join ','), '-Asked', (@($left | ForEach-Object { "$_=$($were[$_].sum)" }) -join ','), '-As', $As, '-Place', $Place, '-TimeoutMinutes', $TimeoutMinutes, '-WaitMinutes', $WaitMinutes, '-Lab', $Lab); if ($went) { $again += '-Since', $mine.Split('-')[0], '-Lost', ($Lost + 1) } elseif ($fault -or $cutIn) { $again += '-Since', $mine.Split('-')[0], '-Lost', $Lost }; if ($Noren) { $again += '-Noren', $Noren }; if ($Gate) { $again += '-Gate', $Gate }; if ($Set) { $again += '-Set', $Set }; if ($Trunk) { $again += '-Trunk' }; if ($Fresh) { $again += '-Fresh' }; if ($Keep) { $again += '-Keep' }; if ($Loaded) { $again += '-Loaded' }; if ($Person) { $again += '-Person' }
  & ([Environment]::ProcessPath) -NoProfile -File $PSCommandPath @again; $ended = Worse $ended $LASTEXITCODE
}
exit $ended
