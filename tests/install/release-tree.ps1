#Requires -Version 7
<#
.SYNOPSIS
Export one commit, without history, into a new directory outside any checkout.
.EXAMPLE
pwsh -File tests/install/release-tree.ps1 -Commit (git rev-parse HEAD) -To ../public-tree -Patterns ../private-patterns.txt
.DESCRIPTION
Prepare the local patterns with private.ps1 -SavePatterns first. Test PC names in
that file become lane1 and lane2 in list order, in the export alone. A failed
check leaves no export. Run private.ps1 -Tree again after any change to the result.
#>
param(
  [Parameter(Mandatory)][ValidatePattern('^[0-9a-fA-F]{7,40}$')][string]$Commit,
  [Parameter(Mandatory)][string]$To,
  [Parameter(Mandatory)][string]$Patterns
)
$ErrorActionPreference = 'Stop'
$repo = "$PSScriptRoot/../.."
$id = git -C $repo rev-parse --verify "$Commit^{commit}"
if ($LASTEXITCODE -or !$id) { throw 'Expected a commit id' }
$dest = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($To)
if (Test-Path -LiteralPath $dest) { throw 'Destination already exists' }
$parent = Get-Item -LiteralPath (Split-Path $dest) -Force
for ($dir = $parent; $dir; $dir = $dir.Parent) {
  if ($dir.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint) -or (Test-Path -LiteralPath "$($dir.FullName)/.git")) {
    throw 'Use a plain directory outside git'
  }
}

# Plans include retired designs, private decisions and builder handoffs.
# Research, evidence and prototypes include local machine data.
$omit = 'docs/plans','docs/research','docs/verification','spike','.wip',
        'docs/DESIGN.md','docs/TODO.md','CLAUDE.md'
$paths = @('.') + @($omit | ForEach-Object { ":(exclude,literal,icase)$_" })
$excluded = '\t(?:' + (($omit | ForEach-Object { [regex]::Escape($_) }) -join '|') + ')(?:/|$)'
$entries = @(git -C $repo -c core.quotePath=false ls-tree -r $id | Where-Object { $_ -notmatch $excluded })
if ($LASTEXITCODE -or !$entries.Count -or ($entries -notmatch '^100644 blob ')) { throw 'Expected a tree of regular files' }

# The gate, lane definitions, examples and comments must all use the same names.
# Only replace whole names. The strict check below must still reject any residue.
try { $pcs = (Get-Content -Raw -LiteralPath $Patterns | ConvertFrom-Json -AsHashtable)['test PC'] }
catch { throw 'Cannot read the private patterns' }
if ($pcs -isnot [array] -or $pcs.Count -ne 2 -or $pcs[0] -eq $pcs[1]) { throw 'Expected two distinct test PCs' }
$aliases = @{}
for ($i = 0; $i -lt $pcs.Count; $i++) {
  if ($pcs[$i] -isnot [string] -or !$pcs[$i].Trim()) { throw 'Invalid test PC name' }
  $aliases[$pcs[$i]] = "lane$($i + 1)"
}
$lane = '(?<!\w)(?:' + (($pcs | ForEach-Object { [regex]::Escape($_) }) -join '|') + ')(?!\w)'
$utf8 = [Text.UTF8Encoding]::new($false, $true)
$changed = 0
$zip = New-TemporaryFile
$stage = $null
try {
  git -C $repo -c core.autocrlf=false archive --format=zip "--output=$zip" $id -- @paths
  if ($LASTEXITCODE) { throw 'git archive failed' }
  $stage = New-Item -ItemType Directory -Path $parent.FullName -Name ([IO.Path]::GetRandomFileName())
  [IO.Compression.ZipFile]::ExtractToDirectory($zip.FullName, $stage.FullName)
  # Check even substitutions made by git attributes, before trusting the archive.
  foreach ($entry in $entries) {
    $meta, $path = $entry -split '\t', 2
    $file = Join-Path $stage.FullName $path
    $bytes = [IO.File]::ReadAllBytes($file)
    $hash = [Security.Cryptography.IncrementalHash]::CreateHash('SHA1')
    try {
      $hash.AppendData([Text.Encoding]::ASCII.GetBytes("blob $($bytes.Length)`0"))
      $hash.AppendData($bytes)
      if ([Convert]::ToHexString($hash.GetHashAndReset()) -ne $meta.Split(' ')[2]) { throw 'Archive changed a file' }
    } finally { $hash.Dispose() }
    try { $text = $utf8.GetString($bytes) }
    catch { throw 'Non-UTF8 input. Review before release.' }
    if ($text -match $lane) {
      $public = $text -replace $lane, { $aliases[$_.Value] }
      [IO.File]::WriteAllText($file, $public, $utf8)
      $changed++
    }
  }
  if (@(Get-ChildItem -LiteralPath $stage.FullName -File -Recurse -Force).Count -ne $entries.Count) { throw 'Incomplete export' }
  "Replaced lane names in $changed files"
  & "$PSScriptRoot/private.ps1" -Tree $stage.FullName -Patterns $Patterns
  if ($LASTEXITCODE) { exit 1 }
  [IO.Directory]::Move($stage.FullName, $dest)
  "Exported $($entries.Count) files from $id"
} finally {
  Remove-Item -LiteralPath $zip.FullName -Force
  if ($stage -and (Test-Path -LiteralPath $stage.FullName)) { Remove-Item -LiteralPath $stage.FullName -Recurse -Force }
}
