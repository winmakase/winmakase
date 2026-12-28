#Requires -Version 7
# publish.ps1 lays this as LAB/artifacts/rig/now/sandbox/run.ps1 and gate.ps1, where everybody's notes say that the rig is. It is no rig: it hands on, in this same process, to the file of its own name in the
# folder of the commit that trunk.txt names. That folder never changes, so a run that waits for hours has one rig from its start to its end, and says which.
$ErrorActionPreference = 'Stop'; $up = $PSScriptRoot; while (-not (Test-Path "$up/trunk.txt")) { $up = Split-Path $up; if (-not $up) { throw "no trunk.txt above $PSScriptRoot" } }
$commit = ([IO.File]::ReadAllText("$up/trunk.txt") -split '[\s,]')[0]; $to = "$up/tests/$($commit.Substring(0, 12))/tests/sandbox/$(Split-Path $PSCommandPath -Leaf)"; if (-not (Test-Path $to)) { throw "the rig of $commit is not there: $to" }
# "-Scenario a,b -Trunk" as it was given: a name with what stands behind it, and one with nothing behind it is a switch.
$named = @{}; $rest = @(); for ($i = 0; $i -lt $args.Count; $i++) {
  if ("$($args[$i])" -notmatch '^-([A-Za-z]\w*):?$') { $rest += $args[$i]; continue }; $n = $Matches[1]
  if ($i + 1 -lt $args.Count -and "$($args[$i + 1])" -notmatch '^-[A-Za-z]\w*:?$') { $named[$n] = $args[++$i] } else { $named[$n] = $true }
}
"$((Get-Date).ToString('HH:mm:ss')) the rig is trunk's $($commit.Substring(0, 12)), $to"
& $to @named @rest; exit $LASTEXITCODE
