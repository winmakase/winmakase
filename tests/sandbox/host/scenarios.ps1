# The errors that a scenario went on after without a word, by what PowerShell wrote about them in its run.txt. What a program of ours writes to its second output looks the same there and is none.
function Unhandled([string]$Text) {
  $from = [regex]::Match($Text, '(?m)^scenario \S+, kit '); if (-not $from.Success) { return }
  foreach ($m in [regex]::Matches($Text.Substring($from.Index), '(?m)^(?<what>[^\r\n]+)\r?\nAt (?<where>[^\r\n]+?:\d+) char:\d+\r?\n(?:\+[^\r\n]*\r?\n)*\s+\+ CategoryInfo[\s\S]*?FullyQualifiedErrorId : (?<id>\S+)')) { if ($m.Groups['id'].Value -notlike 'NativeCommandError*') { "$($m.Groups['what'].Value.Trim()) ($(Split-Path $m.Groups['where'].Value -Leaf))" } }
}
# Which file a scenario is. It lies in the repository, in tests/<owner>/scenarios, the rig's own in tests/sandbox/scenarios, and perhaps once more in its builder's published folder, where he works on it.
# Whoever says -Trunk gets the one from here and never the builder's, and so does the gate, which has the tests of the kit's own commit (host/commit.ps1). Everybody else gets the builder's
# when there is one. Two of one name are refused, as one would hide the other. Says which files, and which names clash.
function The-Scenarios([string]$Here, [string]$Lab, [bool]$Trunk, [string]$Name = '*') {
  $files = @(); $twice = @(); $had = @{}; $own = @(Get-ChildItem "$Here/scenarios/$Name.ps1", "$Here/../*/scenarios/$Name.ps1" -ErrorAction SilentlyContinue | Sort-Object FullName -Unique)
  $his = @(if (-not $Trunk) { Get-ChildItem "$Lab/artifacts/*/scenarios/$Name.ps1" -ErrorAction SilentlyContinue })
  foreach ($from in $his, $own) { foreach ($g in $from | Group-Object BaseName) { if ($had[$g.Name]) { continue }; $had[$g.Name] = $true; if ($g.Count -gt 1) { $twice += $g } else { $files += $g.Group[0] } } }
  @{ files = $files; twice = $twice }
}
# Why a set (artifacts/rig/sets/<name>) can't be laid out as it was asked for, or nothing. One with a ZIP.txt is a kit's zip and brings everything itself, its Noren too. Asked before there is a
# ticket: on 25 December a -Noren beside such a set was passed over without a word, and a set without its Noren stopped its turn, three turns on lane2 in half an hour.
function Set-Wrong([string]$Lab, [string]$Set, [string]$Noren) {
  if (-not $Set) { return }; $at = "$Lab/artifacts/rig/sets/$Set"; $zip = Test-Path "$at/artifacts/ZIP.txt"
  $needs = 'artifacts/port/qs/bin/quickshell.exe', 'artifacts/cmds' + @(if ($zip) { 'artifacts/omarchy', 'artifacts/noren/winmakase-hypr.exe', 'artifacts/zip-next/*.zip', 'zip/standins', 'zip/tools', 'zip/fonts' })
  $lacks = @($needs | Where-Object { -not (Test-Path "$at/$_") }); $its = "$at/artifacts/noren/winmakase-hypr.exe"; $has = Test-Path $its
  if ($zip -and $Noren) { "the set $Set is a kit's zip and brings its own Noren, so -Noren $Noren would be passed over: $($has ? "$(Build-In "$at/artifacts/noren") would run" : 'and its artifacts/noren is not there'). Leave -Noren out, or put that build into the set's artifacts/noren" }
  elseif ($lacks) { "the set $Set lacks $($lacks -join ', ')$($zip ? ', and with its ZIP.txt it has to bring them itself' : '')" }
  elseif ($has -and -not $zip -and -not $Noren) { "the set $Set has a Noren, $(Build-In "$at/artifacts/noren"), and only a set with a ZIP.txt brings its own: name the build with -Noren, or none would run" }
}
# New-Item can report success to two lanes racing to create the same directory.
# Rename an empty directory within the output folder. Windows grants the name to just one lane.
function Own-Folder([string]$Out, [string]$Name, [DateTime]$At) {
  if ($Name.IndexOfAny([IO.Path]::GetInvalidFileNameChars()) -ge 0) { throw "invalid scenario name: $Name" }
  $root = [IO.Path]::GetFullPath($Out)
  $empty = [IO.Directory]::CreateDirectory([IO.Path]::Combine($root, [IO.Path]::GetRandomFileName()))
  while ($true) {
    $run = "$Name-$($At.ToString('MMdd-HHmmss'))"
    $target = [IO.Path]::Combine($root, $run)
    try { [IO.Directory]::Move($empty.FullName, $target); return $run }
    catch [IO.IOException] { if (-not [IO.Directory]::Exists($target)) { throw }; $At = $At.AddSeconds(1) }
  }
}
# Which build lies in a folder: its commit, if it says so, and the start of the SHA-256 of its program.
function Build-In([string]$Folder) {
  $commit = if (Test-Path "$Folder/COMMIT.txt") { [regex]::Match("$(Get-Content "$Folder/COMMIT.txt" -First 1)", '\b(?=\w*\d)[0-9a-f]{7,40}\b').Value }; $own = @("$Folder/bin/quickshell.exe", "$Folder/winmakase-hypr.exe", "$Folder/winmakase-omarchy.exe" | Where-Object { Test-Path $_ }); if (-not $own) { $own = @(Get-ChildItem $Folder -Recurse -Depth 2 -Filter *.exe | Select-Object -First 12 | ForEach-Object FullName) }
  $own += @(Get-Item "$Folder/zip-next/*.zip" -ErrorAction SilentlyContinue | ForEach-Object FullName) # the installer's scenarios take the kit itself
  (@($commit) + @($own | ForEach-Object { "$(Split-Path $_ -Leaf) $((Get-FileHash $_).Hash.Substring(0, 16))" }) | Where-Object { $_ }) -join ', '
}
# The builders' folders of helpers as they are in the repository, each with the name it has in there: C:\t\port is tests/port/guest.
function Own-Guests([string]$Here) {
  foreach ($d in Get-ChildItem "$Here/.." -Directory | Where-Object { $_.Name -ne 'sandbox' -and (Test-Path "$($_.FullName)/guest") }) { @{ name = $d.Name; dir = "$($d.FullName)/guest"; given = "$($d.FullName)/given.txt" } }
}
# What they need and what can't lie in git: given.txt beside the scenarios has a line for each, its path and its SHA-256, or a path in this repository. The file comes from the builder's folder in
# the lab, and only the one with that sum.
function Given([string]$Here, [string]$Lab, $Guest) {
  if (-not (Test-Path $Guest.given)) { return }
  foreach ($l in [IO.File]::ReadAllLines($Guest.given)) {
    if ($l -match '^\s*(#|$)') { continue }; $file, $is = $l.Trim() -split '\s+', 2
    $from = if ($is -match '^[0-9a-f]{64}$') { "$Lab/artifacts/$($Guest.name)/guest/$file" } else { "$Here/../../$is" }
    if (-not (Test-Path $from)) { throw "$($Guest.given) names $file, and there is no $from" }
    if ($is -match '^[0-9a-f]{64}$' -and (Get-FileHash $from).Hash -ne $is) { throw "$from is not the file that $($Guest.given) means: its SHA-256 is another one" }
    @{ file = $file.Replace('\', '/'); from = $from }
  }
}
# What a scenario is, so that a result says what it ran and a run can tell that it was changed while it waited: one sum over itself and what it stands on, and the commit that has all of it so. That is
# the commit its folder was laid out from (COMMIT.txt), or the one its worktree stands on. Loose are the files that this commit does not have to the letter, and a builder's own copy outside of it.
function Origin([string]$Here, [string]$Lab, [string]$Scenario, [string]$Repo = $Lab) {
  $root = (Resolve-Path "$Here/../..").Path; $files = [string[]]@((Stands-On $Here $Lab $Scenario).files | Sort-Object); $hash = { param($Bytes) [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($Bytes)) }
  $sum = & $hash ([Text.Encoding]::UTF8.GetBytes(@($files | ForEach-Object { "$(Split-Path $_ -Leaf) $(& $hash ([IO.File]::ReadAllBytes($_)))" }) -join "`n")); $laid = Test-Path "$root/COMMIT.txt"; if (-not $laid) { $Repo = $root }
  $commit = if ($laid) { [IO.File]::ReadAllText("$root/COMMIT.txt").Trim() } else { "$(git -C $Repo rev-parse --verify --quiet HEAD 2>$null)" }
  $rel = @($files | ForEach-Object { [IO.Path]::GetRelativePath($root, $_).Replace('\', '/') }); $in = @($rel | Where-Object { $_ -notmatch '^(\.\.|\w:)' }); $has = @{}
  if ($commit -and $in) { foreach ($l in git -C $Repo -c core.quotepath=off ls-tree -r --full-tree $commit -- @in 2>$null) { $of, $path = $l -split "`t", 2; $has[$path] = ($of -split ' ')[2] } }
  $is = @{}; if ($in) { $all = @(git -C $Repo hash-object @(if ($laid) { '--no-filters' }) -- @($in | ForEach-Object { "$root/$_" })); for ($i = 0; $i -lt $in.Count; $i++) { $is[$in[$i]] = $all[$i] } }
  [ordered]@{ sum = $sum.Substring(0, 16); commit = $commit; loose = @($rel | Where-Object { -not $has[$_] -or $has[$_] -ne $is[$_] }) }
}
# In words, for a note.
function Origin-Says($O) { if ($O.trouble) { "not known: $($O.trouble)" } elseif (-not $O.loose.Count) { "of commit $($O.commit.Substring(0, 12))" } else { "of NO commit: $(@($O.loose | Select-Object -First 5) -join ', ')$(if ($O.loose.Count -gt 5) { " and $($O.loose.Count - 5) more" }) $($O.loose.Count -gt 1 ? 'are' : 'is') not as in $("$($O.commit)".PadRight(12).Substring(0, 12).Trim() | ForEach-Object { $_ ? $_ : 'any commit' })" } }
# What the programs came from.
function Has-Zip([string]$Lab, [string]$Set) { [bool]$Set -and (Test-Path "$Lab/artifacts/rig/sets/$Set/artifacts/ZIP.txt") }
function Set-Kind([string]$Lab, [string]$Set, [string]$Noren) {
  $zip = Has-Zip $Lab $Set; $of = if ($zip) { "the kit $((@([IO.File]::ReadAllLines("$Lab/artifacts/rig/sets/$Set/artifacts/ZIP.txt"))[0] -split ' ')[1])" } elseif ($Set) { "the set $Set, which is no kit" } else { 'what the builders have published' }
  "$of, $($Noren ? "with Noren $Noren" : $zip ? 'with its Noren' : 'WITHOUT Noren')"
}
# The files in the repository that a scenario stands on, itself first: its helpers by their names, and what those name. A second list has what is named as C:\t\<owner>\file and is not there.
# Whoever asks for many, of a folder in which nobody writes, says $standsOnce = @{} first: the gate asked twice for each of its lines, 0.35 s each time, and its lanes stood still for that.
function Stands-On([string]$Here, [string]$Lab, [string]$Scenario) {
  if ($null -eq $standsOnce) { return Find-Stands-On $Scenario (All-Helpers $Here $Lab) }
  if (-not $standsOnce.all) { $standsOnce.all = All-Helpers $Here $Lab }; if (-not $standsOnce[$Scenario]) { $standsOnce[$Scenario] = Find-Stands-On $Scenario $standsOnce.all }; $standsOnce[$Scenario]
}
function All-Helpers([string]$Here, [string]$Lab) {
  $guests = @(Own-Guests $Here); $at = @{}; $all = @(foreach ($g in $guests) { foreach ($f in Get-ChildItem $g.dir -Recurse -File) { $r = [IO.Path]::GetRelativePath($g.dir, $f.FullName).Replace('\', '/'); $at["$($g.name)/$r"] = $f.FullName; @{ owner = $g.name; rel = $r; full = $f.FullName } } }); foreach ($g in $guests) { foreach ($x in Given $Here $Lab $g) { $at["$($g.name)/$($x.file)"] = '' } }
  @{ guests = $guests; at = $at; all = $all; texts = @{} }
}
function Find-Stands-On([string]$Scenario, $Helpers) {
  $guests, $at, $all, $texts = $Helpers.guests, $Helpers.at, $Helpers.all, $Helpers.texts
  $next = [Collections.Generic.Queue[string]]::new(); $next.Enqueue((Resolve-Path $Scenario).Path); $had = [ordered]@{}; $lacks = [ordered]@{}; $names = @($guests.name)
  while ($next.Count) {
    $f = $next.Dequeue(); if ($had.Contains($f)) { continue }; $had[$f] = $true; if ($f -notmatch '\.(ps1|cs|qml|js|sh|txt)$') { continue }
    if (-not $texts[$f]) { $texts[$f] = (@([IO.File]::ReadAllLines($f) | Where-Object { $_ -notmatch '^\s*(#|//)' }) -join "`n").Replace('\', '/') }; $t = $texts[$f]; $mine = @($guests | Where-Object { $f.StartsWith((Resolve-Path $_.dir).Path, 'OrdinalIgnoreCase') })[0].name
    foreach ($h in $all) { if ($t -match "(?i)(?<![\w-])$(if ($h.owner -ne $mine) { "$([regex]::Escape($h.owner))/" })$([regex]::Escape($h.rel))(?![\w-])") { $next.Enqueue($h.full) } }
    foreach ($m in [regex]::Matches($t, "(?i)C:/t/($(@($names | ForEach-Object { [regex]::Escape($_) }) -join '|'))/([\w./-]*\w\.\w+)")) { $k = "$($m.Groups[1].Value)/$($m.Groups[2].Value)"; if (-not $at.ContainsKey($k) -and $k -notmatch '^cmds/[\w-]+\.exe$' <# the kit's own #>) { $lacks[$k] = $true } }
  }
  @{ files = @($had.Keys); lacks = @($lacks.Keys) }
}
# The coordinator's rule of 25 December: a scenario is in a line of the gate, or it says in its head why not ("# Not in the gate, as ..."), or it is deleted. These do neither, so nobody knows whether they still run.
function In-No-Line([string]$Here) {
  $asked = @([IO.File]::ReadAllLines("$Here/../gate.txt") | ForEach-Object { if ($_ -match '^[\w-]+:\s*([\w-]+)') { $Matches[1] } })
  @((The-Scenarios $Here '' $true).files | Where-Object { $_.BaseName -notin $asked -and [IO.File]::ReadAllText($_.FullName) -notmatch '(?m)^# Not in the gate, as \S' } | ForEach-Object BaseName | Sort-Object)
}
