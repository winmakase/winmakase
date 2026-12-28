#Requires -Version 7
<#
.SYNOPSIS
Builds noren-try and winmakase-hypr with a static C runtime and puts them, the pretend stand-in, the foreground probe, the
pretend bar and the scenarios where the rig takes a builder's things from: noren, noren-focus, noren-monitors, noren-many and noren-clicked for Noren by
itself, and those in hypr/scenarios for the stand-in with Noren behind it. Then, for each of them:
pwsh -File <LAB/rig-ready.txt> -Scenario noren -TimeoutMinutes 14
.EXAMPLE
pwsh -File crates/noren-win/sandbox/pack.ps1 -Parts switch,hung     # a run of these parts only
#>
param(
  [string[]]$Parts,
  [switch]$NoBuild,
  [string]$Lab = (& "$PSScriptRoot/../../../tests/sandbox/host/lab.ps1")
)
$ErrorActionPreference = 'Stop'
$scenarios = [ordered]@{
  'noren'       = 'switch', 'close', 'ontop', 'raise', 'hung', 'alttab', 'odd', 'elevated', 'foreign', 'explorer'
  'noren-focus' = 'front', 'keys', 'mouse'
  'noren-monitors' = 'monitors', 'display'
  'noren-many'  = @('many')
  'noren-clicked' = @('clicked')
}
if ($Parts) { $scenarios = @{ noren = @($Parts | ForEach-Object { $_ -split ',' }) } }
# Milliseconds for the median, on a machine that starts a program in the rig's usual 75 ms. Slower ones get more. They
# are some 1.5 times the slower of two cold runs, on a host whose processors were busy. That for ten windows is what the
# design measured for calls made one at a time.
$budgets = @{ SURE = "'tap', 'second-tap'"; SWITCH3 = 40; SWITCH10 = 80; FOCUS = 25; SURFACED = 75; REFOCUS = 55; HUNG = 100; ALONE = 20; ALTTAB = 65 }
$root = (Resolve-Path "$PSScriptRoot/../../..").Path; $built = "$root/target/guest"
# Whoever has a build on the desk has to be able to read what is in it.
$loose = @(git -C $root status --porcelain); if ($LASTEXITCODE -or $loose) { throw "nothing is packed while there are changes that are in no commit: $($loose -join ', ')" }
if (-not $NoBuild) {
  $env:RUSTFLAGS = '-C target-feature=+crt-static' # for this process only: the guest has no C runtime
  cargo build --release -p noren-win -p winmakase-hypr --offline --manifest-path "$root/Cargo.toml" --target-dir $built
  if ($LASTEXITCODE) { throw 'cargo build failed' }
  # Once more as the stand-in's own build is, which takes the C runtime from a file beside it. That is how the rig's pretend monitors
  # get into a program (its guest/screens.rs), for hypr-monitors and hypr-tiling.
  $env:RUSTFLAGS = '-C target-feature=-crt-static'
  cargo build --release -p winmakase-hypr --offline --manifest-path "$root/Cargo.toml" --target-dir "$built/screens"
  if ($LASTEXITCODE) { throw 'cargo build failed' }
}
# The rig runs nothing for anybody while two folders have a scenario of the same name.
$names = @($scenarios.Keys | ForEach-Object { "$_.ps1" }) + @(Get-ChildItem "$PSScriptRoot/hypr/scenarios/*.ps1" | ForEach-Object Name)
$twice = @(Get-ChildItem "$Lab/artifacts/*/scenarios/*.ps1" | Where-Object { $_.Directory.Parent.Name -ne 'tiler' -and $_.Name -in $names })
if ($twice) { throw "another folder has a scenario of that name: $($twice -join ', ')" }
$to = "$Lab/artifacts/tiler"; New-Item -ItemType Directory -Force "$to/guest/screens", "$to/scenarios" | Out-Null
foreach ($name in 'keys', 'front', 'bar', 'clicked') {
  & "$env:WINDIR/Microsoft.NET/Framework64/v4.0.30319/csc.exe" /nologo /optimize "/out:$("$to/guest/$name.exe".Replace('/', '\'))" "$PSScriptRoot\$name.cs"
  if ($LASTEXITCODE) { throw "$name.cs did not compile" }
}
Copy-Item "$built/release/noren-try.exe", "$built/release/winmakase-hypr.exe" "$to/guest" -Force
Copy-Item "$built/screens/release/winmakase-hypr.exe" "$to/guest/screens" -Force
# What was packed, for the check in hypr/behind.ps1. The lines of other builds that lie there are left as they are.
$commit = "$(git -C $root describe --always --exclude '*') ($(git -C $root branch --show-current))"
$ours = foreach ($at in 'winmakase-hypr.exe', 'screens\winmakase-hypr.exe') { "$at $((Get-FileHash "$to/guest/$at").Hash) $commit" }
$others = if (Test-Path "$to/guest/BUILDS.txt") { [IO.File]::ReadAllLines("$to/guest/BUILDS.txt") | Where-Object { $_ -and $_ -notmatch '^(screens\\)?winmakase-hypr\.exe ' } }
[IO.File]::WriteAllLines("$to/guest/BUILDS.txt", [string[]]@($ours) + @($others))
# The recorded session is the rig's, and the guest has no other way to it.
New-Item -ItemType Directory -Force "$to/guest/contract" | Out-Null; Copy-Item "$Lab/artifacts/rig/contract/fixtures/*.json" "$to/guest/contract" -Force
Copy-Item "$PSScriptRoot/hypr/*.ps1" "$to/guest" -Force; Copy-Item "$PSScriptRoot/hypr/scenarios/*.ps1" "$to/scenarios" -Force
$hash = (Get-FileHash "$to/guest/noren-try.exe" -Algorithm SHA256).Hash
$template = [IO.File]::ReadAllText("$PSScriptRoot/noren.template.ps1").Replace('@@HASH@@', $hash)
foreach ($b in $budgets.GetEnumerator()) { $template = $template.Replace("@@$($b.Key)@@", $b.Value) }
foreach ($s in $scenarios.GetEnumerator()) { [IO.File]::WriteAllText("$to/scenarios/$($s.Key).ps1", $template.Replace('@@PARTS@@', $s.Value -join ' ')) }
"packed noren-try ($hash) into $to, $(($scenarios.GetEnumerator() | ForEach-Object { "$($_.Key): $($_.Value)" }) -join '; ')"
