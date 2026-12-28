#Requires -Version 7
<#
.SYNOPSIS
Turns what a passing "shell" run of the rig recorded into this folder's two fixtures.
.DESCRIPTION
session.json: each thing the shell asked the stand-in for, once, in the order it first did, and the events that came of it.
replies.json: what the stand-in answered, with one window open, and of a list the first two. fakehypr serves these same
answers in the Sandbox.
Run it when the stand-in's answers change on purpose, and read the diff.
.EXAMPLE
pwsh -File tests/contract/record.ps1 -Run "$env:WINMAKASE_LAB/out/shell-1222-151923"
#>
param([Parameter(Mandatory)][string]$Run)
$ErrorActionPreference = 'Stop'
$result = Get-Content "$Run/result.json" -Raw | ConvertFrom-Json
if (-not $result.pass -or -not (Test-Path "$Run/replies.json")) { throw "$Run did not pass, or not on the real stand-in" }
$given = Get-Content "$Run/replies.json" -Raw | ConvertFrom-Json -AsHashtable

# Process and window numbers and profile folders differ from run to run.
$ids = @{}
function Clean([string]$Text) {
  $Text = [regex]::Replace($Text, '(?<=0x|v2>>)[0-9a-f]{4,}', { param($m) if (-not $ids[$m.Value]) { $ids[$m.Value] = '{0:x}' -f (0x1000 + $ids.Count + 1) }; $ids[$m.Value] })
  $Text -replace 'function: [0-9A-F]+', 'function: 0' -replace '(?<="pid": )\d+', '1' -replace '[A-Z]:[\\/]+Users[\\/]+[^\\/"]+', 'C:/Users/user'
}
$from = [ordered]@{
  run = Split-Path $Run -Leaf; recorded = ([datetime]$result.host.started).ToString('yyyy-MM-dd'); omarchy = $result.kit.omarchy
  standIn = $given.standIn; where = 'Windows Sandbox, one screen without a name of its own'
}

$replies = [ordered]@{}
foreach ($r in $given.replies.GetEnumerator()) {
  $text = Clean $r.Value; $value = $text -match '^[\[{]' ? ($text | ConvertFrom-Json -AsHashtable -NoEnumerate) : $text
  $replies[$r.Key] = $value -is [array] ? @($value | Select-Object -First 2) : $value
}

# "asked X -> n bytes" for a question, "n us dispatch X -> ok" for an order, then the events it caused.
# The shell's first words are its screens; before that only the rig has asked, to see whether the stand-in is up.
$steps = [Collections.Generic.List[object]]::new(); $last = $null; $started = $false
foreach ($line in (Get-Content "$Run/hypr.txt") -replace '^\s*[\d.]+ ') {
  if ($line -like 'asked winmakase/screens*') { $started = $true }
  if ($line -like 'asked rig/recording*') { break }
  if (-not $started) { continue }
  if ($line -match '^asked (.*) -> \d+ bytes$' -or $line -match '^\d+ us (dispatch .*) -> ok$') {
    $ask = $Matches[1]; $last = $null
    if ($ask -notin $steps.ask) { $last = [ordered]@{ ask = $ask; events = [Collections.Generic.List[string]]::new() }; $steps.Add($last) }
  } elseif ($last -and $line -match '^event (.*)$') { $last.events.Add((Clean $Matches[1])) }
}
# Windows opening and closing by themselves come between; only an order's own events belong to it.
foreach ($s in $steps) { if ($s.ask -notmatch '^(dispatch|reload)') { $s.Remove('events') } }

$json = @{ Depth = 6; EscapeHandling = 'Default' }
[ordered]@{ from = $from; steps = $steps } | ConvertTo-Json @json | Set-Content "$PSScriptRoot/fixtures/session.json"
[ordered]@{ from = $from; replies = $replies } | ConvertTo-Json @json | Set-Content "$PSScriptRoot/fixtures/replies.json"
"$($steps.Count) requests and $($replies.Count) replies from $($from.run)"
