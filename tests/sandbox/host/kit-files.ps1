# What a line of LAB/box/gate.txt can ask of a kit's files, without a lane and in seconds. Each looks at every program there is, so a new one is covered by itself, and only what is named is left out.
#   tiler: no program has ReadProcessMemory, except git/usr/bin/msys-2.0.dll
#     Asks nobody for it: the name of such a call lies in the file, as an import or as a word that it looks up.
#   install: no file has a path of the PC it was built on
#     Its user's folder and the one that all our source lies in (Own-Paths), in any file there is, whichever way its slashes lean and also in the two-byte letters of Windows.
#   install: every program says who made it, except git
#     Truly: a program that installer/v2/parts.txt gives to somebody ("cmds/x.exe by <maker>, <product>", in its last column) names him and his product word for word, and every other one names us.
#     The maker, the product, what it is, its version and its first name, as Windows shows them and as Defender reads them, and that it asks for no more rights than whoever starts it has.
# Gives nothing for a line of another kind. Otherwise its owner and name, what is wrong by file, and what it looked at.
function Own-Paths([string]$Repo) { $git = git -C $Repo rev-parse --path-format=absolute --git-common-dir; if ($LASTEXITCODE -or -not $git) { throw "$Repo is in no repository" }; "Users\$env:USERNAME"; (Split-Path (Split-Path $git)).Replace('\', '/') }
function Judge-Files([string]$Line, [string]$Kit, [string]$Parts = "$PSScriptRoot/../../../installer/v2/parts.txt", [string[]]$Paths) {
  if ($Line -notmatch '^([\w-]+):\s*(no program has ([\w, ]+?)|no file has a path of the PC it was built on|every program says who made it)(?:,? except (.+))?$') { return }
  $owner, $name = $Matches[1, 2]; $calls = @("$($Matches[3])" -split '[, ]+' | Where-Object { $_ }); $but = @("$($Matches[4])" -split '[, ]+' | Where-Object { $_ })
  $words = @(if ($name -like 'no file has*') { if (-not $Paths) { throw 'say with -Paths which folders of this PC no file may name' }; $Paths })
  $root = (Resolve-Path -LiteralPath $Kit).Path.TrimEnd('\'); $all = @(foreach ($k in $(if ($words) { '*' } elseif ($calls) { '*.exe', '*.dll' } else { '*.exe' })) { [IO.Directory]::GetFiles($root, $k, 'AllDirectories') })
  $of = @{}; if (Test-Path $Parts) { foreach ($l in [IO.File]::ReadAllLines($Parts)) { $c = @($l -split '\|'); if (-not $l.StartsWith('#') -and $c.Count -gt 7) { foreach ($x in $c[7] -split ';') { if ($x -match '^\s*(\S+\.exe) by (.+), ([^,]+?)\s*$') { $of[$Matches[1]] = $Matches[2, 3] } } } } }
  $wrong = @()
  if ($name -eq 'every program says who made it') {
    $stamp = if ([IO.File]::Exists("$root/version.txt")) { [IO.File]::ReadAllText("$root/version.txt").Trim() }
    if ($stamp -cmatch '^((\d+\.\d+\.\d+)(?:-dogfood)?) ([0-9a-f]{12})$') {
      $kitVersion = $Matches[1]
      $fileVersion = "$($Matches[2]).0"
      $rustVersion = "$kitVersion+$($Matches[3])"
    } else {
      $kitVersion = $fileVersion = $rustVersion = $null
      $wrong += 'version.txt: missing or invalid kit version and commit'
    }
  }
  $looked = @(); $wrong += @(foreach ($f in $all) {
    $n = $f.Substring($root.Length + 1).Replace('\', '/'); if (@($but | Where-Object { $n -eq $_ -or $n.StartsWith("$_/", 'OrdinalIgnoreCase') })) { continue }; $looked += $n; $in = [Text.Encoding]::Latin1.GetString([IO.File]::ReadAllBytes($f))
    if ($calls) { $has = @($calls | Where-Object { $in.Contains($_) -or $in.Contains(($_.ToCharArray() -join "`0")) }); if ($has) { "$n has $($has -join ' and ')" }; continue }
    if ($words) { $flat = $in.Replace("`0", ''); $has = @(foreach ($w in $words) { $like = ($w -split '[\\/]+' | ForEach-Object { [regex]::Escape($_) }) -join '[\\/]+'; if ($flat -match $like <# PowerShell shows Defender each word given to a method, and here that is the whole file: 45 s a kit, and by this operator a few #>) { "$w $([regex]::Matches($flat, $like, 'IgnoreCase').Count) times" } }); if ($has) { "$n has $($has -join ' and ')" }; continue }
    $v = [Diagnostics.FileVersionInfo]::GetVersionInfo($f); $lacks = @(
      $maker, $product = if ($of[$n]) { $of[$n] } else { 'Winmakase', 'Winmakase' }; $by = $of[$n] ? 'and by the list of parts' : 'and it should be'
      if ($v.CompanyName -cne $maker) { "its maker is '$($v.CompanyName)' $by '$maker'$($of[$n] ? '' : ', as no part in the list names this program')" }; if ($v.ProductName -cne $product) { "its product is '$($v.ProductName)' $by '$product'" }; if (-not "$($v.FileDescription)".Trim()) { 'it does not say what it is' }
      # QuickShell has its own fork version. Our C# font helper carries the kit version without the Rust build ID.
      $fromKit = $kitVersion -and -not $of[$n] -and $n -notin 'qs/bin/qs.exe', 'qs/bin/quickshell.exe' -and $v.CompanyName -ceq 'Winmakase'
      $expected = if ($n -eq 'tools/fc-match.exe') { $kitVersion } else { $rustVersion }
      if ($v.FileVersion -notmatch '^\d+(\.\d+){2,3}$' -or $v.FileVersion -match '^0(\.0)*$' -or ($fromKit -and $v.FileVersion -cne $fileVersion)) { "its version is '$($v.FileVersion)'" }
      if ($fromKit) {
        if ($v.ProductVersion -cne $expected) { "its product's version is '$($v.ProductVersion)', expected '$expected'" }
      } elseif ($v.ProductVersion -notmatch '^\d+\.\d+\.\d+(\+[0-9a-f]{12}| \([0-9a-f]{40}\))?$') { "its product's version is '$($v.ProductVersion)'" }
      if (-not "$($v.OriginalFilename)".Trim()) { 'it has no first name' }; if ($in -notmatch 'requestedExecutionLevel\s+[^>]*level\s*=\s*["'']asInvoker["'']') { 'it does not ask for the rights of whoever starts it' })
    if ($lacks) { "${n}: $($lacks -join ', ')" }
  })
  @{ owner = $owner; name = $name; wrong = $wrong; looked = $looked; why = "by the files: all $($looked.Count) $(if ($words) { 'files' } elseif ($calls) { 'programs and libraries' } else { 'programs' }) of the kit$(if ($but) { ", not counting $($but -join ', ')" })" }
}
