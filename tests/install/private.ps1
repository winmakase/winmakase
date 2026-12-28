#Requires -Version 7
<#
.SYNOPSIS
Whether a commit, or any before it, holds something of the PC it was written on: a monitor's serial number, the PC's name, the user's folder, the name of a wireless network.
.DESCRIPTION
With -Rev, look in git, including history unless given -TipOnly.
For a fresh tree, use -SavePatterns with -TestPC (both names) once on the build PC.
Keep that JSON outside the exported tree, in private storage. Review saved WLAN profiles
for test fixtures. Add any other PCs' serials, profiles and networks there. Refresh it
when hardware or networks change. Never put the values in a report.
Use -Tree with -Patterns on the actual files, including hidden files and names.
.EXAMPLE
pwsh -File tests/install/private.ps1 -Rev HEAD
#>
[CmdletBinding(DefaultParameterSetName='Git')]
param(
  [Parameter(ParameterSetName='Git')][string]$Rev = 'HEAD',
  [Parameter(ParameterSetName='Git')][string]$Repo = "$PSScriptRoot/../..",
  [Parameter(ParameterSetName='Git')][switch]$TipOnly,
  [Parameter(ParameterSetName='Save',Mandatory)][string]$SavePatterns,
  [Parameter(ParameterSetName='Save',Mandatory)][string[]]$TestPC,
  [Parameter(ParameterSetName='Tree',Mandatory)][string]$Tree,
  [Parameter(ParameterSetName='Tree',Mandatory)][string]$Patterns
)
$ErrorActionPreference = 'Stop'; $of = [ordered]@{}
if ($PSCmdlet.ParameterSetName -eq 'Tree') {
  $root = Get-Item -LiteralPath $Tree -Force
  if (!$root.PSIsContainer -or $root.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) { throw 'Expected a plain directory' }
  try { $of = Get-Content -Raw -LiteralPath $Patterns | ConvertFrom-Json -AsHashtable }
  catch { throw 'Cannot read the private patterns' }
  $rules = [ordered]@{}
  foreach ($kind in 'PC', 'test PC', 'profile', 'serial', 'network') {
    $values = $of[$kind]
    if ($values -isnot [array] -or !$values.Count -or @($values | Where-Object { $_ -isnot [string] -or !$_.Trim() }).Count) {
      throw "Missing or invalid patterns for $kind"
    }
    if ($kind -eq 'test PC' -and @($values | Sort-Object -Unique).Count -lt 2) { throw 'Expected both test PCs' }
    $literal = ($values | ForEach-Object { [regex]::Escape($_) }) -join '|'
    $rules[$kind] = if ($kind -eq 'profile') { "Users[\\/]+(?:$literal)" } else { $literal }
  }
  $rules['development path'] = '(?:D:|/mnt/d|/d)[\\/]+dev\b'
  $rules['worktree'] = 'winmakase-wt-[\w-]+'
  $rules['session'] = 'Claude-Session\s*:'
  # Skip git remotes, URL userinfo and Qt's high-DPI image suffixes.
  $rules['mail'] = '(?x)
    (?<![\w.+%-])
    (?! no-?reply@ | [\w.+%-]+@(?:users\.)?noreply\.github\.com\b | git@github\.com: )
    [\w.+%-]+@ (?![23]x\.png\b) [\w-]+(?:\.[\w-]+)*\.[a-z]{2,}\b'
  $hits = 0; $files = 0; $laneLines = 0; $laneFiles = 0
  $utf8 = [Text.UTF8Encoding]::new($false, $true)
  foreach ($item in Get-ChildItem -LiteralPath $root.FullName -Recurse -Force) {
    if ($item.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint) -or $item.Name -eq '.git') { throw 'Unexpected link or git metadata' }
    $name = [IO.Path]::GetRelativePath($root.FullName, $item.FullName).Replace('\','/')
    $body = ''
    if (!$item.PSIsContainer) {
      $files++
      try { $body = $utf8.GetString([IO.File]::ReadAllBytes($item.FullName)) }
      catch { throw 'Unreadable file or non-UTF8 input. Review before release.' }
      if ($body.Contains([char]0)) { throw 'Binary input. Review before release.' }
    }
    $privateName = $false
    foreach ($rule in $rules.Values) { if ($name -match $rule) { $privateName = $true; break } }
    if ($privateName) { $hits++; 'private filename (withheld)'; $name = '[withheld]' }
    foreach ($kind in $rules.Keys) {
      $text = $body
      if ($kind -eq 'mail') {
        if (!$body.Contains('@')) { continue }
        $text = $body -replace '://[^\s/]+@[^\s/]+/', '://'
      }
      if ($text -match $rules[$kind]) {
        $lines = @(($text -split '\r\n?|\n') -match $rules[$kind])
        $count = $lines.Count
        if ($kind -eq 'mail' -and $name -ceq 'tests/hyprkey/setup.sh') {
          # Arch's published WKD address is needed to look up the pinned bootstrap signer.
          # Allow only that exact command once, without copying its address into this file.
          foreach ($line in $lines) {
            $digest = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($utf8.GetBytes($line)))
            if ($digest -eq '6299AAF518B88324829A5262E65A7361328D65ECEE293BD7CD5B03058AAAA680') { $count--; break }
          }
          if (!$count) { continue }
        }
        "$kind | $count | $name"
        if ($kind -eq 'test PC') {
          $laneLines += $count; $laneFiles++
        }
        $hits++
      }
    }
  }
  if (!$files) { throw 'Empty tree' }
  if ($laneFiles) { "Test PCs: $laneLines lines in $laneFiles files" }
  if ($hits) { "RED: $hits findings in $files files checked"; exit 1 }
  "GREEN: checked $files files against the supplied patterns and release rules"
  exit 0
}

