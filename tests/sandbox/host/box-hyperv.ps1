# What run.ps1 does with the Windows that a lane is, on another PC of the user's: a virtual machine of our own there (machine.ps1) or a Windows Sandbox (machine-sandbox.ps1), which take the same words. build-vm.ps1 makes the machine and its checkpoint,
# which has somebody signed in and guest/waiter.ps1 waiting on the desktop for work. NOT RUN YET.
# Nobody here can reach that PC. broker.ps1, which the user or whoever he trusts with it has started, holds the connection and takes a few words for that one
# machine, from the run whose turn it is. Without it the lane is closed.
$vmPipe = $env:WINMAKASE_VM_LANE ?? "winmakase-$Place-lane"; $tar = "$env:WINDIR/System32/tar.exe" # Git's own tar takes C: for a computer
$seen = @{ at = [datetime]::MinValue }

function Machine([string]$Word, [hashtable]$With = @{}) {
  # The broker allows ten seconds for the whole line. Prepare the manifest before
  # connecting and send it in one write, even when this PC is busy.
  $json = ConvertTo-Json @{ who = $As; word = $Word; with = $With } -Depth 6 -Compress
  $request = [Text.Encoding]::UTF8.GetBytes($json + [Environment]::NewLine)
  $c = [IO.Pipes.NamedPipeClientStream]::new('.', $vmPipe, 'InOut', 'Asynchronous, CurrentUserOnly')
  try {
    try { $c.Connect(5000) } catch { throw "the $Place lane is closed" }
    $c.Write($request, 0, $request.Length)
    $line = [IO.StreamReader]::new($c).ReadLineAsync(); if (-not $line.Wait(660000)) { throw "the $Place lane did not answer '$Word' in 11 minutes" }
    if (-not $line.Result) { throw "the $Place lane was closed in the middle of it" }
    $r = $line.Result | ConvertFrom-Json; if ($r.wrong) { throw $r.wrong }; $r.gave
  } finally { $c.Dispose() }
}
# Why no turn may begin, or nothing.
function Place-Closed {
  $why = try { "$([IO.File]::ReadAllText("$boxDir/paused.txt"))".Trim() } catch { '' }; if ($why -and -not $ThroughPause) { return "the $Place lane is paused: $why" }
  if (@([IO.Directory]::GetFiles('\\.\pipe\') | ForEach-Object { [IO.Path]::GetFileName($_) }) -notcontains $vmPipe) { "the $Place lane is closed" }
}
# Why the other PC can't be worked with just now although the lane is open, or nothing: it restarts, somebody is at it, or its Hyper-V is not up yet. It tells nobody when that is over, so it is asked.
function Wait-Place { Start-Sleep 20 }
# Sample the workstation before a VM ticket and again at boot, after staging.
# The laptop Sandbox runs independently.
$script:nextLoadCheck = [datetime]::MinValue
function Get-GatePressure {
  if ($Place -notlike 'vm*' -or (-not $Gate -and 'theme-editors-live' -notin $names)) { return }
  $readings = @(Get-Counter -Counter '\Memory\Committed Bytes','\System\Processor Queue Length' -SampleInterval 2 -MaxSamples 2 -ErrorAction Stop)
  if ($readings.Count -ne 2) { throw 'No host load reading' }
  foreach ($sample in $readings) {
    $values = $sample.CounterSamples
    if ($values.Count -ne 2 -or $values[0].CookedValue -le 0 -or @($values | Where-Object Status -gt 1).Count) { throw 'Invalid host load reading' }
    if ($values[0].CookedValue -ge 120GB) {
      return ('host commit {0:N2} GiB, processor queue {1}' -f ($values[0].CookedValue / 1GB), $values[1].CookedValue)
    }
  }
}
function Place-Away {
  if ($Gate -and $script:nextLoadCheck -gt (Get-Date)) { return 'waiting for the workstation' }
  if ($pressure = Get-GatePressure) { $script:nextLoadCheck = (Get-Date).AddMinutes(2); return $pressure }
  try { $s = Machine 'state'; if ($s.state -eq 'none') { $s.why ? $s.why : 'the other PC does not show its machine' } } catch { "the other PC does not answer: $_" }
}
# Something to do inside the machine. What it gives comes back as JSON.
function In-Box([scriptblock]$Do, [object[]]$With = @()) { $said = Machine 'inside' @{ do = "$Do"; with = $With }; if ($said) { ConvertFrom-Json $said -NoEnumerate } }
function Place-Name { $s = Machine 'state'; if ($s.made.name) { return $s.made.name }; "a Hyper-V machine, $($s.made.edition) $($s.made.build), $($s.made.processors) processors, $($s.made.memoryGB) GB, back at its checkpoint of $($s.made.made)" }
# A machine that runs and that no run wrote down was left on by whoever looked after it with the lane paused. Only this turn may speak to it now, and it goes back to its checkpoint first.
function Boxes { if ((Machine 'state').state -eq 'Running') { Read-Whole $record } }
function Box-Ready($Id) { try { [bool](Machine 'ready') } catch { $false } }
function Use-Box($Id) { Box-Ready $Id }
function End-Box($Id) { $null = Machine 'off' }

function Reset-Box {
  $made = (Machine 'state').made; if (-not $made) { throw 'the machine is not built yet. Close it first' }
  $ends = if ($made.ends -is [datetime]) { $made.ends }; if ($ends -and $ends.Year -gt 2000 -and $ends -lt (Get-Date).AddDays(7)) { Say "this machine's Windows runs out on $($ends.ToString('d MMMM')): build it again with host/build-vm.ps1" | Out-Host } # often it names no day
  $forKit = if ($Gate -and $endsItself) { Kit-Key }
  while ($pressure = Get-GatePressure) {
    Say "waiting before starting a guest: $pressure" | Out-Host
    Start-Sleep -Seconds 120
  }
  $id = "$([guid]::NewGuid())"; Write-Whole $record $id; Used $id $open # first, so that one that comes up and does not answer is known to be ours
  $t = try { Machine 'back' @{ for = $forKit } } catch { try { Stop-Box $id } catch { }; throw }
  $script:fromKept = [bool]$t.kept; Say "the machine runs $($t.runs) s after going back to its checkpoint$($t.kept ? ' with this kit' : '') and answers after $($t.answers) s. Its PC is $($t.busy) % busy" | Out-Host
  $id
}

. "$PSScriptRoot/needed.ps1"
# The kit and Git, as one file with only what differs from what the machine has. Most of it is in the checkpoint already. The kit's files go by their sums: a try is laid out anew, so all its 4,000 files
# have another time than the last one's, and 150 of them are other files. Git is the rig's own and never laid out again.
function Kit-Files {
  $listed = [Collections.Generic.Dictionary[string, string]]::new([StringComparer]::OrdinalIgnoreCase); foreach ($l in [IO.File]::ReadAllLines("$boxDir/kit/manifest.tsv")) { $s, $n = $l.Split("`t"); $listed["kit/$n"] = $s } # what else lies in there is an older turn's
  $script:stays = @(Not-Needed "$boxDir/kit" $forNames); $skip = @($stays | ForEach-Object { [IO.Path]::GetFullPath("$boxDir/kit/$_") }); $want = @{}; foreach ($p in @(, @($boxDir, 'kit')) + @('usr', 'etc' | ForEach-Object { , @("$Lab/box", "git/$_") })) {
    foreach ($f in [IO.DirectoryInfo]::new("$($p[0])/$($p[1])").EnumerateFiles('*', 'AllDirectories')) { if ($p[1] -eq 'kit') { $out = $false; foreach ($s in $skip) { if ($f.FullName.StartsWith($s, 'OrdinalIgnoreCase')) { $out = $true; break } }; if ($out) { continue }; $r = [IO.Path]::GetRelativePath($p[0], $f.FullName).Replace('\', '/'); if (-not $listed.ContainsKey($r) -and $r -notmatch '^kit/(rig/|scenarios/|[^/]+$)') { continue } }
      if (-not $f.LinkTarget -and "$($p[1])/$($f.Name)" -ne 'git/etc/hosts' <# this PC's own list of names #>) { if ($p[1] -ne 'kit') { $r = [IO.Path]::GetRelativePath($p[0], $f.FullName).Replace('\', '/') }; $want[$r] = if ($p[1] -ne 'kit') { "$($f.Length) $($f.LastWriteTimeUtc.Ticks)" } else { $listed[$r] ?? [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([IO.File]::ReadAllBytes($f.FullName))) } } }
  }
  $want
}
# Read once for each kit that is laid ready: run.ps1 forgets it when it lays another.
function Wanted { if (-not $script:wanted) { $script:wanted = Kit-Files }; $script:wanted }
function Kit-Key { [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes((As-List (Wanted))))) }
function As-List($Files) { ($Files.GetEnumerator() | Sort-Object Key | ForEach-Object { "$($_.Key)`t$($_.Value)" }) -join "`n" }
function Pack([string]$To, [string]$From, [string[]]$Names, [string]$How = '-cf') { [IO.File]::WriteAllLines("$To.txt", $Names); & $tar $How $To -C $From -T "$To.txt"; if ($LASTEXITCODE) { throw "packing failed ($LASTEXITCODE)" }; [IO.File]::Delete("$To.txt") }
$sumUp = { $at = 'C:\Users\WDAGUtilityAccount\Desktop'; $a = New-Object Security.Cryptography.SHA256Cng; (& { foreach ($f in [IO.Directory]::GetFiles("$at\kit", '*', 'AllDirectories')) { $s = [IO.File]::OpenRead($f); try { "$($f.Substring($at.Length + 1).Replace('\', '/'))`t$([BitConverter]::ToString($a.ComputeHash($s)).Replace('-', ''))" } finally { $s.Dispose() } } }) -join "`n" }
function Put-Box($Id) {
  $w = [Diagnostics.Stopwatch]::StartNew(); $want = Wanted
  $text = "$(Machine 'have')"; $have = @{}; foreach ($l in $text.Split("`n")) { if ($l) { $n, $s = $l.Split("`t"); $have[$n] = $s } }
  if ($have.Keys | Where-Object { $_.StartsWith('kit/') -and $have[$_].Contains(' ') } | Select-Object -First 1) { # a list by size and time, as they were until 26 December and as a machine's checkpoint has it. Summing up in there takes a minute, so it is done once for each such list and kept here
    $f = "$boxDir/sums/$([Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($text))).Substring(0, 16)).tsv"; if (-not (Test-Path $f)) { $null = [IO.Directory]::CreateDirectory("$boxDir/sums"); Write-Whole $f "$(In-Box $sumUp)" }
    foreach ($l in [IO.File]::ReadAllLines($f)) { $n, $s = $l.Split("`t"); if ($have.ContainsKey($n)) { $have[$n] = $s } } }
  $new = @($want.Keys | Where-Object { $have[$_] -ne $want[$_] }); $gone = @($have.Keys | Where-Object { -not $want.ContainsKey($_) }); if (-not $new -and -not $gone) { return }
  $size = 0
  foreach ($p in @($boxDir, 'kit/'), @("$Lab/box", 'git/')) {
    $these = @($new | Where-Object { $_.StartsWith($p[1]) } | Sort-Object); if (-not $these) { continue }
    Pack "$boxDir/put.tar" $p[0] $these; $size += [IO.FileInfo]::new("$boxDir/put.tar").Length; $null = Machine 'into' @{ name = 'put.tar' }; [IO.File]::Delete("$boxDir/put.tar")
    $null = Machine 'unpack' @{ name = 'put.tar' }
  }
  $null = Machine 'settle' @{ gone = $gone; have = (As-List $want) }
  Say "brought $($new.Count) files in, $([math]::Round($size / 1MB, 1)) MB, and took $($gone.Count) away, in $([int]$w.Elapsed.TotalSeconds) s$(if ($stays) { ". Not brought, as nothing in $($Gate ? 'this gate' : $names -join ', ') names it: $($stays -join ' ')" })" | Out-Host
}

# A gate comes back to a new Windows a few times on each lane. So the first one has the kit laid out in it as the rig does before each scenario, and then becomes a checkpoint of its own. No program of
# the kit has run in there by then. When it can't be done the turn goes on without.
function Keep-Box($Id) {
  $w = [Diagnostics.Stopwatch]::StartNew()
  try {
    $null = Start-InBox $Id 'lay' 'lay' ' -Lay'; $far = 'C:\Users\WDAGUtilityAccount\Desktop\out\lay'
    while (-not (Box-Has 'out/lay/done.txt')) { if ((Box-Ended 'lay') -or $w.Elapsed.TotalSeconds -gt 120) { throw "the kit was not laid out in there: $(In-Box { param($f) "$(Get-Content "$f\run.txt" -Tail 5 -ErrorAction SilentlyContinue)" } @($far))" }; Start-Sleep -Milliseconds 100 }
    while (-not (Box-Ended 'lay')) { if ($w.Elapsed.TotalSeconds -gt 130) { throw 'the rig in there does not end' }; Start-Sleep -Milliseconds 100 }
    $laid = [int]$w.Elapsed.TotalSeconds; $s = Machine 'keep' @{ for = (Kit-Key) }; Say "laid the kit out in there in $laid s, and kept it as a checkpoint in $s s" | Out-Host
  } catch { Say "no checkpoint with this kit: $_" | Out-Host }
}
# Seconds until somebody is signed in again and the waiter is at work. Windows signs him in by itself.
function Restart-Box($Id, [string]$Run, [string]$Name) {
  $null = In-Box { [IO.File]::Delete('C:\box\waits.txt') }; $null = Start-InBox $Id $Run $Name ' -Restart'; $w = [Diagnostics.Stopwatch]::StartNew()
  while (-not (Box-Ready $Id)) {
    if ($w.Elapsed.TotalMinutes -gt 5) { $up = try { "Windows runs since $(In-Box { "$((Get-CimInstance Win32_OperatingSystem).LastBootUpTime.ToString('HH:mm:ss')), and it is $(Get-Date -Format HH:mm:ss) there. shutdown: $(Get-Content C:\box\ended.txt -ErrorAction SilentlyContinue)" })" } catch { 'the machine does not answer' }; throw "nobody is signed in 5 minutes after the restart. $up" }
    Start-Sleep -Milliseconds 500
  }
  [int]$w.Elapsed.TotalSeconds
}
function Start-InBox($Id, [string]$Run, [string]$Name, [string]$Load) {
  $null = In-Box { param($line) [IO.File]::Delete('C:\box\ended.txt'); [IO.File]::WriteAllText('C:\box\job.tmp', $line); [IO.File]::Move('C:\box\job.tmp', 'C:\box\job.txt') } @("$Run`t$Name$Load")
  $script:seen = @{ at = [datetime]::MinValue }; $Run
}
# A scenario wants something done at the machine's keyboard (guest/rig.ps1, Hand), and gets it done or hears why not.
function Lend-Hand([string]$Does) { $did = try { "$(Machine 'hand' @{ does = $Does })" } catch { "$_" }; $null = In-Box { param($did) [IO.File]::WriteAllText('C:\box\hand.new', $did); [IO.File]::Move('C:\box\hand.new', 'C:\box\hand-did.txt') } @($did) }
# What the run has written so far and whether its program is still there: one question for all that run.ps1 asks in a round.
function Look([string]$Run) {
  if ($script:seen.run -ne $Run -or ([datetime]::UtcNow - $script:seen.at).TotalMilliseconds -gt 150) { $r = In-Box { param($run) $asks = try { $f = 'C:\box\hand.txt'; if ([IO.File]::Exists($f)) { [IO.File]::ReadAllText($f); [IO.File]::Delete($f) } } catch { }; @{ asks = "$asks"; files = @(Get-ChildItem "C:\Users\WDAGUtilityAccount\Desktop\out\$run" -File -ErrorAction SilentlyContinue | ForEach-Object { $_.Name }); ended = [bool](Test-Path C:\box\ended.txt) } } @($Run); $script:seen = @{ at = [datetime]::UtcNow; run = $Run; files = @($r.files); ended = $r.ended }; if ($r.asks) { Lend-Hand $r.asks } }
  $script:seen
}
function Box-Ended($Started) { (Look $Started).ended }
function Box-Has([string]$File) { (Look (Split-Path (Split-Path $File) -Leaf)).files -contains (Split-Path $File -Leaf) }
function Take-Box($Id, [string]$To) {
  $run = Split-Path $To -Leaf; New-Item -ItemType Directory -Force $To | Out-Null
  $null = In-Box { param($run) & C:\Windows\System32\tar.exe -cf C:\box\take.tar -C "C:\Users\WDAGUtilityAccount\Desktop\out\$run" .; if ($LASTEXITCODE) { throw "packing the results failed ($LASTEXITCODE)" } } @($run)
  $null = Machine 'outof' @{ name = 'take.tar' }; & $tar -xf "$boxDir/take.tar" -C $To; if ($LASTEXITCODE) { throw "unpacking the results failed ($LASTEXITCODE)" }; [IO.File]::Delete("$boxDir/take.tar")
}
