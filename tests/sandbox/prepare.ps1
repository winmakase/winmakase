#Requires -Version 7
<#
.SYNOPSIS
Assembles the kit the Sandbox runs from, in LAB/box/kit. run.ps1 calls this before every run.
Each part is the builder's artifact, or the kit's own that is named with -Set; kit.json says which.
#>
param([string]$Lab = (& "$PSScriptRoot/host/lab.ps1"), [switch]$Locked, [string]$Noren, [string]$Set, [switch]$Trunk, [string]$Box = "$Lab/box", [string]$Gate)
$ErrorActionPreference = 'Stop'
$pinned = 'd7fd1fb6b7615d89fe3530184e0efed1b1141604'
$kit = "$Box/kit"; $lockFile = $Box -eq "$Lab/box" ? "$Lab/sandbox.lock" : "$Box/place.lock"; $made = $Box -eq "$Lab/box" ? "$Lab/artifacts/rig/build" : "$Box/build" # the second lane may be prepared while the first one is, from other sources
if (-not $Locked -and (Test-Path $lockFile) -and -not $(try { [IO.File]::Open($lockFile, 'Open', 'Write', 'Read').Dispose(); $true } catch { $false })) { throw 'A run is using the kit. run.ps1 prepares it by itself; you only need this script to look at the result.' }
New-Item -ItemType Directory -Force $kit, $made | Out-Null
# A gate's turns want the same kit again and again, and each summed up its 4,000 files anew. What lies here stays while it is of the same gate, set and tests; the tests' folder counts by its files' times.
$tests = [IO.DirectoryInfo]::new("$PSScriptRoot/..").EnumerateFiles('*', 'AllDirectories') | Measure-Object { $_.LastWriteTimeUtc.Ticks } -Maximum -Sum
$forGate = $Gate ? "$Gate $Set $Noren $PSScriptRoot $($tests.Count) $($tests.Maximum) $($tests.Sum)" : ''
if ($Gate) { $lies = try { [IO.File]::ReadAllText("$kit/kit.json") | ConvertFrom-Json } catch { }; if ($lies.forGate -eq $forGate) { return $lies } }
[IO.File]::Delete("$kit/kit.json") # until all of it is here

