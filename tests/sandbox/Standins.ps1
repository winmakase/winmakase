#Requires -Version 7
<#
.SYNOPSIS
Which of the modules in -Folder this build of the shell doesn't have itself. Only those need the stand-in: Qt takes the one
in QML_IMPORT_PATH first, so a stand-in beside a real module hides it. Returns names such as Quickshell.Networking.
It reads the files and starts nothing: a program of ours that fails to start can put a dialog on the desktop.
#>
param([Parameter(Mandatory)][string]$Quickshell, [Parameter(Mandatory)][string]$Folder)
$ErrorActionPreference = 'Stop'; $Folder = (Resolve-Path $Folder).Path
$names = @(Get-ChildItem $Folder -Recurse -Filter qmldir | ForEach-Object { [IO.Path]::GetRelativePath($Folder, $_.DirectoryName).Replace('\', '.') } | Sort-Object); if (-not $names) { return }
# A module built into the program leaves its name there as a string of its own, where it registers its types, and usually its
# qmldir as well. One that comes as files has a qmldir under qml.
$text = [Text.Encoding]::Latin1.GetString([IO.File]::ReadAllBytes($Quickshell)); $zero = [string][char]0
$qml = "$(Split-Path $Quickshell)/qml"; $files = @(if (Test-Path $qml) { Get-ChildItem $qml -Recurse -Filter qmldir | Select-String '^\s*module\s+(\S+)' | ForEach-Object { $_.Matches[0].Groups[1].Value } })
$has = { param($Name) $text.Contains("$zero$Name$zero", 'Ordinal') -or $text.Contains("module $Name`n", 'Ordinal') -or $Name -in $files }
# Every build has this one. Not finding it means that this way of looking no longer works.
if (-not (& $has 'Quickshell.Io')) { throw "Can't tell from $Quickshell which modules it has" }
$names | Where-Object { -not (& $has $_) }
