#Requires -Version 7
# Run before reserving the signed slot. Use a staged reference set and the
# prospective judge's committed scenarios, including their real guest setup.
param(
    [Parameter(Mandatory)][ValidatePattern('^kit-[a-f0-9]{16}$')][string]$Set,
    [Parameter(Mandatory)][string]$Tests,
    [string]$Lab = (& "$PSScriptRoot/host/lab.ps1")
)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/host/commit.ps1"
$judge = Whole-Commit $Lab $Tests
$laid = Lay-Tests $Lab $judge $Lab
. "$laid/tests/sandbox/host/release2.ps1"
$zip = (Get-Content -LiteralPath "$Lab/artifacts/rig/sets/$Set/.complete" -Raw).Trim()
if ($zip -notmatch '^[a-f0-9]{64}$' -or "kit-$($zip.Substring(0,16))" -ne $Set) { throw "Incomplete reference set $Set" }
$proof = @{ commit = $judge; zip = $zip; runs = @{} }
foreach ($fixture in Get-ReleaseFixtures) {
    $name = $fixture.name
    $arguments = @('-Set', $Set, '-Trunk', '-As', 'rig', '-Fresh', '-Place', $fixture.lane,
        '-Scenario', $name, '-Lab', $Lab)
    if ($fixture.person) { $arguments += '-Person' }
    $result = $null
    & ([Environment]::ProcessPath) -NoProfile -File "$laid/tests/sandbox/run.ps1" @arguments | ForEach-Object {
        Write-Host $_
        if ($_ -match "^\d\d:\d\d:\d\d PASS $name\b.*, results in (.+)$") { $result = Split-Path $Matches[1] -Leaf }
    }
    if ($LASTEXITCODE -ne 0 -or !$result) { throw "No fixture clearance. Read the $name run before booking the signed slot." }
    $proof.runs[$name] = $result
}
Assert-ReleaseFixtures $Lab $proof $judge
$id = [guid]::NewGuid().ToString('N')
$null = New-Item -ItemType Directory -Force "$Lab/out/fixtures"
[IO.File]::WriteAllText("$Lab/out/fixtures/$id.json", ($proof | ConvertTo-Json))
Write-Host "Both fixtures passed. For the signed gate use -Release2 -Fixtures $id"
$id
