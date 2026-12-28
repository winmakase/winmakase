#Requires -Version 7
# Check either a kit's rust-crates.txt or what the packer would put in it.
param([string]$File)
$ErrorActionPreference = 'Stop'
$manifest = "$PSScriptRoot/../../Cargo.toml"
$text = if ($File) { [IO.File]::ReadAllText($File) } else {
  (& "$PSScriptRoot/../../installer/v2/crate-licences.ps1" -Manifest $manifest) -join "`n"
}

# Ask cargo tree independently. A normal edge can also lead to a proc macro.
$tree = cargo tree --manifest-path $manifest --locked --offline --target x86_64-pc-windows-msvc --edges normal --prefix none -p winmakase-session -p winmakase-hypr -p winmakase-omarchy
if ($LASTEXITCODE) { throw 'cargo tree failed' }
$expected = @(foreach ($line in $tree) {
  # Local workspace packages have their source path in parentheses.
  if ($line -match '^([\w-]+) v(\S+)(?: \(proc-macro\))?(?: \(\*\))?$') { "$($Matches[1]) $($Matches[2])" }
}) | Sort-Object -Unique
if (!$expected) { throw 'No external crates found' }

$entries = @{}
foreach ($section in $text -split '(?m)^={100}\r?\n') {
  if (!$section.Trim()) { continue }
  $header, $body = $section -split '\r?\n', 2
  $entries.Add(($header -split ',')[0], $body)
}
foreach ($crate in $expected) {
  if (!$entries.ContainsKey($crate)) { throw "Missing entry for $crate" }
  if ($entries[$crate] -notmatch 'Permission is hereby granted|Permission to use, copy|Redistribution and use|Apache License\s+Version 2\.0|Permission is granted|Permission to use this software') {
    throw "Missing licence text for $crate"
  }
}
"Licence texts for $($expected.Count) shipped crates"
