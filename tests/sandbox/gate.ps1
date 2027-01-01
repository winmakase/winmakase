#Requires -Version 7
<#
.SYNOPSIS
One command for a kit's gate. Reads what a kit has to pass (tests/gate.txt, where each owner names his own), gives every lane one job after the other, runs each scenario as often as its own
head asks for, and writes one table: LAB/out/gates/<name>/table.html. Exit 0 when all is green, 1 for a red, 3 when something has no result.
There is one input, the kit's zip: the shell, Omarchy, the commands and Noren in C:\t are laid out of that very file. What judges it is of the kit's own commit, list, scenarios, helpers and
rig: the gate lays that commit's tests out and goes on from there, wherever it is started. Nothing that lies in a builder's folder counts (host/commit.ps1).
.EXAMPLE
pwsh -File tests/sandbox/gate.ps1 -Kit <folder>/winmakase-0.1.18-8708788.zip
.EXAMPLE
pwsh -File tests/sandbox/gate.ps1 -Resume kit-8708788-1225-0600
Goes on with a gate that was cut. What it has, it has from the results themselves, so nothing is lost and nothing runs twice.
.EXAMPLE
pwsh -File tests/sandbox/gate.ps1 -Resume kit-8708788-1225-0600 -Tests work/some-branch
A scenario was at fault and not the kit: the lines whose files that later commit changes run again on the same kit, and the table says so on each.
.EXAMPLE
pwsh -File tests/sandbox/gate.ps1 -Kit ... -Since kit-661229b-1225-2154
Asks only for what changed since the kit of that gate, which was a whole one (host/changed.ps1): the lines about a part that is another now, those that were not green there, those whose own test
changed, and those that name no part. A kit gets its name after a whole gate, without -Since.
.EXAMPLE
pwsh -File tests/sandbox/gate.ps1 -Kit ... -Plan
Says what would run where and how long it takes, and starts nothing.
#>
param(
  [string]$Kit,                  # the zip, as it goes out
  [string]$Since,                # the last whole gate: then only for what changed since its kit. The table says so in its head
  [string]$Only,                 # some of the list, with commas. The table says that it is not a gate then
  [string]$Resume, [switch]$Plan,
  [string]$FirstScenario,
  [switch]$PauseAfterFirst,
  [string]$Early,
  [switch]$Release2,            # fixed ticket lists for vm, vm3 and vm5
  [string]$Fixtures,            # receipt from release2-fixtures.ps1, before the signed slot
  [string]$Tests,                # a later commit whose tests judge this kit: refused unless it descends from the kit's and differs from it in tests/ and nowhere else
  [string]$Lanes = 'vm,vm3,vm4,vm5,lane1,lane2', # without vm2, which is left to the builders' short runs while a gate goes
  [string]$List,                 # another list than the commit's tests/gate.txt, with the tests as they lie here. The table says that it is not a gate then
  [string]$Lab = (& "$PSScriptRoot/host/lab.ps1")
)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/host/lanes.ps1"
. "$PSScriptRoot/host/kit-zip.ps1"
. "$PSScriptRoot/host/kit-files.ps1"
. "$PSScriptRoot/host/scenarios.ps1"
. "$PSScriptRoot/host/commit.ps1"
. "$PSScriptRoot/host/changed.ps1"
$standsOnce = @{} # its tests lie in a folder that nobody writes in
$gates = "$Lab/out/gates"; $most = 5 # runs of one scenario: a fault that needs more to be seen needs a witness instead
# What the gate may cost (25 December): a line two minutes with all its runs, or its head says why ("# Takes long: ..."), and the whole list an hour and a half on one lane. A new line buys its seconds from an old one.
$lineMost = 120; $allMost = 90 * 60; $fresh = 25 # seconds; the last is a new Windows between two tickets
function Sum([string]$File) { if (Test-Path $File) { (Get-FileHash $File).Hash.Substring(0, 16) } else { throw "there is no $File" } }

