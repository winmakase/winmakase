# Lays a kit's zip out as a set of the rig, so that every scenario judges the files that somebody gets who installs it: the shell, Omarchy, the commands under all their names,
# and Noren. Gives back the set's name, which has the zip's sum in it, so one zip is laid out once. The parts are links into what was unpacked.
# The signed installer is made out of the finished zip in a turn of this very set, so it comes later: it is laid beside the zip whenever it is there. So is each other program in cmds, such as the
# speed test's: until 26 December a set had the commands alone, and the test for it found no program (cmds-speed-1225-235255).
function Lay-Kit([string]$Zip, [string]$Lab) {
  $sum = (Get-FileHash $Zip).Hash; $set = "kit-$($sum.Substring(0, 16).ToLower())"; $dir = "$Lab/artifacts/rig/sets/$set"; $a = "$dir/artifacts"; $setup = $Zip -replace '\.zip$', '-setup.exe'
  $beside = { if ($setup -ne $Zip -and (Test-Path $setup)) { $to = "$a/zip-next/$(Split-Path $setup -Leaf)"; if (-not (Test-Path $to) -or (Get-FileHash $to).Hash -ne (Get-FileHash $setup).Hash) { Copy-Item $setup $to -Force } }
    foreach ($f in Get-Item "$dir/zip/cmds/*.exe") { if (-not (Test-Path "$a/cmds/$($f.Name)")) { New-Item -ItemType HardLink -Path "$a/cmds/$($f.Name)" -Target $f.FullName | Out-Null } } }; if (Test-Path "$dir/.complete") { & $beside; return $set }
  $z = "$dir/zip"; Add-Type -AssemblyName System.IO.Compression.FileSystem; New-Item -ItemType Directory -Force $z, "$a/port", "$a/rig" | Out-Null
  [IO.Compression.ZipFile]::ExtractToDirectory((Resolve-Path $Zip).Path, (Resolve-Path $z).Path, $true)
  $n = 0; foreach ($l in [IO.File]::ReadAllLines("$z/files.sha256")) { if (-not $l) { continue }; $h, $f = $l -split '\s+', 2; $n++; if ([Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([IO.File]::ReadAllBytes("$z/$f"))) -ne $h) { throw "$f is not what the kit's own list says" } }
  $link = { param($At, $To) if (-not (Test-Path "$a/$At")) { New-Item -ItemType Junction -Path "$a/$At" -Target (Resolve-Path $To).Path | Out-Null } }
  & $link 'port/qs' "$z/qs"; & $link 'omarchy' "$z/omarchy"; & $link 'rig/build' "$Lab/artifacts/rig/build"; & $link 'rig/omarchy-root' "$Lab/artifacts/rig/omarchy-root"
  # Noren with its record beside it, which the tiler's scenarios hold it against, and the zip itself, which the installer's install.
  New-Item -ItemType Directory -Force "$a/noren", "$a/zip-next" | Out-Null; foreach ($f in Get-ChildItem "$z/hypr" -File) { if (-not (Test-Path "$a/noren/$($f.Name)")) { New-Item -ItemType HardLink -Path "$a/noren/$($f.Name)" -Target $f.FullName | Out-Null } }
  [IO.File]::WriteAllText("$a/noren/COMMIT.txt", "$([IO.Path]::GetFileNameWithoutExtension($Zip)), the kit's zip. SHA-256: winmakase-hypr.exe $((Get-FileHash "$z/hypr/winmakase-hypr.exe").Hash)`n")
  $own = "$a/zip-next/$(Split-Path $Zip -Leaf)"; if (-not (Test-Path $own)) { Copy-Item $Zip $own }
  # The commands are one program under many names, and the installer makes those from this list too.
  New-Item -ItemType Directory -Force "$a/cmds" | Out-Null; $exe = (Resolve-Path "$z/cmds/winmakase-omarchy.exe").Path
  foreach ($name in @('winmakase-omarchy') + @([IO.File]::ReadAllLines("$z/cmds/names.txt") | Where-Object { $_.Trim() })) { $to = "$a/cmds/$($name.Trim()).exe"; if (-not (Test-Path $to)) { New-Item -ItemType HardLink -Path $to -Target $exe | Out-Null } }; & $beside
  [IO.File]::WriteAllText("$a/cmds/COMMIT.txt", "$([IO.Path]::GetFileNameWithoutExtension($Zip)), the kit's zip`n"); [IO.File]::WriteAllText("$a/ZIP.txt", "$sum $(Split-Path $Zip -Leaf)`n")
  Write-Host "laid out $(Split-Path $Zip -Leaf) as $set, $n files as its own list has them"; [IO.File]::WriteAllText("$dir/.complete", $sum); $set
}
