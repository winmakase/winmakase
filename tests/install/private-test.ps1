#Requires -Version 7
# All names here are invented. Split planted lines so this test can itself ship.
$ErrorActionPreference = 'Stop'
$tmp = [IO.Directory]::CreateTempSubdirectory()
try {
  $tree = New-Item -ItemType Directory -Path "$tmp/tree"
  $patterns = "$tmp/local.json"
  @{
    PC = @('Desk-37')
    'test PC' = @('Lab-A', 'Lab-B')
    profile = @('local.fake')
    serial = @('AB+123')
    network = @('Wi.Fi [5]')
  } | ConvertTo-Json | Set-Content -LiteralPath $patterns

  $clean = @('Users\Public', 'a@users.noreply.github.com', 'noreply@example.org',
             'Wi-Fi 5', 'icon@2x.png', 'git@github.com:example/repo')
  $cases = @(
    @('PC', 'desk-37'),
    @('test PC', 'LAB-a'),
    @('test PC', 'lab-B'),
    @('profile', 'USERS/local.fake'),
    @('profile', 'Users\\local.fake'),
    @('serial', 'ab+123'),
    @('network', 'Wi.Fi [5]'),
    @('development path', ('D:' + '/dev/project')),
    @('development path', ('d:' + '\\dev\\project')),
    @('worktree', ('winmakase-' + 'wt-fixture')),
    @('session', ('Claude-' + 'Session: fixture')),
    @('mail', ('first+tag' + '@example.org'))
  )
  $file = "$tree/.sample"
  foreach ($case in $cases) {
    $kind, $plant = $case
    $clean + $plant | Set-Content -LiteralPath $file
    $report = & "$PSScriptRoot/private.ps1" -Tree $tree -Patterns $patterns
    if ($LASTEXITCODE -ne 1 -or "$kind | 1 | .sample" -notin $report -or "$report".Contains($plant)) {
      throw "Expected one redacted hit for $kind"
    }
    $clean | Set-Content -LiteralPath $file
    $report = & "$PSScriptRoot/private.ps1" -Tree $tree -Patterns $patterns
    if ($LASTEXITCODE -or "$report" -notlike 'GREEN:*') { throw "False positive after removing $kind" }
    "Red then green: $kind"
  }
  Rename-Item -LiteralPath $file -NewName 'LAB-A.txt'
  $report = & "$PSScriptRoot/private.ps1" -Tree $tree -Patterns $patterns
  if ($LASTEXITCODE -ne 1 -or "$report" -match 'LAB-A' -or "$report" -notlike '*withheld*') { throw 'Filename was missed or disclosed' }
  'Private filename withheld'
  exit 0
} finally { Remove-Item -LiteralPath $tmp.FullName -Recurse -Force }
