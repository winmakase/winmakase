#Requires -Version 7
<#
.SYNOPSIS
Makes the signed one-button installer of a kit that pack.ps1 -Kit made, and puts it beside the kit's zip.
.DESCRIPTION
Inno Setup is not installed on this PC, so it works in a test machine, out of the finished zip (the scenario make-setup), and only the
signing is done here. Inno's uninstaller has to be signed before it goes in. Inno writes it out when it has none, and wants a new one only
when its own version or ours changes, so it is kept, and tests/install/given.txt names it. The installer that comes back is signed last.
.EXAMPLE
pwsh -File installer/v2/setup.ps1 -Zip D:/somewhere/winmakase-0.2.0-1234567.zip -Place vm
#>
param([Parameter(Mandatory)][string]$Zip, [string]$Place = 'vm', [string]$Lab = (& "$PSScriptRoot/../../tests/sandbox/host/lab.ps1"), [string]$Signing = "$Lab/artifacts/install/signing",
  [string]$Rig = "$PSScriptRoot/../../tests/sandbox")
$ErrorActionPreference = 'Stop'; $Zip = (Resolve-Path -LiteralPath $Zip).Path
if ((Split-Path $Zip -Leaf) -notmatch '^winmakase-\d+\.\d+\.\d+(-[0-9a-f]{7})?\.zip$') { throw "$Zip is not a kit, and only a kit is signed" }
. "$Rig/host/kit-zip.ps1"; $set = Lay-Kit $Zip $Lab; $signed = "$Lab/artifacts/install/guest/inno/signed"; [void][IO.Directory]::CreateDirectory($signed)
function Turn {
  $said = pwsh -NoProfile -File "$Rig/run.ps1" -Trunk -Place $Place -Set $set -Scenario make-setup -As install -TimeoutMinutes 10 -WaitMinutes 600 2>&1 | ForEach-Object { Write-Host $_; "$_" }
  $out = [regex]::Match($said -join "`n", 'PASS make-setup .*results in (\S+)').Groups[1].Value; if (-not $out) { throw 'the test machine made nothing, see above' }; $out
}
function Sign([string]$File) { & "$PSScriptRoot/sign.ps1" -Files $File -Signing $Signing }
$out = Turn; $asks = Get-Item "$out/*.e32" -ErrorAction SilentlyContinue | Select-Object -First 1
if ($asks) { # A test machine gets what the list names, by its sum, and nothing else.
  Sign $asks.FullName; Copy-Item $asks.FullName $signed -Force
  throw "Inno's uninstaller is signed now. Commit this line in tests/install/given.txt, in the place of the one before it, and run this again:`ninno/signed/$($asks.Name) $((Get-FileHash $asks.FullName).Hash.ToLowerInvariant())"
}
$made = Get-Item "$out/winmakase-*-setup.exe" -ErrorAction SilentlyContinue | Select-Object -First 1; if (-not $made) { throw "there is no installer in $out" }
$to = $Zip -replace '\.zip$', '-setup.exe'; Copy-Item $made.FullName $to -Force; Sign $to
"$to, $([int]((Get-Item $to).Length / 1MB)) MB, SHA-256 $((Get-FileHash $to).Hash.ToLowerInvariant())"