function Built($Name, $Source) {
  # Compiled only when the source changes, so that an unchanged kit keeps its version.
  $exe = "$made/$Name.exe"; $stamp = "$made/$Name.sha256"; $hash = (Get-FileHash $Source).Hash
  if (-not (Test-Path $exe) -or -not (Test-Path $stamp) -or (Get-Content $stamp) -ne $hash) {
    & "$env:WINDIR/Microsoft.NET/Framework64/v4.0.30319/csc.exe" /nologo "/out:$($exe.Replace('/', '\'))" $Source.Replace('/', '\') | Out-Host
    if ($LASTEXITCODE) { throw "$Source did not compile" }
    Set-Content $stamp $hash
  }
  $exe
}
# Pretend monitors: guest/screens.rs says how. Compiled into two libraries that stand in for vcruntime140.dll and wtsapi32.dll,
# and two small programs that say how many monitors they see.
function Built-Screens {
  $out = "$made/screens"; $src = 'screens.rs', 'screens.def', 'screens-wts.def', 'count.rs' | ForEach-Object { "$PSScriptRoot/guest/$_" }; $hash = (Get-FileHash $src).Hash -join ' '; $stamp = "$out/screens.sha256"
  if (-not (Test-Path "$out/count-inside.exe") -or -not (Test-Path $stamp) -or (Get-Content $stamp) -ne $hash) {
    New-Item -ItemType Directory -Force $out | Out-Null
    # The usual linker doesn't take a .def that passes on what no import library names, so the second goes through Rust's own.
    foreach ($way in @($src[1], 'vcruntime140.dll'), @($src[2], 'wtsapi32.dll', '-Clinker=rust-lld')) { $more = @($way | Select-Object -Skip 2); rustc --edition 2024 --crate-type cdylib -C opt-level=2 -C target-feature=+crt-static @more -C "link-arg=/DEF:$($way[0])" -o "$out/$($way[1])" $src[0] | Out-Host; if ($LASTEXITCODE) { throw 'screens.rs did not compile' } }
    foreach ($way in @('-crt-static', 'count.exe'), @('+crt-static', 'count-inside.exe')) { rustc --edition 2024 -C "target-feature=$($way[0])" -o "$out/$($way[1])" $src[3] | Out-Host; if ($LASTEXITCODE) { throw 'count.rs did not compile' } }
    Set-Content $stamp $hash
  }
  'vcruntime140.dll', 'wtsapi32.dll', 'count.exe', 'count-inside.exe' | ForEach-Object { "$out/$_" }
}
function File-Sum([string]$Path) {
  $stream = [IO.File]::OpenRead($Path)
  try { [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($stream)) } finally { $stream.Dispose() }
}
# Two builds in a ZIP can have the same length and DOS timestamp. Robocopy skips
# that pair. Never tell the guest the source sum for different bytes in the box.
function Confirm-Copy([string]$Source, [string]$Target, [string]$Sum) {
  if ((File-Sum $Target) -eq $Sum) { return }
  if ((Get-Item -LiteralPath $Target).LinkType) { throw "Unexpected link at $Target" }
  [IO.File]::Copy($Source, $Target, $true)
  if ((File-Sum $Target) -ne $Sum) { throw "Wrong bytes after copying $Source to $Target" }
}
# The commands are one program under 142 names: links in the kit's set, as in an install. robocopy makes a file of each. They were two thirds of all that a new machine was brought, and Defender read every one of them
# anew at its first start (cmds-first-links-1226-040030). $Sums: name and sum. Names of one sum become links of one file, and a name never stays a link of what lay there before.
function Put-Linked([string]$From, [string]$To, $Sums) {
  $null = [IO.Directory]::CreateDirectory($To)
  $as = { param($Name) $a = [IO.FileInfo]::new("$From/$Name"); $b = [IO.FileInfo]::new("$To/$Name"); $b.Exists -and $a.Length -eq $b.Length -and $a.LastWriteTimeUtc -eq $b.LastWriteTimeUtc }
  foreach ($g in $Sums.Keys | Group-Object { $Sums[$_] }) {
    $names = @($g.Group); if (-not @($names | Where-Object { -not (& $as $_) -or ($names.Count -gt 1) -ne ((Get-Item "$To/$_").LinkType -eq 'HardLink') -or (File-Sum "$To/$_") -ne $g.Name } | Select-Object -First 1).Count) { continue }
    foreach ($n in $names) { [IO.File]::Delete("$To/$n") }; [IO.File]::Copy("$From/$($names[0])", "$To/$($names[0])"); foreach ($n in $names | Select-Object -Skip 1) { $null = New-Item -ItemType HardLink -Path "$To/$n" -Target "$To/$($names[0])" }
  }
}
# What an older run left in the copied parts would be carried along by every turn: a kit of the installer's is 190 MB. Links are not followed, as what they lead to is not ours.
function Clear-Old([string]$Kit, $Files, [string[]]$Parts) {
  if ((Get-Item $Kit).LinkType) { return }
  $look = [IO.EnumerationOptions]@{ RecurseSubdirectories = $true; AttributesToSkip = 'ReparsePoint' }; $n = $sum = 0
  foreach ($top in $Parts | ForEach-Object { ($_ -split '/')[0] } | Select-Object -Unique) {
    if (-not (Test-Path "$Kit/$top") -or (Get-Item "$Kit/$top").LinkType) { continue }
    foreach ($f in @([IO.Directory]::EnumerateFiles((Resolve-Path "$Kit/$top").Path, '*', $look))) {
      if ($Files.Contains([IO.Path]::GetRelativePath((Resolve-Path $Kit).Path, $f).Replace('\', '/'))) { continue }
      try { $i = [IO.FileInfo]::new($f); $size = $i.Length; $i.IsReadOnly = $false; $i.Delete(); $n++; $sum += $size } catch { Write-Host "NOTE an old file stays in the kit: $f, $($_.Exception.Message)" }
    }
  }
  if ($n) { Write-Host "Took $n files of older runs out of the kit, $([math]::Round($sum / 1MB)) MB" }
}

$sha, $omarchy = $pinned, "$Lab/src/omarchy"
$chosen = $Set ? "$Lab/artifacts/rig/sets/$Set/artifacts" : "$Lab/artifacts" # the shell and the commands
$zipped = $Set -and (Test-Path "$chosen/ZIP.txt"); if ($zipped) { $omarchy = "$chosen/omarchy" } # a kit's own zip, laid out by host/kit-zip.ps1
$port = "$chosen/port/qs"
# A stand-in only for what the shell's build doesn't have itself. Asked once for each build and set of stand-ins.
$standins = (Resolve-Path ($zipped ? "$chosen/../zip/standins" : "$Lab/artifacts/port/standins")).Path
$has = @(Get-ChildItem $standins -Recurse -Filter qmldir | ForEach-Object { [IO.Path]::GetRelativePath($standins, $_.DirectoryName).Replace('\', '.') } | Sort-Object)
$key = "$((Get-FileHash "$port/bin/quickshell.exe").Hash) $has"; $asked = "$made/standins.json"; $known = if (Test-Path $asked) { Get-Content $asked -Raw | ConvertFrom-Json }
$lacks = if ($known.key -eq $key) { @($known.lacks) } else { @(& "$PSScriptRoot/Standins.ps1" -Quickshell (Resolve-Path "$port/bin/quickshell.exe").Path -Folder $standins) }
if ($known.key -ne $key) { ConvertTo-Json @{ key = $key; lacks = $lacks } | Set-Content $asked }
# What makes one program answer late (guest/slow.rs).
function Built-Slow {
  $out = "$made/slow"; $src = "$PSScriptRoot/guest/slow.rs"; $hash = (Get-FileHash $src).Hash; $stamp = "$out/slow.sha256"
  if (-not (Test-Path "$out/slow.dll") -or -not (Test-Path $stamp) -or (Get-Content $stamp) -ne $hash) { New-Item -ItemType Directory -Force $out | Out-Null; rustc --edition 2024 --crate-type cdylib -C opt-level=2 -C target-feature=+crt-static -o "$out/slow.dll" $src | Out-Host; if ($LASTEXITCODE) { throw 'slow.rs did not compile' }; Set-Content $stamp $hash }
  "$out/slow.dll"
}
# Part, where it comes from, which files, and whether only those at its top: what lies deeper in a folder of programs is the
# builder's own, such as a build that isn't out. A later line wins over an earlier one for the same file.
$own = @(if ($Trunk) { . "$PSScriptRoot/host/scenarios.ps1"; Own-Guests $PSScriptRoot })
$parts = @(
  , @('omarchy', $omarchy, '*')
  if (-not $zipped) { , @('omarchy', "$Lab/artifacts/rig/omarchy-root", '*.txt') } # logo.txt and icon.txt, which the pinned copy lacks
  , @('qs', $port, '*')
  , @('fake', (Split-Path (Built fakehypr "$PSScriptRoot/guest/fakehypr.cs")), 'fakehypr.exe', $true)
  , @('fake', (Split-Path (Built hyprctl "$PSScriptRoot/guest/fakehypr.cs")), 'hyprctl.exe', $true)
  , @('fake', "$PSScriptRoot/../contract/fixtures", 'replies.json')
  if (-not $Trunk) { , @('hypr', "$Lab/artifacts/hypr", '*', $true) } # the stand-in of 23 December, for a builder's own tries
  , @('cmds', "$chosen/cmds", '*', $true)
  if ($zipped -or $Noren) { , @('noren', ($zipped ? "$chosen/noren" : "$Lab/artifacts/tiler/$Noren"), '*', $true) } # the build of Noren under test, for whoever's scenario
  # Whatever else a builder's scenarios need arrives as C:\t\<builder>: his published folder, or with -Trunk what the repository has of his, and nothing that lies elsewhere.
  if (-not $Trunk) { foreach ($d in Get-ChildItem "$Lab/artifacts/*/guest" -Directory) {
    $name = $d.Parent.Name; if ($name -in 'rig', 'scenarios', 'home', 'run', 'version', 'omarchy', 'qs', 'fake', 'tools', 'fonts', 'standins') { throw "C:\t\$name is the rig's; $d has to go under another name" }
    , @($name, $d.FullName, '*')
  } }
  foreach ($g in $own) { , @($g.name, $g.dir, '*'); foreach ($x in Given $PSScriptRoot $Lab $g) { , @(("$($g.name)/$(Split-Path $x.file)".Replace('\', '/').TrimEnd('/')), (Split-Path $x.from), (Split-Path $x.from -Leaf), $true) } }
  # jq lies beside bash since the kit after nine, and before that in tools. The Git of C:\git is the rig's own and has none.
  if ($zipped) { , @('tools', "$chosen/../zip/tools", '*', $true); foreach ($f in 'jq.exe', 'msys-onig-5.dll') { , @('git/usr/bin', "$chosen/../zip/git/usr/bin", $f, $true) }; , @('fonts', "$chosen/../zip/fonts", '*') } # what somebody gets who installs it
  else { , @('tools', "$Lab/kit", 'jq.exe', $true); , @('tools', (Split-Path (Built fc-match "$PSScriptRoot/guest/fc-match.cs")), 'fc-match.exe', $true); , @('fonts', "$Lab/kit/fonts", '*') }
  foreach ($m in $lacks) { , @("standins/$($m.Replace('.', '/'))", "$standins/$($m.Replace('.', '/'))", '*') }
)

$files = [ordered]@{}
foreach ($part in $parts) {
  $to, $from, $filter, $flat = $part; $from = (Resolve-Path $from).Path
  # A builder's folder may also hold a running program's sockets and logs, and its scenarios, which aren't parts. And a "next", which his scenarios lay over what is there: never beside a kit's
  # zip, as the zip is what is under test. On 25 December two scenarios of a kit's sample judged a newer build of the commands that way.
  $not = 'run', 'scenarios', 'guest' + @(if ($zipped -and $from -like '*\guest') { 'next' })
  $sums = [ordered]@{}; foreach ($f in [IO.Directory]::EnumerateFiles($from, $filter, ($flat ? 'TopDirectoryOnly' : 'AllDirectories'))) {
    if ($f -match '\.log$|\.complete$' -or $f -match "^$([regex]::Escape($from))\\($($not -join '|'))\\") { continue }
    $sums[[IO.Path]::GetRelativePath($from, $f).Replace('\', '/')] = File-Sum $f
  }
  if ($to -eq 'cmds' -and $flat) { Put-Linked $from "$kit/$to" $sums }
  else {
    # What a builder has beside the commands under the name of one of them goes in that one's place and not into all its links.
    if ($to -eq 'cmds') { foreach ($n in $sums.Keys) { if ((Get-Item "$kit/$to/$n" -ErrorAction Ignore).LinkType -eq 'HardLink') { [IO.File]::Delete("$kit/$to/$n") } } }
    robocopy $from "$kit/$to".Replace('/', '\') $filter @(if (-not $flat) { '/E' }) /XD $($not | ForEach-Object { "$from\$_" }) /XF *.log /NFL /NDL /NJH /NJS /NP /R:2 /W:1 | Out-Null
    if ($LASTEXITCODE -ge 8) { throw "Copying $from failed ($LASTEXITCODE)" }
    foreach ($n in $sums.Keys) { Confirm-Copy "$from/$n" "$kit/$to/$n" $sums[$n] }
  }
  foreach ($n in $sums.Keys) { $files["$to/$n"] = $sums[$n] }
}
if ($zipped) { # the installer's scenarios take the kit itself, from install/zip-next
  foreach ($k in @($files.Keys | Where-Object { $_ -like 'install/zip-next/*' })) { $files.Remove($k) }; $z = Get-Item "$chosen/zip-next/*.zip"; New-Item -ItemType Directory -Force "$kit/install/zip-next" | Out-Null
  robocopy $z.DirectoryName "$kit/install/zip-next".Replace('/', '\') $z.Name /NFL /NDL /NJH /NJS /NP /R:2 /W:1 | Out-Null; if ($LASTEXITCODE -ge 8) { throw "Copying $z failed ($LASTEXITCODE)" }; $files["install/zip-next/$($z.Name)"] = "$(Get-Content "$chosen/ZIP.txt" -First 1)".Split(' ')[0]
  Confirm-Copy $z.FullName "$kit/install/zip-next/$($z.Name)" $files["install/zip-next/$($z.Name)"]
  if ($s = Get-Item "$chosen/zip-next/*-setup.exe" -ErrorAction SilentlyContinue | Select-Object -First 1) { Copy-Item $s.FullName "$kit/install/zip-next/$($s.Name)" -Force; $files["install/zip-next/$($s.Name)"] = (Get-FileHash $s.FullName).Hash }
}
# The guest installs exactly what the manifest lists. What else lies in the parts is an older run's and only costs time and room.
Clear-Old $kit $files (@($parts | ForEach-Object { $_[0] }) + 'noren')
if (-not ($zipped -or $Noren) -and (Test-Path "$kit/noren")) { [IO.Directory]::Delete("$kit/noren", $false) } # empty by now. A scenario that finds the folder takes what is in it, so without a Noren named for this run there is none
$manifest = ($files.GetEnumerator() | ForEach-Object { "$($_.Value)`t$($_.Key)" }) -join "`n"
[IO.File]::WriteAllText("$kit/manifest.tsv", $manifest)
$version = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($manifest))).Substring(0, 16)

# Scenarios and the guest side of the rig run from the kit itself. Two scenarios with one name would hide each other.
# Of those neither goes in, so only a run that asks for that name stops, and nobody else's.
. "$PSScriptRoot/host/scenarios.ps1"; $found = The-Scenarios $PSScriptRoot $Lab $Trunk; $scenarios = @($found.files)
if ($twice = @($found.twice)) { foreach ($t in $twice) { Write-Host "NOTE two scenarios are called $($t.Name), so neither can run: $($t.Group.FullName -join ' and ')" } }
New-Item -ItemType Directory -Force "$kit/rig", "$kit/scenarios" | Out-Null
Copy-Item "$PSScriptRoot/guest/rig.ps1", "$PSScriptRoot/guest/Desk.cs", "$PSScriptRoot/../real/keys.ps1", "$PSScriptRoot/../real/Somebody.cs", "$PSScriptRoot/../real/Mine.cs", "$PSScriptRoot/../real/result.ps1", "$PSScriptRoot/../real/left.ps1", "$PSScriptRoot/guest/loadall.qml", "$PSScriptRoot/guest/Frames.cs", "$PSScriptRoot/guest/session-tools.ps1", "$PSScriptRoot/guest/ledger.ps1", "$PSScriptRoot/guest/ledger-keys.ps1", "$PSScriptRoot/guest/Ledger.qml", "$PSScriptRoot/guest/load.ps1", "$PSScriptRoot/guest/person.ps1", "$PSScriptRoot/guest/Load.cs", "$PSScriptRoot/guest/busy.cs", (Built-Slow) "$kit/rig" -Force
New-Item -ItemType Directory -Force "$kit/rig/screens" | Out-Null; Copy-Item (Built-Screens) "$kit/rig/screens" -Force
$scenarios | Copy-Item -Destination "$kit/scenarios" -Force

$from = [ordered]@{}; foreach ($part in $parts) { $from[$part[0]] = @(@($from[$part[0]]) + $part[1] | Where-Object { $_ } | Select-Object -Unique) -join ' + ' }
$summary = [ordered]@{ version = $version; forGate = $forGate; omarchy = $sha; zip = $(if ($zipped) { "$(Get-Content "$chosen/ZIP.txt" -First 1)" }); standins = @($lacks); parts = $from; scenarios = @($scenarios.BaseName) }
[IO.File]::WriteAllText("$kit/kit.json", ($summary | ConvertTo-Json -Depth 4))
[pscustomobject]$summary
