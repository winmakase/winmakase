#Requires -Version 7
# Do the checks that start our window manager's program refuse where a keeper runs? Nothing of ours is started: the program they get is a small one that leaves
# a mark, and the keeper is this PowerShell, by its name.  pwsh -File tests/keeper-here-test.ps1
$ErrorActionPreference = 'Stop'; $at = "$([IO.Path]::GetTempPath())keeper-here-$PID"; $null = [IO.Directory]::CreateDirectory($at); $bad = 0; $n = 0
$env:TMP = $env:TEMP = $at # where the replay keeps its log
$mark = "$at/started.txt"; $program = "$at/leaves-a-mark.cmd"; [IO.File]::WriteAllText($program, "@echo started>`"%~dp0started.txt`"`r`n")
function Is([string]$What, [bool]$So, [string]$Saw) { $script:n++; if (-not $So) { $script:bad++; "RED   ${What}: $Saw" } }
try {
  foreach ($check in @{ File = 'contract/replay.ps1'; Takes = '-Hypr' }, @{ File = 'hyprkey/compare.ps1'; Takes = '-Program' }) {
    $said = & pwsh -NoProfile -File "$PSScriptRoot/$($check.File)" $check.Takes $program -Keeper pwsh 2>&1 | Out-String; $code = $LASTEXITCODE
    Is "$($check.File) starts nothing beside a keeper, says why and ends with 2" ($code -eq 2 -and $said -match '^Not started: Winmakase runs on this PC' -and -not [IO.File]::Exists($mark)) "exit $code, started: $([IO.File]::Exists($mark)), said: $said"
    [IO.File]::Delete($mark)
    # So that the row above can go red: with no keeper there, the same call does start what it was given.
    $said = & pwsh -NoProfile -File "$PSScriptRoot/$($check.File)" $check.Takes $program -Keeper nobody-of-this-name 2>&1 | Out-String
    Is "$($check.File) starts it where no keeper is" ([IO.File]::Exists($mark)) "said: $said"; [IO.File]::Delete($mark)
    $names = [regex]::Match([IO.File]::ReadAllText("$PSScriptRoot/$($check.File)"), '\$Keeper = ''([^'']+)''').Groups[1].Value
    Is "$($check.File) looks for the keeper by its program's name" ([IO.File]::Exists("$PSScriptRoot/../crates/winmakase-session/src/bin/$names.rs")) "'$names'"
  }
} finally { [IO.Directory]::Delete($at, $true) }
if ($bad) { "$bad not so"; exit 1 }; "the checks that start our window manager: $n cases as they should be"
