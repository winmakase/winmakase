#Requires -Version 7
<#
.SYNOPSIS
Makes a commit's tests the ones that a run from LAB/artifacts/rig/now starts with: it lays them out as the gate does, in a folder of their own that never changes, writes the commit into
LAB/artifacts/rig/trunk.txt, and puts host/hand-on.ps1 where run.ps1 and gate.ps1 have always been. A run that waits already keeps the rig it began with. -Proven says what stands behind it.
.EXAMPLE
pwsh -File tests/sandbox/publish.ps1 -Commit 545db63 -Proven 'judges-1225-152424'
#>
param([Parameter(Mandatory)][string]$Commit, [string]$Proven, [string]$Lab = (& "$PSScriptRoot/host/lab.ps1"))
$ErrorActionPreference = 'Stop'; . "$PSScriptRoot/host/commit.ps1"; $whole = Whole-Commit $PSScriptRoot $Commit; $at = Lay-Tests $PSScriptRoot $whole $Lab; $rig = "$Lab/artifacts/rig"
foreach ($f in 'run.ps1', 'gate.ps1') { if (-not (Test-Path "$at/tests/sandbox/$f")) { throw "$whole has no tests/sandbox/$f" } }
# "restart" and "judges" judge the rig and no kit, so no gate asks for them. Here they are asked for.
$green = @(foreach ($s in 'restart', 'judges') { $r = Green-Since $PSScriptRoot $whole $Lab $s; if (-not $r) { throw "no rig goes out without a green $s since tests/sandbox last changed. pwsh -File $at/tests/sandbox/run.ps1 -Place vm -Scenario restart,judges -Set <kit> -Trunk" }; $r }) -join ', '
function Swap-In([string]$File, [string]$Text) { [IO.File]::WriteAllText("$File.new", $Text); [IO.File]::Move("$File.new", $File, $true) }
Swap-In "$rig/trunk.txt" "$whole, since $(Get-Date -Format 'HH:mm, d MMMM'). $green$(if ($Proven) { ", $Proven" })`n"
$null = New-Item -ItemType Directory -Force "$rig/now/sandbox"; $handOn = [IO.File]::ReadAllText("$PSScriptRoot/host/hand-on.ps1"); foreach ($f in 'run.ps1', 'gate.ps1') { Swap-In "$rig/now/sandbox/$f" $handOn }
Swap-In "$Lab/rig-ready.txt" "$rig/now/sandbox/run.ps1`n"
"a run from $rig/now takes $($whole.Substring(0, 12)) from here on, in $at"
