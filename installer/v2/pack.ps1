#Requires -Version 7
<#
.SYNOPSIS
Puts one version of Winmakase together: a folder with every program in it, and a zip of that folder.
.DESCRIPTION
What is in there and why: docs/plans/v2/install/DESIGN.md. The parts that others build come from the lab's artifacts.
On a fresh checkout run cargo fetch --locked first. The packer runs Cargo offline.

-Sign signs our own programs with sign.ps1, after everything is built and before anything is packed. Other people's stay as their
makers gave them out. What everything was before that is in before-signing.sha256: a signature has its own time in it, so this list
is what somebody can compare with files.sha256 of a build of their own.
Matching the Rust programs also takes the same x64 libcmt.lib (MSVC 14.51.36231, linker 14.51.36256.0).
Two installations of that toolset can differ. For -BuildOnly set VCToolsInstallDir to the tools folder with the SHA-256 below.
A kit, by -Kit, is signed and of one commit. Everything else is a try, and has that in its name.
-BuildOnly leaves our seven programs and two licence texts in To/winmakase-<version>. It prints the SHA-256 of build.txt.
On the signing PC use -FromBuild <that folder> -BuildHash <hash from the build run>. Keep the hash separate from the files.
For a release use -Release on both calls. Only the build runs the release tests. Only the pack checks the other parts and signs.