# ---- What has to run ----
if (-not $Resume -and -not $Kit) { Write-Host 'NO GATE: say -Kit <zip>'; exit 3 }
if ($Resume) { $dir = "$gates/$Resume"; $g = Get-Content "$dir/gate.json" -Raw | ConvertFrom-Json; $kitSet = $g.kitSet } else { $kitSet = Lay-Kit $Kit $Lab }
if ($Resume -and $g.release2) { $Release2 = $true; if (!$Fixtures) { $Fixtures = $g.release2 } }
if ($Release2) { . "$PSScriptRoot/host/release2.ps1" }
elseif ($Fixtures) { Write-Host 'NO GATE: -Fixtures needs -Release2'; exit 3 }
# Which commit judges which. The lab lies in a worktree of the same repository, so git can be asked from everywhere.
$judge = $null
if (-not $List -and ($Kit -or $g.commits)) {
  try {
    $of = $g ? $g.commits.kit : (Whole-Commit $Lab (Kit-Commit "$Lab/artifacts/rig/sets/$kitSet/zip/version.txt")); $judge = $Tests ? (Whole-Commit $Lab $Tests) : $g ? $g.commits.tests : $of
    if ($no = Why-Not-Judge $Lab $of $judge) { throw $no }; $laid = Lay-Tests $Lab $judge $Lab
  } catch { Write-Host "NO GATE: $_"; exit 3 }
  if ((Resolve-Path "$PSScriptRoot/../..").Path -ne (Resolve-Path $laid).Path) {
    # An older simple script silently collects new switches in $args and
    # would take its default lanes. Check before starting that process.
    if ($Release2 -and !(Test-ReleaseJudge "$laid/tests/sandbox/gate.ps1")) {
      Write-Host "NO GATE: judge $judge cannot take -Release2. Supply -Tests <compatible tests commit>. No lanes started."
      exit 3
    }
    if (-not (Test-Path "$laid/tests/gate.txt")) { Write-Host "NO GATE: commit $($judge.Substring(0, 12)) has no tests/gate.txt, so it is from before a kit was judged by its own commit. Say -Tests <a later one>"; exit 3 }
    # An unchanged resume preview needs only the saved entries, the pinned
    # ticket order and receipts. Older judges print the whole list instead.
    if (!($Release2 -and $Plan -and $Resume -and $judge -eq $g.commits.tests)) {
      $a = @(foreach ($k in $PSBoundParameters.Keys) { if ($k -eq 'Tests') { continue }; "-$k"; if ($PSBoundParameters[$k] -isnot [switch]) { "$($PSBoundParameters[$k])" } }) + '-Tests', $judge
      if ($Release2 -and !$PSBoundParameters.ContainsKey('Lanes')) { $a += '-Lanes', 'vm,vm3,vm5' }
      & ([Environment]::ProcessPath) -NoProfile -File "$laid/tests/sandbox/gate.ps1" @a; exit $LASTEXITCODE
    }
  }
}
# The files of tests/ in which two commits differ, and whether a scenario stands on one of them.
function Changed-Tests([string]$A, [string]$B) { if ($A -eq $B) { return }; git -C $Lab diff --name-only --no-renames $A $B -- ':/tests' }
function Touched($E, $Changed) { if (-not $Changed -or $E.file -or $E.readers) { return $false }; $root = (Resolve-Path "$PSScriptRoot/../..").Path; $f = @((The-Scenarios $PSScriptRoot $Lab $true $E.name).files)[0]; if (-not $f) { return $false }; [bool]@((Stands-On $PSScriptRoot $Lab $f.FullName).files | Where-Object { [IO.Path]::GetRelativePath($root, $_).Replace('\', '/') -in $Changed }).Count }
# The list of the commit that judges, as lines to run or to ask. $Since: what is younger in its tests than the kit.
function Read-List([string]$Path, $Since) {
  $wrong = @(); $silent = @(); $words = @{}
  # A later judge can fix a fixture. The set itself still says what must run.
  if ($Release2) {
    $lines = @(git -C $Lab show "${of}:tests/gate.txt")
    if ($LASTEXITCODE -or !$lines.Count) { Write-Host "NO GATE: cannot read tests/gate.txt at $of"; exit 3 }
  } else { $lines = [IO.File]::ReadAllLines($Path) }
  $entries = @(foreach ($l in $lines) {
    $l = ($l -replace '#.*').Trim(); if (-not $l) { continue }; if ($l -match '^says nothing about: (.+)$') { $silent += $Matches[1]; continue }
    # What it is about, of the four parts of a kit, or "whole": only when the whole gate is asked. Without that word it always is.
    $about = @(if ($l -match '\s+about ((?:noren|shell|commands|session|whole)(?:, (?:noren|shell|commands|session|whole))*)(?=:|\s+if shell has|$)') { $l = $l.Replace($Matches[0], ''); $Matches[1] -split ', ' })
    $needs = if ($l -match '\s+if shell has (\S+)$') { $Matches[1] }; $l = $l -replace '\s+if shell has \S+$'
    # About the kit's files and not a run: host/kit-files.ps1. It needs no lane.
    if ($j = Judge-Files $l "$Lab/artifacts/rig/sets/$kitSet/zip" -Paths (Own-Paths $PSScriptRoot)) {
      if ($Only) { continue }; if (-not $j.looked.Count) { $wrong += "$($j.owner): $($j.name): there is no program in the kit to look at"; continue }
      [pscustomobject][ordered]@{ owner = $j.owner; name = $j.name; loaded = $false; person = $false; on = @(); times = 1; why = $j.why; weak = @(); means = $j.wrong ? ($j.wrong -join '; ') : $null; can = @(); alone = $false; file = (Resolve-Path "$Lab/artifacts/rig/sets/$kitSet/zip").Path; has = $j.wrong; looked = $j.looked }; continue
    }
    # About all runs of this gate together: what Windows told, in each of them, of who opened whom.
    if ($l -match '^([\w-]+):\s*(no program of the kit opens another to read its memory)$') {
      if ($Only) { continue }; [pscustomobject][ordered]@{ owner = $Matches[1]; name = $Matches[2]; loaded = $false; person = $false; on = @(); times = 1; why = 'by what Windows told in every run of this gate'; weak = @(); means = $null; can = @(); alone = $false; readers = $true }; continue
    }
    # "port: dark-wake from lane1-desk": what only the desktop of a real PC can show, by tests/real/<name>.ps1. The gate starts nothing there, as somebody works at it. It takes the result for this very zip.
    # "from any-desk" takes it from whichever real PC it ran on, and the table names that one. What stands behind a colon goes into the table too.
    if ($l -match '^([\w-]+):\s*([\w-]+)\s+from\s+([\w-]+)(?::\s+(\S.*))?$') {
      $owner, $name, $from, $more = $Matches[1, 2, 3, 4]; if ($Only -and $name -notin ($Only -split ',')) { continue }; if ((Lane-Kind $from) -ne 'desktop') { $wrong += "$($owner): $($name): $from is a lane that the gate gives its own turns, so it is 'on $from'"; continue }
      $file = @(Get-Item "$PSScriptRoot/../real/$name.ps1", "$PSScriptRoot/../*/real/$name.ps1" -ErrorAction SilentlyContinue); if ($file.Count -ne 1) { $wrong += "$($owner): $($name): $($file ? 'two scripts for a real PC have that name' : 'there is no such script for a real PC')"; continue }
      $text = [IO.File]::ReadAllText($file[0].FullName); $n = Runs-Needed $text $false
      [pscustomobject][ordered]@{ owner = $owner; name = $name; loaded = $false; person = $false; on = @(); times = $n.times; why = "started by hand on $($from -eq 'any-desk' ? 'any real desktop' : $from)$($n.why ? ", $($n.why)" : '')$($more ? ", $more" : '')"; weak = @(); means = Red-Means $text $false; can = @(); alone = $false; from = $from; card = Needs-Card $text; about = $about }; continue
    }
    if ($l -notmatch '^([\w-]+):\s*([\w-]+)((?:\s+-(?:Loaded|Person))*)(?:\s+on\s+([\w, ]+))?$') { $wrong += "this line says nothing the gate can read: $l"; continue }
    $e = [ordered]@{ owner = $Matches[1]; name = $Matches[2]; loaded = $Matches[3] -match '-Loaded'; person = $Matches[3] -match '-Person'; on = @("$($Matches[4])" -split '[, ]+' | Where-Object { $_ }); about = $about }
    if ($Only -and $e.name -notin ($Only -split ',')) { continue }
    $file = @((The-Scenarios $PSScriptRoot $Lab $true $e.name).files)
    if ($file.Count -ne 1) { $wrong += "$($e.owner): $($e.name): there is no such scenario in this commit, or two"; continue }
    if ($lacks = @((Stands-On $PSScriptRoot $Lab $file[0].FullName).lacks)) { $wrong += "$($e.owner): $($e.name) needs what this commit does not have, in guest or in given.txt: $($lacks -join ', ')"; continue }
    $text = [IO.File]::ReadAllText($file[0].FullName); $n = Runs-Needed $text $e.loaded
    if ($n.times -gt $most) { $wrong += "$($e.owner): $($e.name) wants $($n.times) runs ($($n.why)). A fault as rare as that needs a witness, a log or an invariant, and not repeats"; continue }
    $can = @(The-Lanes | Where-Object { (-not $e.on -or ($_ -replace '^vm\d$', 'vm') -in $e.on) -and -not ($e.loaded -and $_ -ne 'lane2') -and -not ($e.person -and (Lane-Kind $_) -ne 'machine') -and -not (Not-On $_ $e.name $text) })
    if (-not $can) { $wrong += "$($e.owner): $($e.name) can run in none of the lanes it names"; continue }
    $e.times = $n.times; $e.why = $n.why; $e.weak = @(Weak-Spots $text); $e.means = Red-Means $text $e.loaded; $e.long = Takes-Long $text; $e.can = $can; $e.alone = $e.loaded -or $e.person -or (Wants-New $text); if (Touched $e $Since) { $e.mended = $judge.Substring(0, 12) }
    # Something that not every shell can do yet. The word it goes by lies in the program.
    if ($needs) { $exe = "$Lab/artifacts/rig/sets/$kitSet/artifacts/port/qs/bin/quickshell.exe"; if (-not $words.ContainsKey($exe)) { $b = [IO.File]::ReadAllBytes($exe); $words[$exe] = [Text.Encoding]::Latin1.GetString($b), [Text.Encoding]::Unicode.GetString($b) }; if (-not @($words[$exe] | Where-Object { $_.Contains($needs) })) { $e.times = 0; $e.why = "this shell has no $needs" } }
    [pscustomobject]$e
  })
  if ($wrong) { $wrong | ForEach-Object { Write-Host "NO GATE: $_" }; exit 3 }
  if (-not $entries) { Write-Host 'NO GATE: nothing to run'; exit 3 }
  # What it does not ask, by name: the scenarios of this commit that are in no line.
  $others = @((The-Scenarios $PSScriptRoot $Lab $true).files | ForEach-Object BaseName | Where-Object { $_ -notin $entries.name } | Sort-Object); if ($others -and -not $Only -and -not $List) { $silent += "$($others.Count) scenario$($others.Count -eq 1 ? '' : 's') of its commit, named below" }
  [pscustomobject]@{ entries = $entries; silent = $silent; others = $others }
}
# The gate before, for -Since: whole, and at its end. After several short ones the last whole one still stands, so nothing adds up unseen.
function Read-Since([string]$Id, [string]$Kit, [string]$Commit) {
  $f = "$gates/$Id"; $b = try { Get-Content "$f/gate.json" -Raw | ConvertFrom-Json } catch { }; $t = try { Get-Content "$f/table.json" -Raw | ConvertFrom-Json } catch { }
  if ($no = if (-not $b -or -not $t) { 'there is no such gate' } elseif ($b.since) { "it was itself only by what changed. Say the whole one before it, $($b.since.gate)" } elseif ($b.only -or -not $b.commits) { 'it was only a part of one' } elseif (-not $t.ended) { 'it has not ended' }) { throw "-Since $($Id): $no" }
  $c = Changed-Parts $Lab $b.kitSet $b.commits.kit $Kit $Commit; $files = [ordered]@{}; foreach ($p in $c.Keys) { $files[$p] = "$(@($c[$p] | Select-Object -First 3) -join ', ')$($c[$p].Count -gt 3 ? " and $($c[$p].Count - 3) more" : '')" }
  [pscustomobject]@{ gate = $Id; kit = Split-Path $b.kit -Leaf; judge = $b.commits.tests; parts = @($c.Keys); files = [pscustomobject]$files; stood = @($t.rows | Select-Object scenario, loaded, person, verdict) }
}
function By-What-Changed($List, $S) {
  $new = @(Changed-Tests $S.judge $judge); $r = Who-Is-Asked $List.entries @($S.parts) $S.stood { param($E) Touched $E $new }; $List.entries = @($r.asked); $List | Add-Member spared @($r.spared | ForEach-Object { "$($_.name)$($_.loaded ? ', loaded' : '')$($_.person ? ', as a person' : '')" })
  if ($n = @($r.spared).Count) { $List.silent = @($List.silent) + "$n line$($n -eq 1 ? '' : 's') that $($n -eq 1 ? 'was' : 'were') green in $($S.gate) and $($n -eq 1 ? 'is' : 'are') about nothing that changed since, named below" }; $List
}
$saveJudge = $false
if ($Release2) {
  if ($Only -or $Since -or $List -or $FirstScenario -or $PauseAfterFirst -or $Early -or ($Resume -and !$g.release2)) {
    Write-Host 'NO GATE: Release 2 needs its own whole gate without other ordering options'; exit 3
  }
  if (!$PSBoundParameters.ContainsKey('Lanes')) { $Lanes = 'vm,vm3,vm5' }
  if ($Lanes -ne 'none' -and @($Lanes.Split(',') | Where-Object { $_ -notin 'vm','vm3','vm5','lane2' }).Count) {
    Write-Host 'NO GATE: Unknown release lane'; exit 3
  }
  if (!$Resume -and @('vm','vm3','vm5' | Where-Object { $_ -notin $Lanes.Split(',') }).Count) { Write-Host 'NO GATE: Start all three release lanes together'; exit 3 }
  if (!$Plan -or $PSBoundParameters.ContainsKey('Fixtures')) {
    try {
      if ($Fixtures -notmatch '^[a-f0-9]{32}$') { throw 'Run release2-fixtures.ps1 first and supply its -Fixtures id' }
      $proof = Get-Content -LiteralPath "$Lab/out/fixtures/$Fixtures.json" -Raw | ConvertFrom-Json
      Assert-ReleaseFixtures $Lab $proof $judge
    } catch { Write-Host "NO GATE: $_"; exit 3 }
  }
}
if ($Resume) {
  if ($Since) { Write-Host 'NO GATE: a gate that goes on stays what it was, whole or by what changed. -Since is for a new one'; exit 3 }
  # Another commit's tests than until now: what they change runs again, everything if it is the rig itself, and older results of those lines no longer count.
  if ($g.commits -and $judge -ne $g.commits.tests) {
    $now = @(Changed-Tests $g.commits.tests $judge); $all = @($now | Where-Object { $_ -match '^tests/sandbox/(run|prepare|Standins)\.ps1$|^tests/sandbox/guest/[^/]+$|^tests/sandbox/host/(box-|needed|load)' }); $by = $judge.Substring(0, 12)
    # Its list too. What has run for a line that is still there goes on counting, and a line that is gone is named.
    if (($g.since -or $now -contains 'tests/gate.txt') -and -not $g.only) {
      $was = @{}; foreach ($e in $g.entries) { $was["$($e.name) $($e.loaded) $($e.person)"] = $e }; $l = Read-List "$PSScriptRoot/../gate.txt" @(Changed-Tests $g.commits.kit $judge); if ($g.since) { $l = By-What-Changed $l $g.since; $g | Add-Member spared $l.spared -Force }
      foreach ($e in $l.entries) { $k = "$($e.name) $($e.loaded) $($e.person)"; if ($was[$k].since) { $e | Add-Member since $was[$k].since -Force }; $was.Remove($k) }
      $g.entries = @($l.entries); $g | Add-Member others $l.others -Force; $g.silent = @($l.silent) + @($was.Values | ForEach-Object { "$($_.name)$($_.loaded ? ', loaded' : '')$($_.person ? ', as a person' : ''), which this gate asked until its list changed at $by" })
    }
    foreach ($e in $g.entries) { $its = Touched $e $now; if ($its) { $e | Add-Member mended $by -Force }; if ($its -or ($all -and -not $e.file -and -not $e.from -and -not $e.readers)) { $e | Add-Member since (Get-Date) -Force } }
    $g.commits.tests = $judge; $g.commits | Add-Member changed @(Changed-Tests $g.commits.kit $judge) -Force
    $saveJudge = $true
  }
}
else {
  $changed = @(if ($judge) { Changed-Tests $of $judge }); $l = Read-List ($List ? $List : "$PSScriptRoot/../gate.txt") $changed; $kitSum = Sum $Kit; $before = $null
  if ($Since) { if ($Only -or -not $judge) { Write-Host 'NO GATE: -Since goes with the whole list of a commit, and with no part of it'; exit 3 }; try { $before = Read-Since $Since $kitSet $of } catch { Write-Host "NO GATE: $_"; exit 3 }; $l = By-What-Changed $l $before }
  # What is under test, by the files that a run can have used. Each run writes down what it had, and one that had something else doesn't count.
  $a = "$Lab/artifacts/rig/sets/$kitSet/artifacts"; $sums = [ordered]@{ kit = [ordered]@{ zip = $kitSum; shell = Sum "$a/port/qs/bin/quickshell.exe"; commands = Sum "$a/cmds/winmakase-omarchy.exe"; noren = Sum "$a/noren/winmakase-hypr.exe" } }
  $started = Get-Date; $id = "kit-$(([IO.Path]::GetFileNameWithoutExtension($Kit) -split '-')[-1])-$($started.ToString('MMdd-HHmmss'))"; $dir = "$gates/$id"
  $g = [pscustomobject]@{ id = $id; started = $started; kit = $Kit; kitSet = $kitSet; commits = $(if ($judge) { [pscustomobject]@{ kit = $of; tests = $judge; changed = $changed } }); since = $before; spared = $l.spared; only = $Only ? $Only : $List ? "the list $List" : ''; silent = $l.silent; others = $l.others; sums = (ConvertTo-Json $sums | ConvertFrom-Json); entries = $l.entries }
}
$open = @(The-Lanes | Where-Object { $_ -in ($Lanes -split ',') }); $began = [datetime]$g.started
if ($Release2) {
  try { $tickets = Get-ReleaseTickets $g.entries "$laid/tests/sandbox/host/release2.psd1" } catch { Write-Host "NO GATE: $_"; exit 3 }
  if ($Resume -and $Fixtures -ne $g.release2) { $saveJudge = $true }
  $g | Add-Member release2 $Fixtures -Force
}
if ($saveJudge -and (!$Release2 -or !$Plan)) { [IO.File]::WriteAllText("$dir/gate.json", (ConvertTo-Json $g -Depth 5)) }

# How long each took the last time it ended with a result, in seconds. One that never ran is taken for five minutes.
$took = @{}; $never = @{}
function Took($E) {
  $k = "$($E.name) $($E.loaded) $($E.person)"
  if (-not $took.ContainsKey($k)) {
    $took[$k] = 300; $never[$k] = $true
    foreach ($d in [IO.Directory]::GetDirectories("$Lab/out", "$($E.name)-*") | Where-Object { (Split-Path $_ -Leaf) -match "^$([regex]::Escape($E.name))-\d{4}-\d{6}$" } | Sort-Object { [IO.Directory]::GetCreationTimeUtc($_) } -Descending) {
      $r = try { Get-Content "$d/result.json" -Raw -ErrorAction Stop | ConvertFrom-Json } catch { }; if ($r -and -not $r.notResult -and $r.host.seconds -gt 5 -and [bool]$r.host.loaded -eq $E.loaded -and [bool]$r.host.person -eq [bool]$E.person) { $took[$k] = [int]$r.host.seconds; $never[$k] = $false; break }
    }
  }
  $took[$k]
}

# ---- What there is of it ----
# The runs of this gate for one line of the list, from their own results.
$read = @{}
function Runs-Of($E) {
  foreach ($d in [IO.Directory]::GetDirectories("$Lab/out", "$($E.name)-*")) {
    if ((Split-Path $d -Leaf) -notmatch "^$([regex]::Escape($E.name))-\d{4}-\d{6}$" -or [IO.Directory]::GetCreationTime($d) -lt ($E.since ? [datetime]$E.since : $began.AddMinutes(-1))) { continue }
    if (-not $read.ContainsKey($d)) { $r = try { Get-Content "$d/result.json" -Raw -ErrorAction Stop | ConvertFrom-Json } catch { }; if (-not $r) { continue }; $read[$d] = $r }
    $r = $read[$d]; if ($r.host.gate -ne $g.id -or [bool]$r.host.loaded -ne $E.loaded -or [bool]$r.host.person -ne [bool]$E.person) { continue }
    # Whether what the run was given is what is under test, and which of that ran: the guest writes down every program that started, by the sum of its file, and says "ground:" when one isn't the kit's.
    $b = $r.ran.builds; $should = $g.sums.kit; $given = @(if ($b.qs) { , @('shell', $b.qs) }; if ($b.cmds) { , @('commands', $b.cmds) }; if ($b.noren) { , @('noren', $b.noren) }; if ($b.install) { , @('zip', $b.install) })
    $other = @($given | Where-Object { $_[1] -notmatch $should.($_[0]) } | ForEach-Object { $_[0] })
    $had = @(foreach ($p in $r.ground.programs) { if ($p -match '^(.+) (\w{16}) x\d+ ') { $path, $sum = $Matches[1, 2]; $which = @($should.PSObject.Properties | Where-Object Value -eq $sum)[0].Name; if ($which) { $which } elseif ($path -like 'C:\t\hypr\winmakase-hypr.exe') { 'the older stand-in' } } }; if ($b.install) { 'zip' })
    [pscustomobject]@{ opened = [pscustomobject]@{ readers = $r.ground.readers; barred = $r.ground.elevated -eq $false }; dir = $d; lane = $r.host.place; seconds = $r.host.seconds; scenario = $r.ran.scenario; had = @($had | Select-Object -Unique); after = "$(if ("$(@($r.notes | Where-Object name -eq 'in front when the scenario began')[0].value)" -match ', after (\S+)$' ) { $Matches[1] })" # who had the same Windows before it
      state = if ($other) { 'other build' } elseif ($r.notResult) { 'no result' } elseif ($null -eq $r.pass) { 'not comparable' } elseif ($r.pass) { 'green' } else { 'red' }
      said = if ($other) { "it ran with another $($other -join ' and ') than the one under test" } elseif ($r.notResult) { "$($r.notResult)" } else { @($r.checks | Where-Object { -not $_.pass } | ForEach-Object { "$($_.name): $($_.value)" }) } }
  }
}
# The runs on a real PC's own desktop with this very zip: LAB/out/real/<the first 16 of its sum>/<name>/<run>/result.json. Its format is in tests/real/result.ps1.
function Runs-From($E) {
  $of = "$Lab/out/real/$($g.sums.kit.zip)/$($E.name)"; if (-not (Test-Path $of)) { return }
  foreach ($f in [IO.Directory]::GetFiles($of, 'result.json', 'AllDirectories') | Sort-Object) {
    $r = try { Get-Content $f -Raw | ConvertFrom-Json } catch { }; if ($r -and $r.place -ne $E.from -and ($E.from -ne 'any-desk' -or "$($r.place)" -notlike '*-desk')) { continue } # another PC's, which has a line of its own
    $none = if (-not $r) { 'its result cannot be read' } elseif ("$($r.zip)" -notmatch "^$($g.sums.kit.zip)") { 'it does not say that it ran with this zip' } elseif ($E.card -and -not "$($r.card)".Trim()) { 'no real graphics card drew there' } elseif ($r.notResult) { "$($r.notResult)" } elseif (-not @($r.checks).Count) { 'it looked at nothing' }
    $not = @($r.checks | Where-Object { -not $_.pass }); $ended = try { [datetime]$r.ended } catch { [IO.File]::GetLastWriteTime($f) }
    [pscustomobject]@{ ended = $ended; by = "$($r.by)" ? "$($r.by)" : 'nobody says who'; dir = Split-Path $f; lane = $r ? "$($r.place)" : $E.from; note = "$(@(Get-Content "$(Split-Path $f)/run.txt" -ErrorAction SilentlyContinue | Where-Object { $_ -match '^NOTE ' })[0])" -replace '^NOTE '; seconds = [int]$r.seconds; scenario = "$($r.script)"; had = @('zip'); state = $none ? 'no result' : $not ? 'red' : 'green'; said = @($none ? $none : @($not | ForEach-Object { "$($_.name): $($_.value)" })) }
  }
}
# Who opened whom, over all runs of this gate that there are: a red names program, target, rights and run. A run in which Windows told nothing leaves the question open.
# But for one whose rig is an ordinary account, as in install-ordinary-150: Windows shows its list to administrators only. It is named, and the others are judged (25 December: with it the line could never be green).
function Judge-Readers($Rows) {
  $all = @($Rows | ForEach-Object runs | Where-Object { $_.opened }); $by = @($all | Where-Object { $null -ne $_.opened.readers -and @($_.opened.readers).Count }); $dark = @($all | Where-Object { $null -eq $_.opened.readers }); $barred = @($dark | Where-Object { $_.opened.barred }); $blind = @($dark | Where-Object { -not $_.opened.barred })
  $of = { "not seen in $(@($args[0] | ForEach-Object { Split-Path $_.dir -Leaf }) -join ', ')" }
  # Git's own programs do it among themselves, as bash starts its children that way. That passes (the operator, 25 December 2026: "git looking at itself"), and it is still named, last and by that name. Nothing else passes: Git's programs opening any other program is red, and so is any program opening Git's.
  $git = "^git's programs opened git's programs with "; $lines = @($by | ForEach-Object { $d = Split-Path $_.dir -Leaf; $_.opened.readers | ForEach-Object { "$_ ($d)" } }); $own = @($lines | Where-Object { $_ -match $git }); $others = @($lines | Where-Object { $_ -notmatch $git })
  $said = @($others; if ($own) { "$($others ? 'and' : 'only') Git's own programs one another, $($own.Count) times: $($own -join ', ')" }; if ($blind) { & $of $blind }; if ($barred) { "$(& $of $barred), as that run's own account may not read Windows' list" })
  $state = if ($others) { 'red' } elseif ($blind -or $all.Count -eq $barred.Count) { 'no result' } else { 'green' }; [pscustomobject]@{ state = $state; said = @($said); open = [bool]@($Rows | Where-Object verdict -eq 'open') }
}
# Where each line of the list stands. What gave no result is run again, twice at most.
function Stand {
  $rows = @(Stand-Runs); foreach ($e in $g.entries | Where-Object readers) {
    $j = Judge-Readers $rows; $v = if ($j.state -eq 'red') { 'RED' } elseif ($j.open) { 'open' } elseif ($j.state -eq 'green') { 'GREEN' } else { 'NO RESULT' }; $is = if ($j.open -and $j.state -ne 'red') { 'open' } else { $j.state }
    $rows += [pscustomobject]@{ entry = $e; runs = @(if ($is -ne 'open') { [pscustomobject]@{ dir = $dir; lane = 'all'; seconds = 0; scenario = ''; had = @(); state = $is; said = $j.said } }); green = [int]($v -eq 'GREEN'); red = [int]($v -eq 'RED'); none = 0; lacks = 0; verdict = $v }
  }
  $rows
}
# A run whose ground was not as the test needs says nothing about the kit, so it is run again. But when the same set-up fails in every run, the kit may be what does it: Start that comes open by itself was
# never asked for by a test. So then it is red, in the set-up's own words, and somebody reads it.
function Same-Set-Up($Runs) {
  $s = @($Runs | ForEach-Object { if ($_.state -eq 'no result' -and "$(@($_.said)[0])" -match '^(?:NOT A RESULT: )?set-up\b[:, ]*([^:]+)') { $Matches[1].Trim() } }); if ($s.Count -gt 2 -and $s.Count -eq $Runs.Count -and @($s | Select-Object -Unique).Count -eq 1) { $s[0] }
}
function Stand-Runs {
  foreach ($e in $g.entries | Where-Object { -not $_.readers }) {
    if ($e.file) { $ok = -not @($e.has).Count; [pscustomobject]@{ entry = $e; runs = @([pscustomobject]@{ dir = $e.file; lane = 'none'; seconds = 0; scenario = ''; had = @(); state = $ok ? 'green' : 'red'; said = @($e.has) }); green = [int]$ok; red = [int](-not $ok); none = 0; lacks = 0; verdict = $ok ? 'GREEN' : 'RED' }; continue }
    $runs = @($e.from ? (Runs-From $e) : (Runs-Of $e)); $same = Same-Set-Up $runs; if ($same) { foreach ($r in $runs) { $r.state = 'red'; $r.said = @("its set-up failed the same way each time, $($same): $(@($r.said)[0])") } }; $green = @($runs | Where-Object state -eq 'green').Count; $red = @($runs | Where-Object state -eq 'red').Count; $none = $runs.Count - $green - $red
    $lacks = [math]::Max(0, $e.times - $green); if ($red -or $none -gt 2 -or $e.from) { $lacks = 0 } # after a red the others would change nothing
    $verdict = if (-not $e.times) { 'NOT FOR THIS SHELL' } elseif ($red) { 'RED' } elseif ($green -ge $e.times) { if (@($runs | Where-Object state -eq 'green' | ForEach-Object scenario | Select-Object -Unique).Count -gt 1) { 'CHANGED' } else { 'GREEN' } } elseif ($lacks) { 'open' } else { 'NO RESULT' }
    [pscustomobject]@{ entry = $e; runs = $runs; green = $green; red = $red; none = $none; lacks = $lacks; verdict = $verdict; same = $same }
  }
}

# ---- The table ----
# How old a result from a real PC's desktop is, who started it, and the first thing that it notes of its ground, such as the scanner's state: nobody sees that in the gate's own times.
function Say-Old($Runs) { foreach ($r in $Runs | Where-Object { $_.ended }) { $h = ((Get-Date) - $r.ended).TotalHours; "$($r.state), $($h -lt 1 ? "$([math]::Max(0, [int]($h * 60))) minutes" : $h -lt 48 ? "$([math]::Round($h, 1)) hours" : "$([int]($h / 24)) days") old, started by $($r.by)$($r.note ? ". On its ground: $($r.note)" : '')" } }
function Esc($Text) { [Net.WebUtility]::HtmlEncode("$Text") }
# What each line costs with all its runs, the longest first: by this gate's own runs where there is one, or else by the last time it ran. And the whole list on one lane, with a new Windows for each ticket.
function Costs($Rows) {
  @(foreach ($r in $Rows | Where-Object { @($_.entry.can).Count -and $_.entry.times }) {
    $e = $r.entry; $ran = @($r.runs | Where-Object { $_.state -in 'green', 'red' -and $_.seconds } | ForEach-Object { [int]$_.seconds } | Sort-Object); $one = $ran ? $ran[[math]::Floor($ran.Count / 2)] : (Took $e)
    [pscustomobject]@{ name = "$($e.name)$($e.loaded ? ' -Loaded' : '')$($e.person ? ' -Person' : '')"; owner = $e.owner; times = $e.times; one = $one; all = $one * $e.times; why = $e.long; alone = $e.alone; never = -not $ran -and $never["$($e.name) $($e.loaded) $($e.person)"] }
  }) | Sort-Object all -Descending -Stable
}
function On-One-Lane($Costs) { $s = ($Costs | Measure-Object all -Sum).Sum; $s + $fresh * ((@($Costs | Where-Object alone) | Measure-Object times -Sum).Sum + [math]::Ceiling($s / 2700)) }
function Say-Cost($C) { "$($C.name) $($C.never ? 'has no time yet' : $C.times -gt 1 ? "$($C.times) x $($C.one) = $($C.all) s" : "$($C.all) s")" }
# The sentence under the table: the whole of it against its limit, and who is over his two minutes without a reason.
function Say-Costs($Costs) {
  $s = On-One-Lane $Costs; $over = @($Costs | Where-Object { $_.all -gt $lineMost -and -not $_.why -and -not $_.never })
  "On one lane $($g.since ? 'these lines take' : 'the whole list takes') $([math]::Round($s / 60)) minutes$($s -gt $allMost ? ", which is $([math]::Round(($s - $allMost) / 60)) more than it may" : ", and it may take $($allMost / 60)"). $($over ? "Longer than $lineMost s, and no reason in their heads: $(@($over | ForEach-Object { "$($_.owner)'s $(Say-Cost $_)" }) -join ', ')" : "Every line that takes longer than $lineMost s says why")"
}
# What ran for somebody else on this gate's lanes between two of its own runs, by the results themselves: that long its lines waited, by the coordinator's word in first.txt or while it was cut off.
function In-Between($Rows) {
  $lanes = @($Rows | ForEach-Object { $_.runs } | Where-Object { -not $_.ended -and $_.lane -ne 'none' }); if (-not $lanes) { return }; $last = @($lanes | ForEach-Object { [IO.Directory]::GetCreationTime($_.dir) } | Sort-Object)[-1]
  $o = @(foreach ($d in [IO.Directory]::GetDirectories("$Lab/out")) {
    $made = [IO.Directory]::GetCreationTime($d); if ($made -lt $began -or $made -gt $last -or (Split-Path $d -Leaf) -notmatch '^(.+)-\d{4}-\d{6}$') { continue }; $name = $Matches[1]
    if (-not $read.ContainsKey($d)) { $r = try { Get-Content "$d/result.json" -Raw -ErrorAction Stop | ConvertFrom-Json } catch { }; if (-not $r) { continue }; $read[$d] = $r }
    $h = $read[$d].host; if ($h.gate -ne $g.id -and $h.seconds -gt 0 -and $h.place -in $lanes.lane) { [pscustomobject]@{ lane = $h.place; name = $name; seconds = [int]$h.seconds } }
  })
  foreach ($l in $o | Group-Object lane | Sort-Object Name) { "On $($l.Name) its lines waited for others, $([math]::Max(1, [math]::Round(($l.Group | Measure-Object seconds -Sum).Sum / 60))) min: $(@($l.Group | Group-Object name | ForEach-Object { "$($_.Name)$($_.Count -gt 1 ? ", $($_.Count) times" : '')" }) -join '; ')" }
}
# What this gate is, for its head and for whoever reads one line of it only: the whole one, or by what changed.
function Kind { if ($g.only) { 'only a part' } elseif ($g.since) { "by what changed since $($g.since.kit): $(@($g.since.parts).Count ? @($g.since.parts) -join ', ' : 'nothing')" } else { 'the whole gate' } }
function Write-Table($Rows, [bool]$Ended) {
  $all = @($Rows); $green = @($all | Where-Object verdict -eq 'GREEN').Count; $not = @($all | Where-Object verdict -eq 'NOT FOR THIS SHELL').Count; $red = @($all | Where-Object verdict -eq 'RED').Count; $open = @($all | Where-Object verdict -eq 'open').Count; $spent = [int]((Get-Date) - $began).TotalMinutes
  $word = if ($red) { 'RED' } elseif ($green -and $green + $not -eq $all.Count) { $g.only ? 'GREEN, but only a part of the gate' : "GREEN, $(Kind)" } elseif ($Ended) { 'NOT GREEN' } else { 'RUNNING' }
  # One line that says it all: what each red means, by the scenario's own words or else by the check that was not so.
  $why = @(foreach ($r in $all | Where-Object verdict -eq 'RED') {
    $first = @(@($r.runs | Where-Object state -eq 'red')[0].said)[0]; $means = $r.entry.means -and -not $r.same ? $r.entry.means : ('{0}: not so, "{1}"' -f "$($r.entry.name)$($r.entry.loaded ? ', loaded' : '')$($r.entry.person ? ', as a person at his own desk' : '')", ("$first" -split ': ')[0]); $in = "$(@($r.runs | Where-Object { $_.state -eq 'red' -and $_.after })[0].after)"; "$means, $($r.red) of $($r.runs.Count)$(if ($in) { ", in a Windows that $in had used" })"
  })
  if (-not $why -and $Ended -and $word -eq 'NOT GREEN') { $why = @(foreach ($r in $all | Where-Object verdict -notin 'GREEN', 'NOT FOR THIS SHELL') { "$($r.entry.name) $($r.verdict)" }) }; $line = "$word$($why ? ": $($why -join '; ')" : '')"; if ($g.silent) { $line += ". It says nothing about $($g.silent -join ', nor about ')" }
  # A green after a run that was set aside is a green, and still somebody should look at why: a set-up that fails can be the kit's own fault.
  if ($aside = @($all | Where-Object { $_.verdict -eq 'GREEN' -and $_.none } | ForEach-Object { $x = @($_.runs | Where-Object state -ne 'green')[0]; $s = "$(@($x.said)[0])"; "$($_.entry.name), as $($s.Substring(0, [math]::Min(110, $s.Length)))" })) { $line += ". Green only when run again: $($aside -join '; ')" }
  $colour = @{ GREEN = '#2f9e6e'; RED = '#d1495b'; open = '#7a8699'; 'NO RESULT' = '#c98a1b'; CHANGED = '#c98a1b' }
  $body = foreach ($r in $all) {
    $e = $r.entry; $where = @($r.runs | ForEach-Object lane | Select-Object -Unique) -join ', '; $files = @($r.runs | ForEach-Object had | Select-Object -Unique) -join ', '
    $now = @($at | Where-Object { $_.jobs -contains $e } | ForEach-Object { "$($_.lane)$($_.begun ? '' : ', waits')" }) -join '; '
    $used = @($r.runs | Where-Object after | ForEach-Object after | Select-Object -Unique) -join ', '
    $links = @($r.runs | ForEach-Object { "<a href=""file:///$($_.dir.Replace('\', '/'))"" title=""$(Esc $_.state)"">$(Esc ((Split-Path $_.dir -Leaf) -replace "^$([regex]::Escape($e.name))-"))</a>" }) -join ' '
    "<tr><td>$(Esc $e.name)$($e.loaded ? ' <i>loaded</i>' : '')$($e.person ? ' <i>as a person</i>' : '')$(if ($e.why) { "<div class=why>$($e.times -gt 1 ? "$($e.times) times: " : '')$(Esc $e.why)</div>" })$(if ($e.mended) { "<div class=why>scenario mended at $(Esc $e.mended)</div>" })$(if ($g.since -and $e.because) { "<div class=why>asked: $(Esc $e.because)</div>" })$(foreach ($s in Say-Old $r.runs) { "<div class=why>$(Esc $s)</div>" })$(if ($e.weak) { "<div class=why>$(Esc ($e.weak -join ', '))</div>" })</td><td>$(Esc $e.owner)</td><td>$(Esc $where)$(if ($used) { "<div class=why>after $(Esc $used)</div>" })$(if ($now) { "<div class=why>now: $(Esc $now)</div>" })</td><td>$(Esc $files)</td><td class=n>$($r.green) of $($e.times)</td><td class=v style=""color:$($colour[$r.verdict])"">$($r.verdict)</td><td class=n>$(@($r.runs | ForEach-Object seconds) -join ', ')</td><td>$links</td></tr>"
    foreach ($x in $r.runs | Where-Object state -ne 'green') { "<tr class=said><td colspan=8><b>$(Esc $x.state)</b> $(Esc (@($x.said | Select-Object -First 4 | ForEach-Object { "$_".Substring(0, [math]::Min(300, "$_".Length)) }) -join ' | '))</td></tr>" }
  }
  $sums = @(foreach ($s in $g.sums.PSObject.Properties) { "<li><b>the kit, $(Esc (Split-Path $g.kit -Leaf))</b> $(@($s.Value.PSObject.Properties | ForEach-Object { "$(Esc $_.Name) <code>$($_.Value)</code>" }) -join ', ')</li>" }) -join ''
  $c = $g.commits; $by = if (-not $c) { 'It was judged by tests as they lay in a folder, and by no commit' } elseif ($c.kit -eq $c.tests) { "The kit and the tests that judge it are of one commit, <code>$($c.kit.Substring(0, 12))</code>" } else { "The kit is of commit <code>$($c.kit.Substring(0, 12))</code>. It is judged by the tests of <code>$($c.tests.Substring(0, 12))</code>, which descends from it and differs in $(@($c.changed).Count) files of tests/ and in nothing else" }
  $html = @"
<!doctype html><meta charset=utf-8><meta http-equiv=refresh content=20><meta name=viewport content="width=device-width"><title>Gate $(Esc $g.id)</title>
<style>:root{color-scheme:light dark}body{font:15px/1.45 system-ui;margin:2rem auto;max-width:1200px;padding:0 1rem}h1{font-size:1.3rem;margin:0}.word{font-size:1.6rem;line-height:1.25;font-weight:700;margin:.2rem 0}table{border-collapse:collapse;width:100%;margin-top:1rem}td,th{text-align:left;padding:.35rem .6rem;border-top:1px solid #8884;vertical-align:top}.n{text-align:right;white-space:nowrap}.v{font-weight:700;white-space:nowrap}.why{opacity:.65;font-size:.85em}.said td{border:0;padding-top:0;font-size:.88em}ul{list-style:none;padding:0}a{white-space:nowrap}</style>
<h1>Gate $(Esc $g.id), $(Esc (Kind))</h1><div class=word>$(Esc $line)</div>
<div>$green of $($all.Count) green, $red red, $open open$($not ? ", $not not for this shell" : ''). $($Ended ? 'It took' : 'So far') $spent minutes, from $($began.ToString('HH:mm')).$($Ended ? '' : ' This page renews itself.')</div>
$(foreach ($w in In-Between $all) { "<div>$(Esc $w).</div>" })
<div>$by.</div>
$(if ($n = @($all | ForEach-Object { $_.runs } | Where-Object after).Count) { "<div>$n of its runs had a Windows that another line had used before. Each says after which.</div>" })
$(if ($g.since) { "<div>Asked are the lines about what is another than in $(Esc $g.since.kit), those that were not green in $(Esc $g.since.gate) or whose test changed since, and the core. $(@($g.since.files.PSObject.Properties | ForEach-Object { "<b>$(Esc $_.Name)</b>: $(Esc $_.Value)" }) -join '. ').</div>" })
<ul>$sums</ul>
<table><tr><th>scenario<th>owner<th>lane<th>files under test<th class=n>green<th>verdict<th class=n>seconds<th>runs</tr>
$($body -join "`n")
</table>
$(if ($costs = @(Costs $all)) { "<p><b>$(Esc (Say-Costs $costs)).</b></p><table><tr><th>the ten longest lines<th>owner<th class=n>seconds<th>why so long</tr>$(@($costs | Select-Object -First 10 | ForEach-Object { "<tr><td>$(Esc $_.name)</td><td>$(Esc $_.owner)</td><td class=n>$(Esc ((Say-Cost $_).Substring($_.name.Length + 1)))</td><td>$(Esc $_.why)</td></tr>" }) -join '')</table>" })
$(if ($g.spared) { "<details><summary>$(@($g.spared).Count) lines are about nothing that changed and were green in $(Esc $g.since.gate), so they were not asked</summary>$(Esc (@($g.spared) -join '; '))</details>" })
$(if ($g.others) { "<details><summary>$(@($g.others).Count) scenarios of its commit are in no line of the list, so this says nothing about them</summary>$(Esc ($g.others -join ', '))</details>" })
"@
  [IO.File]::WriteAllText("$dir/table.html", ($Ended ? $html.Replace('<meta http-equiv=refresh content=20>', '') : $html))
  [IO.File]::WriteAllText("$dir/table.json", (ConvertTo-Json @{ gate = $g.id; kind = Kind; since = $g.since; spared = @($g.spared | Where-Object { $_ }); word = $word; line = $line; ended = $Ended; minutes = $spent; commits = $g.commits; sums = $g.sums; rows = @($all | ForEach-Object { [ordered]@{ scenario = $_.entry.name; loaded = $_.entry.loaded; person = $_.entry.person; owner = $_.entry.owner; mended = $_.entry.mended; lanes = @($_.runs | ForEach-Object lane | Select-Object -Unique); after = @($_.runs | ForEach-Object after); green = $_.green; of = $_.entry.times; red = $_.red; none = $_.none; verdict = $_.verdict; runs = @($_.runs | ForEach-Object dir) } }) } -Depth 5))
  $line
}
function Say($Text) { "$((Get-Date).ToString('HH:mm:ss')) $Text" | Out-Host }

# ---- Handing it out ----
$at = [Collections.Generic.List[object]]::new() # the tickets: the lane, the process, the jobs in it, what it printed
function Begin([string]$Lane, $Jobs) {
  $script:n++; $log = "$dir/$Lane-$($script:n).txt"; $first = $Jobs[0]
  $i = [Diagnostics.ProcessStartInfo]::new([Environment]::ProcessPath); $i.CreateNoWindow = $true; $i.RedirectStandardOutput = $true; $i.RedirectStandardError = $true; $i.WorkingDirectory = $PSScriptRoot
  $a = @('-NoProfile', '-File', "$PSScriptRoot/run.ps1", '-Gate', $g.id, '-Place', $Lane, '-Scenario', ($Jobs.name -join ','), '-TimeoutMinutes', [math]::Min(14, [math]::Ceiling((@($Jobs | ForEach-Object { Took $_ }) | Measure-Object -Maximum).Maximum / 60 * 1.5 + 3)), '-WaitMinutes', 600, '-Lab', $Lab)
  if ($first.alone) { $a += '-Fresh' }; if ($first.loaded) { $a += '-Loaded' }; if ($first.person) { $a += '-Person' }
  $a += '-Set', $g.kitSet
  foreach ($x in $a) { $i.ArgumentList.Add("$x") }
  $p = [Diagnostics.Process]::Start($i); $to = [IO.FileStream]::new($log, 'Create', 'Write', 'ReadWrite, Delete', 0); $null = $p.StandardOutput.BaseStream.CopyToAsync($to); $null = $p.StandardError.ReadToEndAsync()
  $at.Add(@{ lane = $Lane; p = $p; jobs = @($Jobs); log = $log; begun = $false; since = Get-Date; ends = $p.WaitForExitAsync() }); Say "$($Lane): $(@($Jobs | ForEach-Object { "$($_.name)$($_.loaded ? ' loaded' : '')$($_.person ? ' as a person' : '')" }) -join ', ')"
}
# Whether a ticket has its turn, and so a Windows: before that nothing is lost when it is taken back.
function Begun($T) { if (-not $T.begun) { $T.begun = [bool]((Get-Content $T.log -Raw -ErrorAction SilentlyContinue) -match '(?m)^\S+ (laid out from|running|logged in|Sandbox|closing Sandbox|reusing Sandbox) ?') }; $T.begun }
# A word in its paused.txt shuts any lane. One on another PC is there while its broker's pipe is. What only a shut one can run stays open in the table, and -Resume goes on with it later.
function Lane-Open([string]$Lane) { $box = "$Lab/box-$Lane"; (Test-Path $box) -and -not "$(Get-Content "$box/paused.txt" -Raw -ErrorAction SilentlyContinue)".Trim() -and @([IO.Directory]::GetFiles('\\.\pipe\')) -contains "\\.\pipe\winmakase-$Lane-lane" }
# Whether a run has its turn there now, the gate's own or somebody's: its process stands in the lane's lock.
function Lane-Taken([string]$Lane) {
  $who = try { $f = [IO.StreamReader]::new([IO.FileStream]::new("$Lab/box-$Lane/place.lock", 'Open', 'Read', 'ReadWrite, Delete')); $f.ReadToEnd(); $f.Dispose() } catch { '' }
  $who -match 'process (\d+) ' -and [bool](Get-Process -Id $Matches[1] -ErrorAction SilentlyContinue)
}
# A line that had no result in a lane goes to another that is open and has not tried it. What was missing there is mostly the lane's own, such as a packaged app in a Sandbox.
function Try-Elsewhere($Entry, [string]$Lane) {
  $vain = @($rows | Where-Object { $_.entry -eq $Entry } | ForEach-Object runs | Where-Object state -eq 'no result' | ForEach-Object lane)
  $vain -contains $Lane -and [bool]@($Entry.can | Where-Object { $_ -in $open -and $_ -notin $vain -and (Lane-Open $_) }).Count
}
# The next jobs for a lane, or none: first what the fewest other lanes can do, then the longest. The turns of a gate share a Windows (run.ps1), so one is short: what a lane has not begun, another can still take. Only the shortest lines go together.
function Next-For([string]$Lane, $Todo) {
  $mine = @($Todo | Where-Object { $_.can -contains $Lane -and -not (Try-Elsewhere $_ $Lane) } | Sort-Object { [int]($_.name -notin ($Early -split ',')) }, { -(Took $_) }, { @($_.can | Where-Object { $_ -in $open }).Count }); if (-not $mine) { return }
  $mine[0]; if ($mine[0].alone) { return }; $sum = Took $mine[0]; $had = @($mine[0].name)
  foreach ($j in $mine | Select-Object -Skip 1) { if (-not $j.alone -and $j.name -notin $had -and $sum + (Took $j) -le 120 -and $j.can.Count -ge $mine[0].can.Count) { $j; $had += $j.name; $sum += Took $j } }
}
function Todo($Rows) {
  $priority = $false
  # Give each priority row its own turn. A failed or inconclusive priority row
  # leaves the rest open so the coordinator can decide whether to cut again.
  foreach ($name in ($FirstScenario -split ',' | Where-Object { $_ })) {
    $firstRows = @($Rows | Where-Object { $_.entry.name -eq $name })
    if (-not $firstRows.Count) { throw "Unknown priority scenario $name" }
    if (@($at | ForEach-Object jobs | Where-Object name -eq $name).Count) { return }
    if (@($firstRows | Where-Object { $_.verdict -ne 'GREEN' }).Count) { $Rows = $firstRows; $priority = $true; break }
  }
  if ($PauseAfterFirst -and $FirstScenario -and -not $priority) { return }
  foreach ($r in $Rows) { $flying = @($at | ForEach-Object jobs | Where-Object { $_ -eq $r.entry }).Count; for ($k = $flying; $k -lt $r.lacks; $k++) { $r.entry } }
}

if ($Plan -and $Release2) {
  $rows = @(Stand)
  $count = 0
  foreach ($lane in $open) {
    foreach ($ticket in Get-RemainingReleaseTickets $tickets $rows @() $lane) {
      "${lane}: $($ticket.jobs.name -join ' ')"
      $count++
    }
  }
  "$count tickets remaining on the selected lanes."
  "Whole gate: $($g.entries.Count) rows, $(@($g.entries | Where-Object { $_.can.Count }).Count) scenario names including laptop."
  exit 0
}
if ($Plan) {
  "$(Kind)$(if ($g.since) { ". $(@($g.since.files.PSObject.Properties | ForEach-Object { "$($_.Name): $($_.Value)" }) -join '. ')" })"; if ($g.spared) { "not asked, $(@($g.spared).Count) lines: $(@($g.spared) -join '; ')" }
  foreach ($e in $g.entries | Where-Object file) { '{0,-9} {1,-34} {2}, {3}' -f $e.owner, $e.name, $e.why, (@($e.has).Count ? "RED: $($e.has -join ', ')" : 'green') }; $g.entries = @($g.entries | Where-Object { -not $_.file -and -not $_.readers })
  foreach ($r in Stand | Where-Object { $_.entry.from }) { '{0,-9} {1,-34} {2}: {3}' -f $r.entry.owner, $r.entry.name, $r.entry.why, "$($r.verdict)$(if ($s = @($r.runs | Where-Object state -ne 'green')[0]) { ", $(@($s.said)[0])" })$(if ($s = @(Say-Old $r.runs)) { ". $($s -join '; ')" })" }; $g.entries = @($g.entries | Where-Object { -not $_.from })
  $n = 0; foreach ($e in $g.entries) { '{0,-9} {1,-34} {2} x {3,4} s  {4}' -f $e.owner, "$($e.name)$($e.loaded ? ' -Loaded' : '')$($e.person ? ' -Person' : '')", $e.times, (Took $e), "$($e.can -join ', ')$($e.alone ? ', in a ticket of its own' : '')$($g.since ? "   [$($e.because)]" : '')" }
  $free = @{}; foreach ($l in $open) { $free[$l] = 0 }; $todo = [Collections.Generic.List[object]]@(foreach ($e in $g.entries | Where-Object { @($_.can | Where-Object { $_ -in $open }).Count }) { 1..$e.times | ForEach-Object { $e } })
  $none = @($g.entries | Where-Object { -not @($_.can | Where-Object { $_ -in $open }).Count } | ForEach-Object { "$($_.name)$($_.loaded ? ' -Loaded' : '')" }); if ($none) { "In none of these lanes, so they stay open: $($none -join ', ')" }
  while ($todo.Count) { $l = @($open | Where-Object { $x = $_; @($todo | Where-Object { $_.can -contains $x }).Count } | Sort-Object { $free[$_] })[0]; $j = @(Next-For $l $todo); foreach ($x in $j) { $null = $todo.Remove($x); $free[$l] += Took $x }; if ($j[0].alone -or $free[$l] -eq ($j | ForEach-Object { Took $_ } | Measure-Object -Sum).Sum) { $free[$l] += $fresh } }
  Say-Costs (Costs (Stand)); "By the last times, with $fresh s for each new Windows and nobody else in the way: $(@($open | ForEach-Object { "$_ $([math]::Round($free[$_] / 60)) min" }) -join ', ')"; exit 0
}
New-Item -ItemType Directory -Force $dir | Out-Null; if (-not $Resume) { [IO.File]::WriteAllText("$dir/gate.json", (ConvertTo-Json $g -Depth 5)) }
$n = @(Get-ChildItem "$dir/*-*.txt").Count; Say "gate $($g.id): $($g.entries.Count) scenarios. The table: $dir/table.html"
try {
  while ($true) {
    foreach ($t in @($at)) { $null = Begun $t; if ($t.p.HasExited) { Say "$($t.lane) ended, with $($t.p.ExitCode)"; $null = $at.Remove($t) } }
    $rows = @(Stand); if (!$Release2) { $todo = @(Todo $rows) }
    foreach ($l in $open | Where-Object { Lane-Open $_ }) {
      # One runs and one waits behind it, so that nobody else's turn comes between two of the gate's.
      $here = @($at | Where-Object lane -eq $l); if ($here.Count -gt 1 -or ($here -and -not $here[0].begun)) { continue }
      if ($Release2) {
        # Keep the second turn queued as soon as the first owns its Windows.
        # A busy or paused lane retains its work, even across a resume.
        $jobs = @(Next-ReleaseTicket $tickets $rows $at $l)
        if ($jobs) { Begin $l $jobs }
        continue
      }
      $jobs = @(Next-For $l $todo); if ($jobs) { Begin $l $jobs; $todo = @(Todo $rows); continue }; if ($here) { continue }
      # Nothing is left for this lane, nobody has it, and a ticket elsewhere still waits: what this lane can do of it comes here and begins at once.
      if (Lane-Taken $l) { continue }
      $late = @($at | Where-Object { -not $_.begun -and ((Get-Date) - $_.since).TotalSeconds -gt 30 -and -not @($_.jobs | Where-Object { $_.can -notcontains $l -or (Try-Elsewhere $_ $l) }).Count } | Select-Object -First 1)[0]
      if ($late) { $late.p.Kill($true); $late.p.WaitForExit(); $null = $at.Remove($late); Say "$($late.lane) hasn't begun with it, $l takes it"; Begin $l $late.jobs }
    }
    try { $null = Write-Table $rows $false } catch { Say "the table was not written: $_" } # no reason to lose a run
    if (-not $at.Count) { break }
    $null = [Threading.Tasks.Task]::WaitAny(@($at | ForEach-Object { $_.ends }), 5000)
  }
} finally {
  foreach ($t in @($at)) { if (-not $t.p.HasExited -and -not (Begun $t)) { $t.p.Kill($true) } } # one that runs goes on to its end, and -Resume finds its result
  # A turn closes its Windows when no ticket of this gate waits behind it. One was kept for a ticket that another lane then took.
  foreach ($l in $open) { if ((Get-Content "$Lab/box-$l/owner.json" -Raw -ErrorAction SilentlyContinue | ConvertFrom-Json).who -eq 'gate' -and -not @($at | Where-Object lane -eq $l)) { & ([Environment]::ProcessPath) -NoProfile -File "$PSScriptRoot/run.ps1" -Stop -Gate $g.id -Place $l -WaitMinutes 0 -Lab $Lab | ForEach-Object { Say "${l}: $_" } } }
}
$rows = @(Stand); $word = Write-Table $rows $true
foreach ($r in $rows) { '{0,-10} {1} of {2}  {3}{4}' -f $r.verdict, $r.green, $r.entry.times, $r.entry.name, "$($r.entry.loaded ? ' -Loaded' : '')$($r.entry.person ? ' -Person' : '')$(if ($s = @(Say-Old $r.runs)) { "  ($($s -join '; '))" })" }
Say "$word. $dir/table.html"; exit $(if (@($rows | Where-Object verdict -eq 'RED')) { 1 } elseif (@($rows | Where-Object verdict -notin 'GREEN', 'NOT FOR THIS SHELL')) { 3 } else { 0 })
