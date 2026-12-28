#Requires -Version 7
# The normal dependencies of the three packages built in pack.ps1, including proc macros.
param([Parameter(Mandatory)][string]$Manifest, [string]$LuaText)
$ErrorActionPreference = 'Stop'
$meta = cargo metadata --format-version 1 --locked --offline --filter-platform x86_64-pc-windows-msvc --manifest-path $Manifest | ConvertFrom-Json -AsHashtable
if ($LASTEXITCODE) { throw "cargo doesn't know what is in $Manifest" }
# The build dependency itself isn't shipped. The Lua it compiles is.
if ($LuaText) {
  $lua = @($meta.packages | Where-Object name -eq 'lua-src')
  if ($lua.Count -ne 1) { throw 'Expected one locked lua-src package' }
  $header = Join-Path (Split-Path $lua[0].manifest_path) 'lua-5.4.9/lua.h'
  $notice = [regex]::Match([IO.File]::ReadAllText($header), '(?s)/\*{20,}\s*(\* Copyright \(C\) 1994.+?)\*{20,}/').Groups[1].Value
  if ($notice -notmatch 'Permission is hereby granted') { throw "No licence in $header" }
  [IO.File]::WriteAllText($LuaText, ($notice -replace '(?m)^\* ?', '').Trim() + "`n")
}
$crates = @{}
foreach ($p in $meta.packages) { $crates[$p.id] = $p }
$nodes = @{}
foreach ($n in $meta.resolve.nodes) { $nodes[$n.id] = $n }
$seen = [Collections.Generic.HashSet[string]]::new()
$next = [Collections.Generic.Queue[string]]::new()
foreach ($p in $meta.packages) {
  if (!$p.source -and $p.name -in 'winmakase-session', 'winmakase-hypr', 'winmakase-omarchy') { $next.Enqueue($p.id) }
}
if ($next.Count -ne 3) { throw 'Expected the three packaged Rust projects' }
while ($next.Count) {
  $id = $next.Dequeue()
  if (!$seen.Add($id)) { continue }
  foreach ($d in $nodes[$id].deps) {
    if ($d.dep_kinds.kind -contains $null) { $next.Enqueue($d.pkg) }
  }
}

$shipped = @($seen | ForEach-Object { $crates[$_] } | Where-Object { $_.source } | Sort-Object { $_.name }, { $_.version })
foreach ($p in $shipped) {
  $dir = Split-Path $p.manifest_path
  $all = Get-ChildItem -LiteralPath $dir -File
  $files = @($all | Where-Object Name -Match '^(licen[cs]e|copying|unlicense)')
  $notices = @($all | Where-Object Name -Match '^(notice|copyright)')
  # The published subcrate omits the repository's MIT licence. Only take the root
  # crate's copy when Cargo has both parts of the very same upstream revision.
  if (!$files -and $p.name -eq 'mlua-sys' -and $p.license -eq 'MIT') {
    $sub = Get-Content -Raw -LiteralPath "$dir/.cargo_vcs_info.json" | ConvertFrom-Json
    foreach ($parent in $shipped | Where-Object { $_.name -eq 'mlua' -and $_.repository -eq $p.repository -and $_.license -eq 'MIT' }) {
      $root = Split-Path $parent.manifest_path
      $info = Get-Content -Raw -LiteralPath "$root/.cargo_vcs_info.json" | ConvertFrom-Json
      if ($sub.path_in_vcs -eq 'mlua-sys' -and $info.path_in_vcs -eq '' -and $sub.git.sha1 -and $sub.git.sha1 -eq $info.git.sha1) {
        $files = @(Get-Item -LiteralPath "$root/LICENSE")
        break
      }
    }
  }
  if (!$files) { throw "Missing licence text for $($p.name) $($p.version)" }
  # Keep all texts for combinations such as (MIT OR Apache-2.0) AND ISC.
  $mit = @($files | Where-Object Name -Match 'mit')
  if ($mit -and $p.license -notmatch '\bAND\b') {
    $files = $mit + @($files | Where-Object Name -Match '^copying')
  }
  '=' * 100
  "$($p.name) $($p.version), $($p.license), $($p.repository)"
  $authors = @($p.authors -replace '\s*<[^>]*>', '' | Where-Object { $_ -and $_ -notmatch '@' })
  if ($authors) { "Authors: $($authors -join ', ')" }
  elseif ($p.name -eq 'winnow') { 'The winnow contributors (https://github.com/winnow-rs/winnow/graphs/contributors)' }
  ''
  foreach ($file in $files + $notices) {
    $body = [IO.File]::ReadAllText($file.FullName).Trim()
    if (!$body) { throw "Empty $($file.Name) for $($p.name) $($p.version)" }
    $body
    ''
  }
}