others.txt names each file that comes from the shell's build and our stand-ins for it. When one of those changes, the list is
changed with it, by hand. parts.txt names every part that somebody else made, with its licence.
-Release makes what goes out, or refuses: every program of ours signed, every licence there, every source we owe in To/sources, which
are Qt's and our own fork's, and the shell of a commit that everybody can see. Programs of others that nobody signed go out only by -OthersUnsigned.
.EXAMPLE
pwsh -File installer/v2/pack.ps1 -To D:/somewhere
#>
param(
  [Parameter(Mandatory)][string]$To,  # the folder and the zip go in here
  [switch]$BuildOnly,
  [ValidateNotNullOrEmpty()][string]$FromBuild,
  [ValidatePattern('^[0-9a-fA-F]{64}\z')][string]$BuildHash,
  [string]$Lab = $(if (-not $BuildOnly) { & "$PSScriptRoot/../../tests/sandbox/host/lab.ps1" }),
  [string]$Git = "$Lab/box/git",      # Git for Windows, for the names of bash's programs
  [string]$Shell = "$Lab/artifacts/port/qs", # the shell's build. Another one is for trying it before it is published
  [string]$ShellRepo = $env:WINMAKASE_QUICKSHELL, # a clone of our fork of the shell, for the exact source of what is in here
  [switch]$Again,                     # there is a package in To already. It goes first, by its own list
  [string]$Signing = "$Lab/artifacts/install/signing", # what sign.ps1 needs
  [switch]$Sign,
  [switch]$Kit,
  [switch]$Release,
  [switch]$OthersUnsigned             # with -Release: the owner has decided that programs of others go out as their makers left them. Signed by us, or not in the package at all, are the other two ways
)
$ErrorActionPreference = 'Stop'; $repo = (Resolve-Path "$PSScriptRoot/../..").Path
$version = [regex]::Match([IO.File]::ReadAllText("$repo/Cargo.toml"), '(?m)^version = "([^"]+)"').Groups[1].Value
# The commit of our own source, as the programs say it (winmakase_profile::bake). It is in the name of every zip but a release's, so that two
# builds of one version can be told apart, and in version.txt, from which winmakase update takes the name of the new one's folder.
$commit = git -C $repo rev-parse --short=12 HEAD; if ($LASTEXITCODE) { throw "$repo has no commit" }; $dirty = if (git -C $repo status --porcelain -- crates Cargo.toml Cargo.lock) { '-dirty' }
if ($BuildOnly -and ($FromBuild -or $Kit -or $Sign)) { throw '-BuildOnly builds from source and never signs' }
if (($BuildOnly -or $FromBuild) -and $Again) { throw 'a separate build needs a fresh destination' }
if ([bool]$FromBuild -ne [bool]$BuildHash) { throw 'supply both -FromBuild and -BuildHash' }
function Get-CleanCommit {
  $id = git -C $repo rev-parse HEAD
  if ($LASTEXITCODE -or $id -cnotmatch '^[0-9a-f]{40}$' -or !$id.StartsWith($commit)) { throw 'cannot identify the source commit' }
  $changes = git -C $repo status --porcelain
  if ($LASTEXITCODE -or $changes) { throw 'a separate build needs a clean checkout' }
  $id
}
if ($BuildOnly -or $FromBuild) { $head = Get-CleanCommit }
if ($FromBuild) {
  $FromBuild = (Resolve-Path -LiteralPath $FromBuild).Path
  $bytes = [IO.File]::ReadAllBytes("$FromBuild/build.txt")
  if ([Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($bytes)) -ne $BuildHash) { throw 'build.txt differs from the hash on the build host' }
}
if (($Release -or $Kit) -and ($dirty -or (git -C $repo status --porcelain -- installer rust-toolchain.toml))) { throw 'neither a release nor a kit: the source has changes that are in no commit' }; $Sign = $Sign -or $Kit -or $Release
$app = "$To/winmakase-$version"; $zip = "$To/winmakase-$(if (-not $Release -and -not $Kit) { "$(if ($Sign) { 'signed-' })try-" })$version$(if (-not $Release) { "-$($commit.Substring(0, 7))$dirty" }).zip"
$list = "$app/files.sha256"
# Every file but the list, with its hash. Also of a package that was left half made, so that Again can take it away.
function Write-List([string]$As = $list) { [string[]]$lines = foreach ($f in Get-ChildItem $app -Recurse -File | Where-Object { [IO.Path]::GetRelativePath($app, $_.FullName) -ne (Split-Path $As -Leaf) } | Sort-Object FullName) { "$((Get-FileHash -LiteralPath $f.FullName).Hash.ToLowerInvariant())  $([IO.Path]::GetRelativePath($app, $f.FullName).Replace('\', '/'))" }; [IO.File]::WriteAllLines($As, $lines ?? @()); $lines.Count }
# Only what is on the list goes. A folder that holds something else can't be deleted this way, and that ends the script.
function Clear-Package {
  if (-not (Test-Path $list)) { throw "$app has no list of what was packed, so it stays as it is" }
  foreach ($l in [IO.File]::ReadAllLines($list)) { $f = "$app/$($l.Substring(66))"; if (Test-Path -LiteralPath $f) { [IO.File]::SetAttributes($f, 'Normal'); [IO.File]::Delete($f) } }; [IO.File]::Delete($list)
  foreach ($d in Get-ChildItem $app -Recurse -Directory -Force | Sort-Object { $_.FullName.Length } -Descending) { [IO.Directory]::Delete($d.FullName) }; [IO.Directory]::Delete($app)
  foreach ($f in Get-ChildItem $To -File | Where-Object Name -match "^winmakase-((signed-)?try-)?$([regex]::Escape($version))(-[0-9a-f]{7}(-dirty)?)?\.zip$") { [IO.File]::Delete($f.FullName) }; foreach ($f in Get-ChildItem "$To/sources" -File -ErrorAction SilentlyContinue | Where-Object Name -match '^quickshell-[0-9a-f]{7}\.zip$') { [IO.File]::Delete($f.FullName) }
}
if ($Again -and (Test-Path $app)) { Clear-Package }
if (Test-Path $app) { throw "$app is there already" }; if (Test-Path $zip) { throw "$zip is there already" }
trap { if ($startedPackage) { Write-List | Out-Null }; break }
function Say($Text) { "$((Get-Date).ToString('HH:mm:ss')) $Text" }
function Copy-Tree([string]$From, [string]$Into, [string[]]$Without = @()) {
  $a = @($From.Replace('/', '\'), $Into.Replace('/', '\'), '/E', '/MT:8', '/NFL', '/NDL', '/NJH', '/NJS', '/NP', '/R:2', '/W:1'); if ($Without) { $a += '/XD'; $a += $Without; $a += '/XF'; $a += $Without }
  robocopy @a | Out-Null; if ($LASTEXITCODE -ge 8) { throw "Copying $From failed ($LASTEXITCODE)" }
}

# ---- Our programs, with the C runtime inside, as a clean Windows has none ----
$compiler = 'rustc 1.98.0 (88d9e12ae 2026-08-18)'
$libcmt = 'B0D63342D47BE1F3F5C2A5F7EE1BEA1F1E81ACE5ADFC3CA68282A863D7C47D27'
$ours = 'winmakase.exe', 'winmakase-session.exe', 'launcher/winmakase.exe', 'hypr/winmakase-hypr.exe', 'hypr/hyprctl.exe', 'cmds/winmakase-omarchy.exe', 'qs/bin/quickshell.exe', 'qs/bin/qs.exe', 'tools/fc-match.exe'
$outputs = @($ours | Where-Object { $_ -notlike 'qs/*' }) + 'licences/lua.txt', 'licences/rust-crates.txt'
New-Item -ItemType Directory -Force $app, "$app/hypr", "$app/cmds", "$app/tools", "$app/fonts", "$app/licences", "$app/launcher" | Out-Null
$startedPackage = $true
if ($FromBuild) {
  foreach ($name in $outputs) { [IO.File]::Copy("$FromBuild/$name", "$app/$name") }
} else {
  # With another compiler the same source gives other programs, and without /Brepro the linker writes the time into each. This is the one that built what was tested.
  $is = rustc --version; if ($LASTEXITCODE -or $is -cne $compiler) { throw "our programs are built with $compiler, and this PC has $is" }
  $runtime = if ($BuildOnly) {
    if (!$env:VCToolsInstallDir) { throw 'set VCToolsInstallDir for -BuildOnly' }
    $lib = (Resolve-Path -LiteralPath "$env:VCToolsInstallDir/lib/x64").Path
    $actual = (Get-FileHash -LiteralPath "$lib/libcmt.lib").Hash
    if ($actual -ne $libcmt) { throw "libcmt.lib has SHA-256 $actual, expected $libcmt" }
    "-Lnative=$lib"
  }
  # One of the tests is for Ctrl+C, which 763c672 had switched off in everything opened from a session.
  if ($Release) { cargo test --locked --offline --quiet --manifest-path "$repo/Cargo.toml" -p winmakase-session -p winmakase-hypr -p winmakase-hypr-core -p winmakase-omarchy; if ($LASTEXITCODE) { throw 'not a release: the tests fail' } }
  # A program names the source file of whatever it stops over, and with that this PC's user and folders, if nobody says otherwise.
  $here = [ordered]@{ "$($env:CARGO_HOME ?? "$HOME/.cargo")" = 'cargo'; "$(rustc --print sysroot)" = 'rust'; "$repo" = 'winmakase' }
  $hide = $here.GetEnumerator() | ForEach-Object { "--remap-path-prefix=$([IO.Path]::GetFullPath($_.Key))=$($_.Value)" }
  $env:CARGO_ENCODED_RUSTFLAGS = @('-C', 'target-feature=+crt-static', '-C', 'link-arg=/Brepro'; if ($runtime) { $runtime }; $hide) -join [char]0x1f; $env:CARGO_TARGET_DIR = "$repo/target/pack"
  try { cargo build --release --locked --offline --manifest-path "$repo/Cargo.toml" -p winmakase-session -p winmakase-hypr -p winmakase-omarchy; if ($LASTEXITCODE) { throw 'the build failed' } }
  finally { Remove-Item env:CARGO_ENCODED_RUSTFLAGS, env:CARGO_TARGET_DIR }
  $built = "$repo/target/pack/release"
  Copy-Item "$built/winmakase.exe", "$built/winmakase-session.exe" $app; Copy-Item "$built/winmakase-launcher.exe" "$app/launcher/winmakase.exe"
  Copy-Item "$built/winmakase-hypr.exe", "$built/hyprctl.exe" "$app/hypr"
  # setup makes the other names of this one, as links: 100 copies would be 200 MB.
  Copy-Item "$built/winmakase-omarchy.exe" "$app/cmds"
  # The one program of ours that isn't Rust. Windows' own C# compiler writes the time into what it makes, and Visual Studio's doesn't when told so.
  $csc = @(& "${env:ProgramFiles(x86)}/Microsoft Visual Studio/Installer/vswhere.exe" -latest -products * -find 'MSBuild/Current/Bin/Roslyn/csc.exe')[0]; if (-not $csc) { throw 'no C# compiler: Visual Studio or its build tools have one' }
  & $csc /nologo /deterministic+ "/pathmap:$((Resolve-Path $repo).Path)=winmakase" "/out:$((Resolve-Path "$app/tools").Path)\fc-match.exe" (Resolve-Path "$repo/tests/sandbox/guest/fc-match.cs").Path; if ($LASTEXITCODE) { throw 'fc-match did not compile' }
  $crateTexts = & "$PSScriptRoot/crate-licences.ps1" -Manifest "$repo/Cargo.toml" -LuaText "$app/licences/lua.txt"
  [IO.File]::WriteAllLines("$app/licences/rust-crates.txt", [string[]]$crateTexts)
}
# Others may commit to this source while it is built. Each program has in it which commit it was built from, and all of them have to be the one that the kit is named after.
$now = "$(git -C $repo rev-parse --short=12 HEAD)$(if (git -C $repo status --porcelain -- crates Cargo.toml Cargo.lock) { '-dirty' })"; $is = @(Get-ChildItem "$app/*.exe", "$app/hypr/*.exe", "$app/cmds/*.exe", "$app/launcher/*.exe" | ForEach-Object { $_.VersionInfo.ProductVersion }) + "$version+$now"
if ($is.Count -ne 7 -or @($is | Where-Object { $_ -ne "$version+$commit$dirty" })) { throw "the source changed while it was built, from $commit$dirty to $now, so this is no kit: $($is -join ', '). Build it again" }
if ($BuildOnly -or $FromBuild) {
  if ((Get-CleanCommit) -cne $head) { throw 'the source changed during the build' }
  $font = (Get-Item -LiteralPath "$app/tools/fc-match.exe").VersionInfo
  if ($font.CompanyName -ne 'Winmakase' -or $font.ProductVersion -ne $version -or $font.OriginalFilename -ne 'fc-match.exe') { throw 'unexpected fc-match.exe' }
  # Recreate the receipt from the staged files. No input file gets to choose a path or a signing target.
  $receipt = @($head, $compiler, "libcmt.lib SHA-256 $libcmt", "release tests passed=$([bool]$Release)") + @(foreach ($name in $outputs) {
    "$((Get-FileHash -LiteralPath "$app/$name").Hash)  $name"
  })
  $text = ($receipt -join "`n") + "`n"
  if ($BuildOnly) {
    [IO.File]::WriteAllText("$app/build.txt", $text)
    "$app/build.txt SHA-256 $((Get-FileHash -LiteralPath "$app/build.txt").Hash)"
    return
  }
  if (![Text.Encoding]::UTF8.GetString($bytes).Equals($text, [StringComparison]::Ordinal)) { throw 'build commit, compiler, libcmt.lib, release tests or file hashes differ' }
}
$source = [IO.File]::ReadAllText("$repo/crates/winmakase-omarchy/src/main.rs"); if ($source -notmatch '(?s)const COMMANDS[^=]*= &\[(.*?)\n\];') { throw 'the list of commands is not where it was in main.rs' }
$names = @([regex]::Matches($Matches[1], '(?m)^\s*\(?\s*"([a-z0-9-]+)"').ForEach({ $_.Groups[1].Value }) | Sort-Object -Unique); if ($names.Count -lt 80 -or 'omarchy' -notin $names) { throw "that is not the whole list of commands: $($names -join ' ')" }
[IO.File]::WriteAllLines("$app/cmds/names.txt", [string[]]$names)

# ---- What others made: every file by its name in others.txt, so that nothing left lying in a folder there gets in ----
$strange = @()
foreach ($part in @{ name = 'qs'; from = $Shell }, @{ name = 'standins'; from = "$Lab/artifacts/port/standins" }) {
  $names = @([IO.File]::ReadAllLines("$PSScriptRoot/others.txt") | Where-Object { $_.StartsWith("$($part.name)/") } | ForEach-Object { $_.Substring($part.name.Length + 1) })
  $gone = @($names | Where-Object { -not [IO.File]::Exists("$($part.from)/$_") }); if ($gone -or -not $names) { throw "$($part.from) lacks $($gone.Count) files that others.txt names: $($gone | Select-Object -First 5)" }
  foreach ($n in $names) { $t = "$app/$($part.name)/$n"; [void][IO.Directory]::CreateDirectory((Split-Path $t)); [IO.File]::Copy("$($part.from)/$n", $t) }
  $known = [Collections.Generic.HashSet[string]]::new([string[]]$names); $root = (Resolve-Path $part.from).Path
  # Only Direct3D 12 needs these two, and the shell draws with 11. They are 13 MB, and Microsoft has terms of its own for one.
  $known.UnionWith([string[]]('bin/dxcompiler.dll', 'bin/dxil.dll'))
  $strange += @([IO.Directory]::GetFiles($root, '*', 'AllDirectories') | ForEach-Object { [IO.Path]::GetRelativePath($root, $_).Replace('\', '/') } | Where-Object { -not $known.Contains($_) } | ForEach-Object { "$($part.name)/$_" })
}
# Qt's reader for WebP, as most of Omarchy's backgrounds are WebP. Qt has it in a module of its own, Qt Image Formats 6.11.1, and the one among the shell's files is that archive's, unchanged.
$webp = "$app/qs/bin/imageformats/qwebp.dll"; $formats = "$Lab/community/qt/qtimageformats-6.11.1/qtimageformats.7z"
if ((Get-FileHash $webp).Hash -ne '5B3412D4DF198847FA8953D7AF857BBDDC46E58D0CAB53725821D245B65D802C') { throw "$webp is not Qt's" }; if ((Get-FileHash $formats).Hash -ne '8BA70600A3343FA0F1101FD304BE32A58C3FE85FC6C6B316115E9D03A1BE560A') { throw "$formats is not Qt's archive" }
if ($strange) { Say "NOT packed, as others.txt doesn't name them, $($strange.Count) files: $(($strange | Select-Object -First 12) -join ', ')" }
# Omarchy whole, because its content is the one every test ran against: that hash is made of every file's name and content.
# The two files are Omarchy's own too, and lie apart in the lab: its commands show them in a terminal.
$from = "$Lab/src/omarchy"; Copy-Tree $from "$app/omarchy"; Copy-Item "$Lab/artifacts/rig/omarchy-root/logo.txt", "$Lab/artifacts/rig/omarchy-root/icon.txt" "$app/omarchy"
$packed = (Resolve-Path "$app/omarchy").Path; $lines = [string[]]([IO.Directory]::GetFiles($packed, '*', 'AllDirectories') | ForEach-Object { "$($_.Substring($packed.Length + 1).Replace('\', '/')) $((Get-FileHash -LiteralPath $_).Hash)" }); [Array]::Sort($lines, [StringComparer]::Ordinal)
$content = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($lines -join "`n")))
if ($content -ne '9B536D7CF13EC1E0B071900F9A8C9CE4BE4F33AE5A6F3924C8BAA44903A18738') { throw "what was packed from $from is not Omarchy at d7fd1fb6b761 as it was tested: its content is $content" }
# A first desktop needs the bar's room before the shell has started.
$style = [IO.File]::ReadAllText("$app/omarchy/shell/Commons/Style.qml")
$height = [regex]::Matches($style, '(?m)^\s*readonly property int sizeHorizontal:\s*root\.barToken\("size-horizontal",\s*([1-9][0-9]*)\)')
if ($height.Count -ne 1) { throw "No unique default bar height in Commons/Style.qml" }
[IO.File]::WriteAllText("$app/bar-height.txt", $height[0].Groups[1].Value, [Text.Encoding]::ASCII)
# The pictures of Omarchy's themes, which are a package of their own there and go into the same folders. Release v2026.12.21, commit b9d9839f922c, by the
# sum in Omarchy's own package for it (omarchy-pkgs at 9cf55bc0fb): the last one for the themes of the Omarchy above. Out of the archive come
# pictures for a theme that is here, and the licence. Its scripts never touch the disk.
$stills = "$Lab/community/omarchy-backgrounds/v2026.12.21/omarchy-themes-backgrounds-v2026.12.21.tar.gz"
if ((Get-FileHash $stills).Hash -ne 'CD46E2AE902E68E7F9F6C7B930EB0247481F4C38E76DC5B1EE711B010B105E66') { throw "$stills is not the release that was looked at" }
$without = [Collections.Generic.HashSet[string]]::new([string[]]@([IO.File]::ReadAllLines("$PSScriptRoot/without.txt") | Where-Object { $_ -and $_[0] -ne '#' })); $all = $without.Count
$pictures = 0; $tar = [Formats.Tar.TarReader]::new([IO.Compression.GZipStream]::new([IO.File]::OpenRead($stills), [IO.Compression.CompressionMode]::Decompress), $false)
try {
  while ($entry = $tar.GetNextEntry()) {
    if ($entry.EntryType -notin 'RegularFile', 'V7RegularFile') { continue }; $name = $entry.Name.Substring($entry.Name.IndexOf('/') + 1)
    if ($name -ceq 'LICENSE') { $entry.ExtractToFile("$app/licences/omarchy-backgrounds.txt", $false); continue }
    if ($name -notmatch '^([a-z0-9-]+)/([a-z0-9-]+\.(webp|jpg|jpeg|png))$') { continue }; $theme = "$app/omarchy/themes/$($Matches[1])"; $file = $Matches[2]; $pictures++; if ($without.Remove($name)) { continue }
    if (-not (Test-Path $theme)) { throw "there are pictures for $($Matches[1]), and Omarchy has no such theme here" }
    [void][IO.Directory]::CreateDirectory("$theme/backgrounds"); $entry.ExtractToFile("$theme/backgrounds/$file", $false)
  }
} finally { $tar.Dispose() }
if ($pictures -ne 102) { throw "$pictures pictures came out of $stills, and it has 102" }; if ($without.Count) { throw "without.txt names what isn't there: $($without -join ', ')" }; Say "$($pictures - $all) pictures for the themes, $all left out"
# Omarchy's client for the internet speed test, v0.2.4, commit d1115fc1440b. Ours starts it from its own folder. speedtest.ps1 makes the same file again from the unchanged source, with Go 1.27.5.
$speed = "$Lab/artifacts/install/omarchy-speedtest-0.2.4-named"
if ((Get-FileHash "$speed/omarchy-speedtest.exe").Hash -ne '5DD52008414E5BF64E583F8CE7F58C86C3565E65619EA0578E76A659A204E2BC') { throw "$speed/omarchy-speedtest.exe is not what speedtest.ps1 makes of v0.2.4" }
Copy-Item "$speed/omarchy-speedtest.exe" "$app/cmds"
Copy-Item @('Regular', 'Bold', 'Italic', 'BoldItalic' | ForEach-Object { "$Lab/kit/fonts/JetBrainsMonoNerdFont-$_.ttf" }) "$app/fonts"; Copy-Item "$from/default/fonts/omarchy/omarchy.ttf" "$app/fonts"
# Omarchy installs woff2-font-awesome, which Arch had as 7.3.1 on the day of the pin. Qt on Windows takes the desktop files of the same release, unchanged, as the name is reserved.
$awesome = "$Lab/community/fonts/font-awesome/fontawesome-free-7.3.1-desktop.zip"; if ((Get-FileHash $awesome).Hash -ne 'C61EDDE261707F33376A28E9A30BB8C70C1A20BF0BD975206B809F3B3B70ADD5') { throw "$awesome is not the release that was looked at" }
Add-Type -AssemblyName System.IO.Compression.FileSystem; $z = [IO.Compression.ZipFile]::OpenRead($awesome); $in = 'fontawesome-free-7.3.1-desktop'
try {
  foreach ($f in 'Brands-Regular-400', 'Free-Regular-400', 'Free-Solid-900') { [IO.Compression.ZipFileExtensions]::ExtractToFile($z.GetEntry("$in/otfs/Font Awesome 7 $f.otf"), "$app/fonts/Font Awesome 7 $f.otf") }
  [IO.Compression.ZipFileExtensions]::ExtractToFile($z.GetEntry("$in/LICENSE.txt"), "$app/licences/font-awesome.txt")
} finally { $z.Dispose() }

# ---- The programs of bash that Omarchy's scripts name. Setup copies them, and what they need, from the Git for Windows that somebody has (winmakase-session's git.rs) ----
New-Item -ItemType Directory -Force "$app/git/usr/bin" | Out-Null; Copy-Item "$PSScriptRoot/perl-modules.pl" "$app/git"
$have = @{}; foreach ($f in Get-ChildItem "$Git/usr/bin" -File) { if ($f.Extension -ne '.dll') { $have[$f.Name -replace '\.exe$', ''] = $f } }
$words = [Collections.Generic.HashSet[string]]::new(); $texts = foreach ($d in 'bin', 'shell', 'default', 'config') { Get-ChildItem "$app/omarchy/$d" -Recurse -File | Where-Object { $_.Extension -in '', '.sh', '.bash', '.qml', '.js', '.lua', '.conf', '.toml' -and $_.Length -lt 2MB } }
foreach ($f in $texts) { foreach ($m in [regex]::Matches([IO.File]::ReadAllText($f), '[\w\[][\w.+-]*')) { [void]$words.Add($m.Value) } }
# Named by nobody, and used all the same: by bash itself, by our commands, and by perl's scripts.
$wanted = @('bash', 'sh', 'env', 'perl', 'cygpath', '[') + @($have.Keys | Where-Object { $words.Contains($_) }) | Sort-Object -Unique
# Not for a program that asks for rights, keys or another machine. Omarchy's scripts name them for things Windows does another way.
$wanted = @($wanted | Where-Object { $_ -notmatch '^(ssh|sshd|scp|sftp|gpg|ssh-.*|gpg.*|su|passwd|login|mount|umount|vim|vi|nano|ex|view|rview|git-.*)$' })
# Plain words in Omarchy's texts, which are programs here too. No script of its runs these.
$wanted = @($wanted | Where-Object { $_ -notin 'dash', 'rebase', 'start', 'backup', 'restore', 'locate', 'updatedb', 'trust', 'newgrp' })
[IO.File]::WriteAllLines("$app/git/programs.txt", $wanted); Say "$($wanted.Count) programs of bash, for setup to copy"
# jq and the one library it needs beside bash's own, from MSYS2 as bash is: it opens the paths that Omarchy's scripts give it. Git for Windows has none.
foreach ($f in @('jq/usr/bin/jq.exe', 'A38815DC34F1FA01D844C8EF727B3C8C648229B54570A09728E99EB4B72287CD'), @('oniguruma/usr/bin/msys-onig-5.dll', '40577C0D7BF57A69D3E6EF68570FB3B17A6087980047CE5C0CAF053DB52F65E8')) {
  $file = "$Lab/community/msys-jq/$($f[0])"; if ((Get-FileHash $file).Hash -ne $f[1]) { throw "$file is not MSYS2's as it was looked at" }; Copy-Item $file "$app/git/usr/bin"
}

# ---- Licences: every text, and a table of what is in here, from parts.txt ----
$texts = [ordered]@{
  'notices.txt' = "$PSScriptRoot/notices.txt"
  'omarchy-alsa.txt' = "$app/omarchy/default/alsa/ucm2/AMD/amd-soundwire/LICENSE.HP-ZBook"
  'omarchy-icons.txt' = "$app/omarchy/default/fonts/omarchy/README.md"
  'winmakase.txt' = "$repo/LICENSE"; 'omarchy.txt' = "$Lab/src/omarchy/LICENSE"; 'GPL-3.0.txt' = "$Lab/src/port/LICENSE-GPL"; 'LGPL-3.0.txt' = "$Lab/src/port/LICENSE"
  'jetbrains-mono.txt' = "$Lab/kit/fonts/OFL.txt"; 'cli11.txt' = "$Lab/src/cli11/LICENSE"; 'jq.txt' = "$Lab/downloads/jq-1.8.2/COPYING"; 'oniguruma.txt' = "$Lab/community/msys-jq/oniguruma/usr/share/licenses/oniguruma/COPYING"; 'omarchy-speedtest.txt' = "$speed/source/omarchy-speedtest-0.2.4/LICENSE"; 'go.txt' = "$Lab/toolchains/go1.27.5/go/LICENSE"; 'microsoft-runtime.docx' = "$Lab/downloads/microsoft-runtime-2026/Visual-C-V14-License-Redistributable_and_Runtime_ENU-2-1.docx"
}
# The font embeds the same MIT notice as the artwork it was made from.
$svg = [IO.File]::ReadAllText("$app/omarchy/default/fonts/omarchy/hermes.svg")
$notice = [regex]::Match($svg, '(?s)<!--(.*?MIT License.*?)-->').Groups[1].Value.Trim()
if ($notice -notmatch 'Permission is hereby granted') { throw 'Missing Hermes glyph licence' }
[IO.File]::WriteAllText("$app/licences/omarchy-hermes.txt", "$notice`n")

# Qt's four module notices and the third-party parts of the features we ship.
$modules = [ordered]@{}
foreach ($m in 'qtbase', 'qtdeclarative', 'qtsvg') {
  $modules[$m] = (Get-Content -Raw -LiteralPath "$Lab/qt6111/sbom/$m-6.11.1.spdx.json" | ConvertFrom-Json).packages
}
$modules.qtimageformats = (& "$env:SystemRoot/System32/tar.exe" -xOf $formats sbom/qtimageformats-6.11.1.spdx.json | Out-String | ConvertFrom-Json).packages
$credits = foreach ($m in $modules.Keys) {
  $credit = ($modules[$m] | Where-Object name -eq $m).copyrightText
  if (!$credit -or $credit -in 'NOASSERTION', 'NONE') { throw "No Qt notice for $m" }
  "$m 6.11.1 - $credit"
}
$parts = foreach ($m in 'qtbase', 'qtdeclarative', 'qtsvg') {
  $modules[$m] | Where-Object { $_.licenseConcluded -and $_.licenseConcluded -ne 'NOASSERTION' -and $_.licenseConcluded -notmatch 'Qt-Commercial' -and $_.name -notmatch '^(Test|Bootstrap_|Platform_|QSQLite|.*Private_)' }
}
$reader = @($modules.qtimageformats | Where-Object name -match '^QWebpPlugin_Attribution_')
if ($reader.Count -ne 1) { throw "$formats names $($reader.Count) parts in its WebP reader that aren't Qt's, and there is one, libwebp" }
$parts = @($parts) + $reader
$ids = @($parts | ForEach-Object { $_.licenseConcluded -split ' AND | OR | WITH |[()]' } | Where-Object { $_.Trim() } | Sort-Object -Unique)
foreach ($id in $ids) { if ($id -notlike 'GPL-*') { $texts["qt/$id.txt"] = "$Lab/downloads/qt-6.11.1-licences/$id.txt" } } # those parts offer another one beside it
$missing = @(); foreach ($l in $texts.Keys) { if (Test-Path -LiteralPath $texts[$l]) { [void][IO.Directory]::CreateDirectory((Split-Path "$app/licences/$l")); Copy-Item -LiteralPath $texts[$l] "$app/licences/$l" } else { $missing += $l } }
$about = foreach ($p in $parts | Sort-Object name -Unique) { "$('=' * 100)", "$($p.name -replace '^.*_Attribution_|^Bundled', '') $(if ($p.versionInfo -and $p.versionInfo -ne 'unknown') { $p.versionInfo }), $($p.licenseConcluded)", '', "$($p.copyrightText)".Trim(), '' }
[IO.File]::WriteAllLines("$app/licences/qt-parts.txt", [string[]]($credits + @(
  '', 'This software is based in part on the work of the Independent JPEG Group.',
  'This software uses FreeType code from the FreeType Project (www.freetype.org).',
  '', 'What others wrote inside Qt 6.11.1. The text of each licence is in the folder qt.', ''
) + $about))

# The shells that our scenarios ran with, by commit and by hash.
$shells = @{
  '4357abd9d13be5e0a6d804704b9faa4aa0ec4797' = '4E106144A2B70B22D669824CCA9C9D46DD8922539F89A5B381B16A3B69F91742' # kit six
  '3cdeac27e92a82a31fc57da7e8705dcf2bebcbea' = '1368A6633E5533EE4825724C6179F7AB3C968973C637B5D03B69FD2267AD9169' # for kit seven. The bar that froze on a real graphics card after a dark start doesn't with it
  '2273f128256e128fec956044dfa896b0927e4585' = '22959F233917701A87AB4F28E98DCBBA353F34FB204316861A356C7496E592C5' # for tries. A bar's strip that Explorer kept while it hung comes back with it
  'f436f7e07090c847f1694cbea2a396b687f88628' = '855D2611FD68175E1109232239E7361B9B9E14DAF442DEDC45F3096F3B5B8A01' # for kit eight. It has only the monitors that the window manager lists, and a change of monitors is taken once
  '96e85536a042acbe849b6432219ca017745a85e1' = '520F1A108301A468C72843C13BE33CC86D90FE994EC043CB1BE8F18F411DEDFF' # for tries of kit nine. It leaves the keyboard to the window manager, and only one that reads its mark gives it to a menu
  '13451036bf108e78a58c830553ab409ce5079054' = '477FF8B3BB74B79A34BD0763CE3D59FA90FA7DD82485682A00C0A1EA09C8C15E' # for tries of the kit after nine. The bar answers while a service of Windows doesn't
  'c9ea70a946e2276838d3567ebcfbe2a251517b02' = '28050E9DBBCF6F0B89E8FACDD62C9C0FC7969CF90BD34C2A63DFDC97EFE84038' # that one, and two bars on one side edge
  '3320192323583278579128a7be4cd0f225df7d5f' = '135FAD2369BFDA047564AE591A081376A29EC0848C5BC48056A8EA17850F4959' # for tries of kit eleven. A window's title bar isn't told of every change, windows stay while there is no monitor, and Wi-Fi has its list
  '21842b7f4b52744b9ebae7b55e8779db6fbce194' = 'EA056A551D3ACE89E90BD3CF41BC7F8784DCE3B98BA9ED3A919871279E8F90D0' # for tries of kit twelve. It takes no space and stays behind while a program has a monitor to itself, asks again at most three times for a bar's space that doesn't come, and the dock knows packaged apps. It keeps what its windows draw with while the monitors are away. Only with the keeper that doesn't wait for a bar's space
  '740ff6b273c91b39b959dd98771830bd178bc9cd' = 'FD5348D1040A0D4C1E8023E882C8B5C677F6F2B749ADACD0B76B467BAA2509B7' # for tries of kit thirteen. It takes a monitor's windows down and up on Noren's word alone, so only with a Noren that says at once when no monitor is left. It finds an app by its own link's name, has the icons of Store apps by the names Noren gives them, and shows nothing over a game
  '85bcf3f58812704aae450c11bdfa0d8bc4313c94' = '9DB3453BD7AD22A71E23984688414F8D5EDA96BBB5BF001013D9D573C8439600' # for tries of kit fifteen. It says when the bar and menu show what notifications come, which the keeper waits for before it hides Windows' banners. It shows a picture by a path with a drive, lists the apps again when Windows says that they changed, hands the right to the front on with a click, and gives a game of Steam's the class that Noren gives it
  'ce9ec4f54ff95ea64ba65079534bcb19fc4c385c' = '6E062A28043597C4C615EF4AD119D12176D017D9232740D83AC7E647F5190EAC' # for kit fifteen. That one, and the menu of a tray icon that was clicked has the keyboard again: its program keeps the right to the front, which the one before gave away
  '24dc115a24c94599d4cb67968bbb31ee62a55db5' = '371F8A88921BE925F8CD1614D888128884B2D362352C815CE3E54BC05DD8E635' # The windows of the shell stay when all monitors come back together, and the dock shows a window that no app has with its program's icon
  'ccc5ecafdd9ed86d04563ec066f5986f0f5bb9b5' = '36A497EB085BBD9069A43B8CE0102BF5504BD4C5F432807DE83A2B2809FFA731' # It ends at once, compiles Omarchy's files ahead when it is asked to, and says when Explorer gave no answer about the taskbar
  '8a3dbe396fab92d238bfb8cb3e1546babae61376' = '016C3D26ECF5DC5DBC0685D6B5B25FF70D54F9A4BFB84EDCF5D01BDFD17AF77C' # A click beside a menu stays with the menu, the bars are made once at a slow start, and a Wi-Fi network can be signed in to
  '1d6c2d69ed36da7b6ba6a06665ab5bdd9b596cf0' = '0A19670AC6367BD0E66AC2A9D429031D88E1BBDC0E318BA2E7892653C5B072F1' # A notification has no button that would send an empty reply
  'd92a3d9bd218e476a8c140aa2328f2d613995afd' = '0871AEA4193C8CDFC735B670DEE03D41415ECC5458C5A7A7E824C2D7F26B307A' # An Explorer that starts beside it gives the bars their room at later returns, as our tray window goes with Explorer's
  'e7c184481256382bb3eb5a64d93ee58915f0e3e2' = '250ABF02738DB13B4E2400E79CEF5BB9979C6D2BBF7C31F77005453CD54F42E0' # That, also when a program asks for the taskbar in the moment that Explorer ends
  '0cf5a859d21f81ac296d1da76f316fbc50afb350' = '9F2092314F4480B3E86D922D58E3B1B2B3FEF5C2C63EE7FD29F74B062B1B5467' # It says when its cards come, which the keeper waits for, and has a graphics device ready before a window asks for one
  'b689ae784a65f4dfd4dc0d367f34935fc2467121' = '7422049E976C957AF026896615C85B9ABAC48313FF395ACE8699ADADDE825553' # A command can look for the shell while it makes its directory link
  '0b775a8c069ca789b17a5e1f44d8f684662279ff' = '01AF6858814AC1F3D3F5776C77C9884B1FA6BFA6DE06F5F2BB40A173E8F43B92' # Same tree as b689ae78, built from the fork's single Windows commit
  '933c7cbf9d7943c47d3d9fcae77e57febb8aa7b5' = '53BF5DA49079FAC8BEFB9E9A0FA613D591A1E06D313B6AD46595BC0B43C8A4F3' # Name the loader parent and mode on the longest stall step, port-by-path-1230-033924
  'b83b2f7a62b79429552f64c04aa9ae634c6c5c8a' = 'BAC06E92AB8DAC82230D3252AC008494AEDD71FA21B0F9FAFA1477B2380BB9CD' # Time shell shutdown, port-by-path-1230-081611
  '70c7ae55ccadf2edd6fb4127f174eb2400607f32' = '48BFF60A0D645ABB2594A011A440C0F20D859E742230E51A395FE8D0F0E7889E' # Report settings saved before waiting for Explorer, port-by-path-1231-100330
  '43b63f52c9c1af8795f07d4ee5f5b66fa0980ba0' = '237FAEBC4048AA95C322F8FA6F85A0CCCD930E560AAD7A3B5CD647C7E421D269' # Honor a reload while FileView is busy, port-quiet-1231-125649
}
$shellIs = [IO.File]::ReadAllLines("$Shell/COMMIT.txt")[0].Split(' ')[0]; $hash = (Get-FileHash "$app/qs/bin/quickshell.exe").Hash
if ($shells[$shellIs] -ne $hash) { throw "the shell says it is $shellIs, and its hash is $hash. Nobody has tested that one" }
# The source of our fork at the commit this program was built from. We owe it with every package, so it lies beside the zip.
function Export-Source([string]$Repo, [string]$Commit, [string]$As) {
  if (-not $Repo) { $script:missing += "the source of $As"; return }
  [void][IO.Directory]::CreateDirectory("$To/sources"); git -C $Repo archive --format=zip "--prefix=$As-$Commit/" -o "$To/sources/$As-$Commit.zip" $Commit; if ($LASTEXITCODE) { throw "$Repo has no commit $Commit" }
}
Export-Source $ShellRepo $shellIs.Substring(0, 7) 'quickshell'

$versions = @{ winmakase = $version; quickshell = $shellIs.Substring(0, 7) }
# Qt's own source, as its server gives it out with these sums. Only a release brings it along.
$qt = [ordered]@{ qtbase = 'd9594a31228aa23ad6b531719a29b45f0f3989fe6c136d45767ea179f233c1ac'; qtdeclarative = '52e670f670b0304f534b24f98c47ceb8a41bb710464414ebc9527ec71cc86aa4'; qtsvg = '7f3cf02f4824bf03c2c5859ea6db173bf1482a1daf24e6cdf7bc78cfa26a8a94'; qtimageformats = 'b2bf6c6845ac175ed7f819145483ba4676f617aaa6a5012c8efee63c8bbac413' }
$unsourced = @(foreach ($m in $qt.Keys) { $f = "$Lab/downloads/qt-6.11.1-sources/$m-everywhere-src-6.11.1.tar.xz"; if (-not (Test-Path $f) -or (Get-FileHash $f).Hash -ne $qt[$m]) { $m } elseif ($Release) { Copy-Item $f "$To/sources" } })
$owner = [Collections.Hashtable]::new([StringComparer]::Ordinal); $table = foreach ($l in [IO.File]::ReadAllLines("$PSScriptRoot/parts.txt") | Where-Object { $_ -and $_[0] -ne '#' }) {
  $part, $v, $licence, $text, $source, $owed, $files, $whose = $l.Split('|').Trim(); foreach ($f in $files.Split(' ', [StringSplitOptions]::RemoveEmptyEntries)) { $owner[$f] = $part }
  if ($files -and -not ($files.Split(' ') | Where-Object { (Test-Path -LiteralPath "$app/git/usr/bin/$_") -or (Test-Path -LiteralPath "$app/git/usr/bin/$_.exe") })) { continue }
  # parts.txt names the release candidate. An older kit must still link to its own source.
  if ($v -eq '{quickshell}') { $source = ($source -replace '/tree/[0-9a-f]{40}$', "/tree/$shellIs") + ', this commit NOT PUBLIC YET' }
  $v = [regex]::Replace($v, '\{(.+?)\}', { param($m) $versions[$m.Groups[1].Value] ?? $(throw "no version of $($m.Groups[1].Value)") })
  $hash = foreach ($t in $text -split ', ') { if (Test-Path -LiteralPath "$app/licences/$t" -PathType Leaf) { (Get-FileHash -LiteralPath "$app/licences/$t").Hash.ToLowerInvariant() } elseif ($t -notlike '*/') { 'MISSING' } }
  "| $part | $v | $licence | $text | $source | $(if ($owed) { 'yes' }) | $($hash -join '<br>') |"
}
$nobodys = @(Get-ChildItem "$app/git/usr/bin" -File | ForEach-Object { $_.Name -replace '\.exe$', '' } | Where-Object { -not $owner.ContainsKey($_) })
if ($nobodys) { throw "parts.txt names nobody for $($nobodys -join ', ')" }
# Only a release asks whether everybody can see the shell's commit. A kit says that it can't be seen.
if ($Release -and (Invoke-WebRequest "https://github.com/winmakase/quickshell-windows/commit/$shellIs" -Method Head -SkipHttpErrorCheck).StatusCode -eq 200) { $table = $table -replace ', this commit NOT PUBLIC YET', '' }
[IO.File]::WriteAllLines("$app/licences/components.md", [string[]](@("# What is in Winmakase $version", '', 'Every part, the licence we use it under, and the files in this folder with its text. Where "source owed" says yes, we have to offer', 'the exact source of what is in here for as long as we offer the package.', '', 'See [notices.txt](notices.txt) for additional credits including the Windows port and Omarchy.', '', '| Part | Version | Licence | Text | Source | Source owed | SHA-256 of the text |', '|---|---|---|---|---|---|---|') + $table))
Say "$($table.Count) parts, $(@($table | Where-Object { $_ -match '\| yes \|' }).Count) of them with source owed, and $($parts.Count) more inside Qt. The source of $($unsourced.Count) isn't in the lab"
$hidden = @($table | Where-Object { $_ -match 'NOT PUBLIC YET' })

# ---- Signing ----
[IO.File]::WriteAllText("$app/version.txt", "$version $commit$dirty`n")
$programs = @(Get-ChildItem $app -Recurse -File | Where-Object { $_.Extension -in '.exe', '.dll' }); $new = @($programs | Where-Object { $_.VersionInfo.CompanyName -eq 'Winmakase' -and [IO.Path]::GetRelativePath($app, $_.FullName).Replace('\', '/') -notin $ours })
if ($new) { throw "ours, and not among those that are signed: $($new.Name -join ', ')" }
$theirs = @($programs | Where-Object { [IO.Path]::GetRelativePath($app, $_.FullName).Replace('\', '/') -notin $ours -and (Get-AuthenticodeSignature -LiteralPath $_.FullName).Status -ne 'Valid' })
# Everything that is in a release's way, at once, and before anything is signed.
$why = @(
  if ($unsourced) { "we owe the source of $($unsourced -join ', ')" }; if ($hidden) { "$($hidden.Count) parts are of a commit that nobody can see" }
  if ($missing) { "these licences are missing: $($missing -join ', ')" }; if ($strange) { "$($strange.Count) files are not named in others.txt" }
  if ($theirs -and -not $OthersUnsigned) { "$($theirs.Count) programs of others are not signed, and the owner has not decided yet: as they are (-OthersUnsigned), signed by us, or not in the package" }
)
if ($Release -and $why) { throw "not a release: $($why -join '; ')" }
if ($Sign) { [void](Write-List "$app/before-signing.sha256"); Say (& "$PSScriptRoot/sign.ps1" -Files @($ours | ForEach-Object { "$app/$_" }) -Signing $Signing) }

# ---- What everything was when it was packed, and the zip ----
$count = Write-List
# In one order and with one time, the commit's in UTC, so that the same files make the same zip on any PC. A folder is named only when nothing is in it.
$at = [DateTimeOffset]::FromUnixTimeSeconds([long](git -C $repo log -1 --format=%ct)); $all = [string[]]@(Get-ChildItem $app -Recurse -Force | Where-Object { -not $_.PSIsContainer -or -not (Get-ChildItem -LiteralPath $_.FullName -Force) } | ForEach-Object { "$([IO.Path]::GetRelativePath($app, $_.FullName).Replace('\', '/'))$(if ($_.PSIsContainer) { '/' })" }); [Array]::Sort($all, [StringComparer]::Ordinal)
$packed = [IO.Compression.ZipFile]::Open($zip, 'Create')
try { foreach ($name in $all) { $entry = $packed.CreateEntry($name, 'Optimal'); $entry.LastWriteTime = $at; if (-not $name.EndsWith('/')) { $in = [IO.File]::OpenRead("$app/$name"); $into = $entry.Open(); try { $in.CopyTo($into) } finally { $into.Dispose(); $in.Dispose() } } } } finally { $packed.Dispose() }
$size = [int]((Get-ChildItem $app -Recurse -File | Measure-Object Length -Sum).Sum / 1MB)
Say "$zip, $([int]((Get-Item $zip).Length / 1MB)) MB, unpacked $size MB in $count files. $(if ($Kit -or $Release) { 'Ours are signed' } elseif ($Sign) { 'A TRY, signed' } else { 'A TRY, not signed' }), and $($theirs.Count) of the $($programs.Count - $ours.Count) programs of others aren't$(if ($missing) { ", licences missing: $($missing -join ', ')" })"
