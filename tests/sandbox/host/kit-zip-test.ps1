#Requires -Version 7
# What of a kit's zip a set has, on a small zip that is made here.  pwsh -File tests/sandbox/host/kit-zip-test.ps1
$ErrorActionPreference = 'Stop'; . "$PSScriptRoot/kit-zip.ps1"; $lab = "$([IO.Path]::GetTempPath())kit-zip-$PID"; $in = "$lab/in"; $bad = 0; $n = 0; Add-Type -AssemblyName System.IO.Compression.FileSystem
function Is([string]$What, [string]$Got, [string]$Want) { $script:n++; if ($Got -cne $Want) { $script:bad++; "RED   $($What): '$Got', and it should be '$Want'" } }
foreach ($f in 'qs/bin/quickshell.exe', 'omarchy/a', 'hypr/winmakase-hypr.exe', 'cmds/winmakase-omarchy.exe', 'cmds/names.txt', 'cmds/speed.exe') { $null = [IO.Directory]::CreateDirectory((Split-Path "$in/$f")); [IO.File]::WriteAllText("$in/$f", $(if ($f -like '*names.txt') { "omarchy`nomarchy-menu" } else { $f })) }
[IO.File]::WriteAllLines("$in/files.sha256", [string[]]@(Get-ChildItem $in -Recurse -File | ForEach-Object { "$((Get-FileHash $_.FullName).Hash)  $([IO.Path]::GetRelativePath((Resolve-Path $in).Path, $_.FullName).Replace('\', '/'))" }))
foreach ($d in 'rig/build', 'rig/omarchy-root') { $null = [IO.Directory]::CreateDirectory("$lab/artifacts/$d") }; $zip = "$lab/winmakase-1.zip"; [IO.Compression.ZipFile]::CreateFromDirectory($in, $zip); $links = 'port/qs', 'omarchy', 'rig/build', 'rig/omarchy-root'
$text = { param($Of) if (Test-Path "$at/$Of") { [IO.File]::ReadAllText("$at/$Of") } else { 'not there' } }; $names = { param($Of) @(Get-ChildItem "$at/$Of" -File | ForEach-Object Name | Sort-Object) -join ' ' }
try {
  $set = Lay-Kit $zip $lab 6>$null; $at = "$lab/artifacts/rig/sets/$set/artifacts"
  Is 'the commands under their names, and each other program beside them' (& $names 'cmds') 'COMMIT.txt omarchy-menu.exe omarchy.exe speed.exe winmakase-omarchy.exe'; Is 'a command is ours by any name' (& $text 'cmds/omarchy-menu.exe') 'cmds/winmakase-omarchy.exe'; Is 'the other one is itself' (& $text 'cmds/speed.exe') 'cmds/speed.exe'
  Is 'a kit without a signed installer' (& $names 'zip-next') 'winmakase-1.zip'
  # What came to the set after it was laid out: the installer, made out of this very set, and a program that an older rig had left out.
  [IO.File]::WriteAllText("$lab/winmakase-1-setup.exe", 'one'); [IO.File]::Delete("$at/cmds/speed.exe"); $null = Lay-Kit $zip $lab; Is 'the installer that came later' (& $names 'zip-next') 'winmakase-1-setup.exe winmakase-1.zip'; Is 'the program that was left out' (& $names 'cmds') 'COMMIT.txt omarchy-menu.exe omarchy.exe speed.exe winmakase-omarchy.exe'
  [IO.File]::WriteAllText("$lab/winmakase-1-setup.exe", 'two'); $null = Lay-Kit $zip $lab; Is 'the installer made once more' (& $text 'zip-next/winmakase-1-setup.exe') 'two'
} finally { foreach ($l in $links) { if (Test-Path "$at/$l") { [IO.Directory]::Delete("$at/$l", $false) } }; foreach ($f in [IO.Directory]::GetFiles($lab, '*', 'AllDirectories')) { [IO.File]::Delete($f) }; foreach ($d in [IO.Directory]::GetDirectories($lab, '*', 'AllDirectories') | Sort-Object Length -Descending) { [IO.Directory]::Delete($d) }; [IO.Directory]::Delete($lab) }
if ($bad) { "$bad not so"; exit 1 }; "what a set has of a kit's zip: $n cases as they should be"