function Add([string]$Kind, [string]$What) {
  if (!$What.Trim()) { return }
  if (-not $of.Contains($Kind)) { $of[$Kind] = @() }
  if ($What -notin $of[$Kind]) { $of[$Kind] += $What }
}
# Each monitor that this PC has ever had. Windows keeps what it said of itself: its number in four bytes, and as text in one of four places.
foreach ($m in Get-ChildItem HKLM:\SYSTEM\CurrentControlSet\Enum\DISPLAY -ErrorAction SilentlyContinue | Get-ChildItem -ErrorAction SilentlyContinue) {
  $e = (Get-ItemProperty -LiteralPath "$($m.PSPath)\Device Parameters" -ErrorAction SilentlyContinue).EDID; if (-not $e -or $e.Count -lt 128) { continue }
  foreach ($at in 54, 72, 90, 108) { if ($e[$at] -eq 0 -and $e[$at + 1] -eq 0 -and $e[$at + 3] -eq 0xFF) { Add serial ([Text.Encoding]::ASCII.GetString($e[($at + 5)..($at + 17)]).Split([char]10)[0].Trim()) } }
  $n = [BitConverter]::ToUInt32([byte[]]$e[12..15], 0); if ($n -gt 0xFFFF -and $n -ne 0x01010101 <# what a maker writes who gives no number #>) { Add serial ('{0:X8}' -f $n); Add serial "$n" }
}
if (!$of.serial) { throw 'No monitor serials found' }
Add PC $env:COMPUTERNAME
netsh wlan show profiles 2>$null | ForEach-Object {
  if ($_ -match '^\s+(?:All|Current) User Profile\s+: (.+)$') {
    $network = $Matches[1].Trim()
    if ($SavePatterns -or $network -notmatch 'winmakase') { Add network $network }
  }
}
if ($LASTEXITCODE) { throw 'Cannot read wireless profiles' }
if ($SavePatterns) {
  foreach ($pc in $TestPC) { Add 'test PC' $pc }
  Add profile (Split-Path $env:USERPROFILE -Leaf)
  if (!$of.network -or $of['test PC'].Count -lt 2) { throw 'Expected wireless profiles and both test PCs' }
  $of | ConvertTo-Json | Out-File -LiteralPath $SavePatterns -NoClobber -Encoding utf8
  return
}
$user = Split-Path $env:USERPROFILE -Leaf; foreach ($s in '\', '/', '\\') { Add 'the folder of the user' "Users$s$user" }
$found = 0; $list = New-TemporaryFile
try {
  foreach ($kind in $of.Keys) {
    [IO.File]::WriteAllLines($list, [string[]]$of[$kind]); $at = @(git -C $Repo grep -I -i -c -F -f $list $Rev 2>$null | ForEach-Object { $_ -replace "^$([regex]::Escape($Rev)):" }); $lines = ($at | ForEach-Object { [int]($_ -split ':')[-1] } | Measure-Object -Sum).Sum
    if ($LASTEXITCODE -notin 0,1) { throw 'git grep failed' }
    "$($kind): $($of[$kind].Count) looked for, $([int]$lines) lines in $($at.Count) files$(if ($at) { ": $((($at | Select-Object -First 12) -replace ':(\d+)$', ' ($1)') -join ', ')$(if ($at.Count -gt 12) { ' and more' })" })"; $found += $at.Count
    if (-not $TipOnly) {
      $any = ($of[$kind] | ForEach-Object { [regex]::Escape($_) -replace '\\ ', ' ' }) -join '|'; $commits = @(git -C $Repo log --format=%h -i -E "-G$any" $Rev 2>$null)
      if ($LASTEXITCODE) { throw 'git log failed' }
      "  in its history: $($commits.Count) commits put such a line in or took one out"; $found += $commits.Count
    }
  }
} finally { Remove-Item $list -Force }
if ($found) { "RED: this commit is not for the public repository"; exit 1 }
"GREEN: no local matches at $Rev$(if (!$TipOnly) { ' or in its history' })"
