#Requires -Version 7
<#
.SYNOPSIS
Builds Omarchy's client for the internet speed test, v0.2.4, commit d1115fc1440b, from its unchanged source, and prints the sum that pack.ps1 asks for.
.DESCRIPTION
Beside the source goes one file, speedtest.rc made into an object, which says whose program it is. Go links it. The same Go and the same .rc make the same
program in any folder. Nothing is fetched, and the program is not started. It is not signed: it isn't ours.
#>
param([Parameter(Mandatory)][string]$Source, [Parameter(Mandatory)][string]$To, [Parameter(Mandatory)][string]$Go)
$ErrorActionPreference = 'Stop'; $Source, $Go = @($Source, $Go | ForEach-Object { (Resolve-Path -LiteralPath $_).Path })
$work = [IO.Directory]::CreateDirectory((Join-Path ([IO.Path]::GetTempPath()) "speedtest-$([guid]::NewGuid().ToString('N'))")).FullName; $object = "$work/source/version_windows_amd64.syso"
$rc = Get-Item "${env:ProgramFiles(x86)}/Windows Kits/10/bin/*/x64/rc.exe" | Sort-Object { [version]$_.Directory.Parent.Name } | Select-Object -Last 1
$cvtres = @(& "${env:ProgramFiles(x86)}/Microsoft Visual Studio/Installer/vswhere.exe" -latest -products * -find 'VC/Tools/MSVC/**/Hostx64/x64/cvtres.exe')[-1]
if (-not $rc -or -not $cvtres) { throw 'no rc.exe or no cvtres.exe: the Windows SDK has the one, Visual Studio or its build tools the other' }
try {
  Copy-Item -LiteralPath $Source "$work/source" -Recurse
  & $rc.FullName /nologo /fo "$work/speedtest.res" "$PSScriptRoot/speedtest.rc"; if ($LASTEXITCODE) { throw 'rc made nothing of speedtest.rc' }
  & $cvtres /nologo /machine:x64 "/out:$object" "$work/speedtest.res"; if ($LASTEXITCODE) { throw 'cvtres made no object' }
  # cvtres writes its own version among the names, as a number that belongs to no section, and Go's linker stops at such a one ("sectnum < 0"). Nothing asks for it, so it is emptied: a name of 8 bytes, 4 of value, 2 of section.
  # It writes the time and a note with this PC's folders as well. Neither gets into the program, but Go makes its mark of the program out of every byte it was built from.
  $b = [IO.File]::ReadAllBytes($object); [Array]::Clear($b, 4, 4)
  for ($i = 0; $i -lt [BitConverter]::ToInt16($b, 2); $i++) { $at = 20 + 40 * $i; if ([Text.Encoding]::ASCII.GetString($b, $at, 6) -eq '.debug') { [Array]::Clear($b, [BitConverter]::ToInt32($b, $at + 20), [BitConverter]::ToInt32($b, $at + 16)) } }
  $first = [BitConverter]::ToInt32($b, 8); $count = [BitConverter]::ToInt32($b, 12)
  for ($i = 0; $i -lt $count; $i += 1 + $b[$first + 18 * $i + 17]) { $at = $first + 18 * $i; if ([BitConverter]::ToInt16($b, $at + 12) -eq -1) { [Array]::Clear($b, $at + 8, 6) } }
  [IO.File]::WriteAllBytes($object, $b)
  $env:CGO_ENABLED = '0'; $env:GOENV = 'off'; $env:GOPROXY = 'off'; $env:GOTOOLCHAIN = 'local'; $env:GOFLAGS = ''; [void][IO.Directory]::CreateDirectory($To)
  # Without -buildvcs=false, Go writes the commit of whatever repository lies around the folder into the program, as if it were the client's own.
  & $Go -C "$work/source" build -trimpath -buildvcs=false -ldflags '-s -w -X main.version=0.2.4' -o "$work/omarchy-speedtest.exe" .; if ($LASTEXITCODE) { throw 'Go built nothing' }
  Copy-Item "$work/omarchy-speedtest.exe" $To -Force; (Get-FileHash "$To/omarchy-speedtest.exe").Hash
} finally { Remove-Item -LiteralPath $work -Recurse -Force }
