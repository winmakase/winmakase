<#
.SYNOPSIS
Makes the one-button installer out of a folder that pack.ps1 made. Inno Setup is installed only where Windows goes back to how it was afterwards: in the
Windows Sandbox, and in the test rig's own machine, which it knows by the name and the folder that the rig gives it.
.DESCRIPTION
A signed one takes two rounds, because the certificate isn't in the Sandbox. With -Signed and an empty folder, the first round ends
with "SIGN <file>": Inno's uninstaller, unsigned. Take that file out, sign it, put it back in that folder under the same name, and
run this again. The installer that comes out is signed last.
.EXAMPLE
inno.ps1 -Inno C:\t\inno\innosetup-6.7.4.exe -From C:\pack\winmakase-0.2.0 -To C:\made
#>
param([Parameter(Mandatory)][string]$Inno, [Parameter(Mandatory)][string]$From, [Parameter(Mandatory)][string]$To, [string]$Signed,
  [string]$Script = "$PSScriptRoot\winmakase.iss") # another one, to try something out
$ErrorActionPreference = 'Stop'
$rig = $env:COMPUTERNAME -eq 'RIG' -and (Test-Path 'C:\Users\WDAGUtilityAccount\Desktop\kit\rig\rig.ps1')
if ($env:USERNAME -ne 'WDAGUtilityAccount' -and -not $rig) { throw 'only in the Windows Sandbox and in the rig''s own machine' }
# innosetup-6.7.4.exe, from github.com/jrsoftware/issrc, release is-6_7_4.
$pinned = 'A549929319F9120716677C685535CA4671E4B937B5FDC87E2585F32D8EB30E8C'; $hash = (Get-FileHash -LiteralPath $Inno).Hash
if ($hash -ne $pinned) { throw "$Inno is not Inno Setup 6.7.4: its hash is $hash" }
$version = ((Get-Content -LiteralPath "$From\version.txt" -TotalCount 1) -split ' ')[0]; $tool = 'C:\inno'
if (-not (Test-Path "$tool\ISCC.exe")) { $p = Start-Process $Inno "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CURRENTUSER /DIR=$tool /NOICONS" -PassThru -Wait; if ($p.ExitCode) { throw "Inno Setup did not install ($($p.ExitCode))" } }
New-Item -ItemType Directory -Force $To | Out-Null
$fileVersion = ($version -split '-', 2)[0]
$with = @("/DVersion=$version", "/DNumericVersion=$fileVersion", "/DAssets=$PSScriptRoot\assets", "/DFrom=$From", "/DTo=$To"); if ($Signed) { New-Item -ItemType Directory -Force $Signed | Out-Null; $with += "/DSigned=$Signed" }
$ErrorActionPreference = 'Continue'; $said = & "$tool\ISCC.exe" /Qp $with $Script 2>&1 | Out-String; $code = $LASTEXITCODE
$ask = if ($code -and $Signed) { Get-ChildItem $Signed -Filter *.e32 | Where-Object { (Get-AuthenticodeSignature -LiteralPath $_.FullName).Status -eq 'NotSigned' } | Select-Object -First 1 }
if ($ask) { "SIGN $($ask.FullName)"; return }
if ($code) { throw "it did not compile ($code): $said" }
"$To\winmakase-$version-setup.exe"
