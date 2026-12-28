# A kit and what judges it are one commit. So the gate lays the tests of the kit's own commit out by themselves and goes on from there; what lies in anybody's folder counts for nothing.
# A test can be at fault where the kit is not. Then a later commit's tests may judge it, but only one that descends from the kit's and differs from it in tests/ and in nothing else. The gate
# looks at both here, whoever starts it, and its table names both commits.
function Kit-Commit([string]$Version) { $c = (@([IO.File]::ReadAllLines($Version))[0] -split '\s+')[1]; if ($c -notmatch '^[0-9a-f]{12,40}$') { throw "the kit does not say which commit it is of: '$c'" }; $c }
# From a folder below it git would compare and pack that folder alone.
function Top([string]$Repo) { $t = git -C $Repo rev-parse --show-toplevel; if ($LASTEXITCODE -or -not $t) { throw "$Repo is in no repository" }; "$t" }
function Whole-Commit([string]$Repo, [string]$Name) { $c = git -C $Repo rev-parse --verify --quiet "$Name^{commit}"; if ($LASTEXITCODE -or -not $c) { throw "there is no commit $Name in $Repo" }; "$c" }
# Whether this commit's tests may judge that kit: nothing, or why not.
function Why-Not-Judge([string]$Repo, [string]$Kit, [string]$Tests) {
  $Repo = Top $Repo; if ($Kit -eq $Tests) { return }; git -C $Repo merge-base --is-ancestor $Kit $Tests; if ($LASTEXITCODE) { return "$($Tests.Substring(0, 12)) does not descend from the kit's $($Kit.Substring(0, 12))" }
  $other = @(git -C $Repo diff --name-only --no-renames $Kit $Tests -- . ':(exclude)tests'); if ($LASTEXITCODE) { return 'git could not compare the two' }
  if ($other) { "$($Tests.Substring(0, 12)) differs from the kit's $($Kit.Substring(0, 12)) outside tests/ too, in $($other.Count) files: $(@($other | Select-Object -First 5) -join ', ')" }
}
# The tests of a commit, and the few files of the installer that they name, in LAB/artifacts/rig/tests/<commit>. COMMIT.txt is written last, so one that has it is whole.
function Lay-Tests([string]$Repo, [string]$Commit, [string]$Lab) {
  $Repo = Top $Repo; $to = "$Lab/artifacts/rig/tests/$($Commit.Substring(0, 12))"; if ((Test-Path "$to/COMMIT.txt") -and [IO.File]::ReadAllText("$to/COMMIT.txt").Trim() -eq $Commit) { return $to }
  $null = New-Item -ItemType Directory -Force $to; $tar = "$to.tar"; $parts = @('tests', 'installer/v2' | Where-Object { git -C $Repo ls-tree $Commit $_ })
  git -C $Repo -c core.autocrlf=false archive --format=tar -o $tar $Commit @parts; if ($LASTEXITCODE) { throw "git archive of $Commit failed" }
  & "$env:WINDIR/System32/tar.exe" -xf $tar -C $to; if ($LASTEXITCODE) { throw "the tests of $Commit could not be unpacked" }; [IO.File]::Delete($tar); [IO.File]::WriteAllText("$to/COMMIT.txt", "$Commit`n"); $to
}
# The newest green run of a scenario by a rig that is this commit's: nothing in tests/sandbox differs, but for what only says or tests itself on the host. Nothing when there is none.
function Green-Since([string]$Repo, [string]$Commit, [string]$Lab, [string]$Scenario) {
  $Repo = Top $Repo; foreach ($d in [IO.Directory]::GetDirectories("$Lab/out", "$Scenario-*") | Where-Object { (Split-Path $_ -Leaf) -match "^$Scenario-\d{4}-\d{6}$" } | Sort-Object -Descending) {
    $r = try { Get-Content -LiteralPath "$d/result.json" -Raw -ErrorAction Stop | ConvertFrom-Json } catch { continue }; $of = "$($r.ran.from.commit)"; if (-not $r.pass -or $r.notResult -or -not $of -or @($r.ran.from.loose).Count) { continue }
    git -C $Repo diff --quiet $of $Commit -- tests/sandbox ':(exclude)tests/sandbox/README.md' ':(exclude)tests/sandbox/host/*-test.ps1' 2>$null; if (-not $LASTEXITCODE) { return Split-Path $d -Leaf }
  }
}
