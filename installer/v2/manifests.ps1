<#
.SYNOPSIS
Writes the files winget and scoop want for a release, from the finished installer and zip. It sends nothing anywhere.
.EXAMPLE
manifests.ps1 -Setup D:/made/winmakase-0.2.0-setup.exe -Zip D:/made/winmakase-0.2.0.zip -To D:/made/manifests
#>
param([Parameter(Mandatory)][string]$Setup, [Parameter(Mandatory)][string]$Zip, [Parameter(Mandatory)][string]$To, [string]$Repo = 'https://github.com/winmakase/winmakase')
$ErrorActionPreference = 'Stop'
$version = [regex]::Match((Split-Path $Zip -Leaf), '^winmakase-(\d+\.\d+\.\d+)\.zip$').Groups[1].Value
if (-not $version -or (Split-Path $Setup -Leaf) -ne "winmakase-$version-setup.exe") { throw 'the installer and the zip have to be of one version, with the names they were made with' }
# The name at winget has one home, the program: winmakase update says it.
$Id = [regex]::Match([IO.File]::ReadAllText("$PSScriptRoot/../../crates/winmakase-session/src/command.rs"), 'const WINGET: &str = "([^"]+)";').Groups[1].Value; if (-not $Id) { throw 'command.rs has no WINGET' }
$from = "$Repo/releases/download/v$version"; $what = 'Omarchy''s own desktop on Windows 11: its shell, themes and keys, with a tiling window manager. For one user, without administrator rights.'
[void][IO.Directory]::CreateDirectory("$To/winget"); [void][IO.Directory]::CreateDirectory("$To/scoop")
$head = "PackageIdentifier: $Id", "PackageVersion: $version"; $foot = 'ManifestVersion: 1.28.0'
[IO.File]::WriteAllLines("$To/winget/$Id.yaml", [string[]]($head + 'DefaultLocale: en-US' + 'ManifestType: version' + $foot))
[IO.File]::WriteAllLines("$To/winget/$Id.locale.en-US.yaml", [string[]]($head + 'PackageLocale: en-US' + 'Publisher: Winmakase' + 'PackageName: Winmakase' + "PackageUrl: $Repo" + 'License: MIT, with parts under LGPL-3.0, GPL-3.0 and others' + "LicenseUrl: $Repo/blob/v$version/LICENSE" + "ShortDescription: $($what.Replace(': ', ', '))" + "PrivacyUrl: $Repo/blob/v$version/docs/PRIVACY.md" + 'InstallationNotes: Omarchy''s clipboard history and the weather in its bar are on, and the first start says what each does. To leave them off, install with --custom "/MERGETASKS=!clipboard,!weather", or say winmakase clipboard off and winmakase weather off.' + 'ManifestType: defaultLocale' + $foot))
# The product code is Inno's name for it in Windows' list of apps: AppId in winmakase.iss.
$code = [regex]::Match([IO.File]::ReadAllText("$PSScriptRoot/winmakase.iss"), '#define Id "(\{[0-9A-F-]+\})"').Groups[1].Value; if (-not $code) { throw 'winmakase.iss has no Id' }
[IO.File]::WriteAllLines("$To/winget/$Id.installer.yaml", [string[]]($head + 'MinimumOSVersion: 10.0.22000.0' + 'InstallerType: inno' + 'InstallerSwitches:' + '  Custom: /BY=winget' + 'Scope: user' + 'UpgradeBehavior: install' + "ProductCode: '$($code)_is1'" + 'Installers:' + '- Architecture: x64' + "  InstallerUrl: $from/winmakase-$version-setup.exe" + "  InstallerSha256: $((Get-FileHash $Setup).Hash)" + 'ManifestType: installer' + $foot))
# scoop runs pre_uninstall for an update too. What it does with the PATH and the settings is its own business.
[IO.File]::WriteAllText("$To/scoop/winmakase.json", ([ordered]@{
  version = $version; description = $what; homepage = $Repo; license = 'MIT, LGPL-3.0-only, GPL-3.0-only'
  architecture = @{ '64bit' = [ordered]@{ url = "$from/winmakase-$version.zip"; hash = (Get-FileHash $Zip).Hash.ToLowerInvariant() } }
  bin = @('winmakase.exe', @('winmakase.exe', 'omarchy', 'omarchy')) # the second is one name more, as setup puts it in the PATH for others
  post_install = '& "$dir\winmakase.exe" setup --by scoop --no-path --data "$persist_dir" | Out-Host; if ($LASTEXITCODE) { abort "winmakase setup failed" }'
  pre_uninstall = 'if ($cmd -ne ''update'') { & "$dir\winmakase.exe" remove | Out-Host; if ($LASTEXITCODE) { abort "winmakase remove failed" } }'
} | ConvertTo-Json -Depth 4) + "`n")
"$To"
