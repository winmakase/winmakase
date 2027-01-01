# The line that installs Winmakase: irm https://winmakase.org/install.ps1 | iex
#
# It offers to install or upgrade Git for Windows if needed, fetches the installer of the newest release,
# checks that Windows finds its signature valid and that it is the developer's, and opens it. What is
# set up, and how, you choose in the installer's own window.

# In one block: of half a script, from a connection that broke, nothing runs.
& {
  Set-StrictMode -Off
  $ErrorActionPreference = 'Stop'
  $ProgressPreference = 'SilentlyContinue' # Windows PowerShell draws its bar so often that a download takes many times as long.
  $newest = 'https://api.github.com/repos/winmakase/winmakase/releases/latest'
  $signer = 'Christopher Hynes'
  function Stop-Here([string]$Why, [string]$Type) {
    Write-Host "Winmakase was not installed. $Why" -ForegroundColor Yellow
    if ($Type) { Write-Host "In a terminal, type:`n`n    $Type`n`nThen run this line again in a new terminal." }
  }

  # The installer looks closer. Asked here, nobody downloads it for nothing.
  function Git-Versions {
    'HKCU:', 'HKLM:' | ForEach-Object { (Get-ItemProperty "$_\SOFTWARE\GitForWindows" -ErrorAction SilentlyContinue).CurrentVersion } | Where-Object { $_ }
    if (Get-Command git.exe -ErrorAction SilentlyContinue) { "$(git.exe --version)" -replace '^git version ' }
  }
  function Has-Git([string[]]$Versions) {
    foreach ($v in $Versions) {
      if ($v -match '^(\d+)\.(\d+)' -and [version]$Matches[0] -ge [version]'2.42') { return $true }
    }
    return $false
  }
  $git = @(Git-Versions)
  if (-not (Has-Git $git)) {
    if ($git) {
      $action = 'upgrade'
      $why = "It needs Git for Windows 2.42 or newer, and this PC has $($git[0])."
      $question = 'Winmakase needs Git for Windows 2.42 or newer. Upgrade it now with winget? [Y/n]'
    } else {
      $action = 'install'
      $why = 'It needs Git for Windows 2.42 or newer, and this PC has none.'
      $question = 'Winmakase needs Git for Windows. Install it now with winget? [Y/n]'
    }
    $manual = "winget $action Git.Git"
    $winget = Get-Command winget.exe -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if (-not $winget) {
      return Stop-Here "$why Install it from https://git-scm.com/ and open a new PowerShell. Run this line again."
    }
    if ([Console]::IsInputRedirected) { return Stop-Here $why $manual }
    try {
      Write-Host "$question " -NoNewline
      $answer = [Console]::ReadLine()
      # Only an actual blank line, y or yes. End of input is not Enter.
      if ($null -eq $answer -or $answer -notmatch '^(y(es)?)?$') { return Stop-Here $why $manual }
      & $winget.Source $action --id Git.Git --exact --source winget
      if ($LASTEXITCODE -ne 0) { return Stop-Here "winget exited with code $LASTEXITCODE." $manual }
    } catch {
      return Stop-Here $_.Exception.Message $manual
    }
    # This terminal still has its old PATH. Git's installer also records the version in the registry.
    if (-not (Has-Git @(Git-Versions))) { return Stop-Here 'Git for Windows 2.42 or newer was not found after winget finished.' $manual }
  }

  $folder = Join-Path ([IO.Path]::GetTempPath()) "winmakase-$([guid]::NewGuid().ToString('N'))"
  try {
    $release = Invoke-RestMethod $newest -UseBasicParsing
    $setup = $release.assets | Where-Object { $_.name -match '^winmakase-\d+\.\d+\.\d+-setup\.exe$' } | Select-Object -First 1
    if (-not $setup) { return Stop-Here 'The newest release has no installer.' }
    $file = Join-Path (New-Item -ItemType Directory $folder).FullName $setup.name
    Write-Host "Downloading $($setup.name), $([math]::Round($setup.size / 1MB)) MB."
    Invoke-WebRequest $setup.browser_download_url -OutFile $file -UseBasicParsing

    $signature = Get-AuthenticodeSignature -LiteralPath $file
    $who = if ($signature.SignerCertificate) { $signature.SignerCertificate.GetNameInfo('SimpleName', $false) }
    if ($signature.Status -ne 'Valid') { return Stop-Here "Windows does not find the download's signature valid ($($signature.Status)). It may have been cut short: run this line again." }
    if ($who -cne $signer) { return Stop-Here "The download is signed by $who and not by $signer. It was deleted and not opened." }
    Write-Host "It is signed by $who. The rest is in the installer's window."
    # Wait for Setup alone. The user can start Winmakase from its last page.
    $wizard = Start-Process $file -PassThru
    $wizard.WaitForExit()
    switch ($wizard.ExitCode) {
      0 { }
      2 { Write-Host 'Winmakase setup was cancelled.' -ForegroundColor Yellow }
      5 { Write-Host 'Winmakase setup was cancelled or aborted during installation.' -ForegroundColor Yellow }
      default { Write-Host "Winmakase setup failed (exit code $($wizard.ExitCode))." -ForegroundColor Yellow }
    }
  } catch {
    Stop-Here "$($_.Exception.Message) The installer is also at https://github.com/winmakase/winmakase/releases."
  } finally {
    if (Test-Path $folder) { Remove-Item $folder -Recurse -Force }
  }
}
