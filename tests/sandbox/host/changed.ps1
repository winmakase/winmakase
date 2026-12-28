# What of a kit is another than in the last one that went through the whole gate, by the four parts that a line of tests/gate.txt can be about. In nine's night two kits differed in the window manager
# alone, and all 72 lines ran again, as every program of ours has its commit's id in it. So those are compared by what they are built from, and every other file by its sum before it was signed.
# A file that nobody has given to a part counts for all of them.
$parts = 'noren', 'shell', 'commands', 'session'; $programs = [ordered]@{ noren = 'winmakase-hypr'; commands = 'winmakase-omarchy'; session = 'winmakase-session' }
$ours = '^(hypr/(winmakase-hypr|hyprctl)|cmds/winmakase-omarchy|launcher/winmakase|winmakase|winmakase-session)\.exe$'
$inKit = [ordered]@{ '^omarchy/(config|default)/hypr/' = 'noren', 'shell', 'commands'; '^(omarchy|git|tools)/' = 'shell', 'commands'; '^(qs|fonts|standins)/' = @('shell'); '^cmds/' = @('commands'); '^licences/|^(version\.txt|before-signing\.sha256)$' = @() }
$inSource = [ordered]@{ '^crates/[^/]+/(tests|sandbox)/|^(docs|tests|spike|\.github)/|^[^/]+\.md$|^(LICENSE|\.gitignore|\.gitattributes)$' = @(); '^(Cargo\.toml|Cargo\.lock|rust-toolchain\.toml|\.cargo/.*)$' = @($programs.Keys); '^installer/' = @('session') }
# A program's crate and all that it stands on, by the paths in their Cargo.toml.
function Crates-Of([string]$Repo, [string]$Commit, [string]$Crate) {
  $next = [Collections.Generic.Queue[string]]::new(); $next.Enqueue($Crate); $had = [ordered]@{}
  while ($next.Count) { $c = $next.Dequeue(); if ($had.Contains($c)) { continue }; $had[$c] = $true; foreach ($m in [regex]::Matches((@(git -C $Repo show "$($Commit):crates/$c/Cargo.toml" 2>$null) -join "`n"), 'path\s*=\s*"\.\./([\w-]+)"')) { $next.Enqueue($m.Groups[1].Value) } }
  @($had.Keys)
}
function Kit-Sums([string]$Zip) { $f = "$Zip/before-signing.sha256"; if (-not (Test-Path $f)) { $f = "$Zip/files.sha256" }; $sums = @{}; foreach ($l in [IO.File]::ReadAllLines($f)) { if ($l) { $h, $n = $l -split '\s+', 2; $sums[$n] = $h } }; $sums }
# The parts that changed, in the order above, each with the files that say so.
function Changed-Parts([string]$Lab, [string]$Was, [string]$WasCommit, [string]$Is, [string]$IsCommit) {
  $repo = Top $Lab; $by = @{}; foreach ($p in $parts) { $by[$p] = @() }
  $of = { param($File, $Table) foreach ($k in $Table.Keys) { if ($File -match $k) { return $Table[$k] } }; $parts }
  $a = Kit-Sums "$Lab/artifacts/rig/sets/$Was/zip"; $b = Kit-Sums "$Lab/artifacts/rig/sets/$Is/zip"
  foreach ($f in @($a.Keys) + @($b.Keys) | Sort-Object -Unique) { if ($a[$f] -ne $b[$f] -and $f -notmatch $ours) { foreach ($p in @(& $of $f $inKit)) { $by[$p] += $f } } }
  $stands = @{}; foreach ($p in $programs.Keys) { $stands[$p] = @($WasCommit, $IsCommit | ForEach-Object { Crates-Of $repo $_ $programs[$p] }) }
  $files = @(git -C $repo diff --name-only --no-renames $WasCommit $IsCommit); if ($LASTEXITCODE) { throw "git could not compare $WasCommit and $IsCommit" }
  foreach ($f in $files) {
    $which = if ($f -match '^crates/([^/]+)/(?!(tests|sandbox)/)') { $c = $Matches[1]; $w = @($programs.Keys | Where-Object { $stands[$_] -contains $c }); $w ? $w : $parts } else { & $of $f $inSource }
    foreach ($p in @($which | Where-Object { $_ })) { $by[$p] += $f }
  }
  $r = [ordered]@{}; foreach ($p in $parts) { if ($by[$p]) { $r[$p] = $by[$p] } }; $r
}
# Which lines are asked for that. A line that names no part always is: so the core of every gate is what has no word, and a new line is in it until its owner says what it is about.
# Beside those of the changed parts: a line that was not green in the gate before, as nobody knows it to be good, one that was not in it, and one whose own test changed since.
function Who-Is-Asked($Entries, [string[]]$Parts, $Stood, [scriptblock]$Mended) {
  $asked = @(); $spared = @()
  foreach ($e in $Entries) {
    $about = @($e.about | Where-Object { $_ }); $its = @($about | Where-Object { $_ -in $Parts }); $then = @($Stood | Where-Object { $_.scenario -eq $e.name -and [bool]$_.loaded -eq [bool]$e.loaded -and [bool]$_.person -eq [bool]$e.person })[0]
    $why = if (-not $about) { 'always' } elseif ($its) { $its -join ', ' } elseif (-not $then) { 'not asked before' } elseif ($then.verdict -notin 'GREEN', 'NOT FOR THIS SHELL') { "$($then.verdict.ToLower()) before" } elseif (& $Mended $e) { 'its test changed' }
    if ($why) { $e | Add-Member because $why -Force; $asked += $e } else { $spared += $e }
  }
  @{ asked = $asked; spared = $spared }
}
