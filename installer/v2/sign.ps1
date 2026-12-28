#Requires -Version 7
<#
.SYNOPSIS
Signs our programs through Microsoft's Artifact Signing, and refuses any that is not signed as it should be.
.DESCRIPTION
No key lies here and none is asked for. signtool takes each file's sum, Microsoft signs that, and the Azure CLI says who is asking:
somebody who has signed in with az login and holds the signer's role. The certificate is a new one every few days, so none is pinned.
What keeps a signature good after that is the time in it, from Microsoft's own time server.

The folder Signing has what belongs to this PC and to whoever signs, and no secret: the client's package as nuget.org gives it out,
metadata.json with the account, and subject.txt with the name that has to stand in every signature.
.EXAMPLE
pwsh -File installer/v2/sign.ps1 -Files a.exe,b.exe -Signing D:/somewhere
.EXAMPLE
pwsh -File installer/v2/sign.ps1 -Files a.exe,b.exe -Signing D:/somewhere -Check
#>
param(
  [Parameter(Mandatory)][string[]]$Files,
  [Parameter(Mandatory)][string]$Signing,
  [switch]$Check # signs nothing and only looks
)
$ErrorActionPreference = 'Stop'; $subject = [IO.File]::ReadAllText("$Signing/subject.txt").Trim(); $Files = @($Files | ForEach-Object { $_ -split ',' } | ForEach-Object { (Resolve-Path -LiteralPath $_).Path })
$signtool = "${env:ProgramFiles(x86)}/Windows Kits/10/bin/10.0.26100.0/x64/signtool.exe"; $by = Get-AuthenticodeSignature -LiteralPath $signtool
if ($by.Status -ne 'Valid' -or $by.SignerCertificate.Subject -notmatch '^CN=Microsoft Corporation,') { throw "$signtool is not Microsoft's" }

if (-not $Check) {
  # The same sum as nuget.org's own list has for 1.0.151. What signtool loads comes out of that very file, each time.
  $package = "$Signing/client-1.0.151/microsoft.artifactsigning.client.1.0.151.nupkg"
  if ((Get-FileHash -LiteralPath $package).Hash -ne '35375A4BC4E1102DA729FC3D8D9925F774C3BAAE6B8B7FF6398D948CA9AB0D8A') { throw "$package is not the client that was looked at" }
  # The client looks for az on the PATH, and a terminal from before its installation doesn't have it there.
  $az = "$env:ProgramFiles/Microsoft SDKs/Azure/CLI2/wbin"; if (-not (Test-Path "$az/az.cmd")) { throw 'the Azure CLI is not on this PC' }
  $client = "$([IO.Path]::GetTempPath())winmakase-sign-$PID"; $path = $env:PATH
  try {
    [IO.Compression.ZipFile]::ExtractToDirectory($package, $client); $env:PATH = "$az;$path"
    $said = & $signtool sign /v /debug /fd SHA256 /tr http://timestamp.acs.microsoft.com /td SHA256 /dlib "$client/bin/x64/Azure.CodeSigning.Dlib.dll" /dmdf "$Signing/metadata.json" @Files 2>&1 | Out-String
    if ($LASTEXITCODE) { throw "signing failed ($LASTEXITCODE). Whoever signs has to be signed in, by az login: $said" }
  } finally { $env:PATH = $path; if (Test-Path $client) { [IO.Directory]::Delete($client, $true) } }
}

$wrong = foreach ($f in $Files) {
  # /tw makes a signature without a time a fault. Without one it would be good for three days.
  $said = & $signtool verify /v /pa /tw $f 2>&1 | Out-String; $code = $LASTEXITCODE; $s = Get-AuthenticodeSignature -LiteralPath $f
  $why = @(if ($code) { "signtool says $code" }; if ($s.Status -ne 'Valid') { "Windows says $($s.Status)" } else { if ($s.SignerCertificate.Subject -cne $subject) { "it is signed by $($s.SignerCertificate.Subject)" }; if (-not $s.TimeStamperCertificate) { 'there is no time in it' } })
  if ($why) { "$($f): $($why -join ', ')`n$($said.Trim())" }
}
if ($wrong) { throw "not signed as they should be, $(@($wrong).Count) of $($Files.Count):`n$($wrong -join "`n")" }
"$($Files.Count) programs are signed by $($subject -replace ',.*$'), each with the time"
