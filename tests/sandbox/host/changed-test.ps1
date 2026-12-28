#Requires -Version 7
# What changed between two kits, and which lines are asked for it: on a small repository and two small kits of its own. Starts nothing, two seconds:  pwsh -File tests/sandbox/host/changed-test.ps1
$ErrorActionPreference = 'Stop'; . "$PSScriptRoot/commit.ps1"; . "$PSScriptRoot/changed.ps1"; $lab = "$([IO.Path]::GetTempPath())changed-test-$PID"; $bad = 0
function Put([string]$File, [string]$Text) { $null = [IO.Directory]::CreateDirectory((Split-Path "$lab/$File")); [IO.File]::WriteAllText("$lab/$File", $Text) }
function Commit { git -C $lab add -A 2>$null; git -C $lab -c user.name=x -c user.email=x@x -c commit.gpgsign=false commit -q --allow-empty -m x; git -C $lab rev-parse HEAD }
$null = New-Item -ItemType Directory -Force $lab; git -C $lab init -q -b main; Put '.gitignore' 'artifacts/'
# As ours hang together: the window manager on two crates of its own, all three programs on winmakase-paths.
foreach ($c in @{ 'winmakase-hypr' = 'noren-win', 'winmakase-paths'; 'noren-win' = @('noren-core'); 'noren-core' = @(); 'winmakase-omarchy' = @('winmakase-paths'); 'winmakase-session' = @('winmakase-paths'); 'winmakase-paths' = @() }.GetEnumerator()) {
  Put "crates/$($c.Key)/Cargo.toml" (@('[package]', ('name = "{0}"' -f $c.Key), '[dependencies]') + @($c.Value | ForEach-Object { '{0} = {{ path = "../{0}" }}' -f $_ }) -join "`n"); Put "crates/$($c.Key)/src/lib.rs" 'was'
}
Put 'crates/noren-core/tests/a.rs' 'was'; Put 'docs/a.md' 'was'; Put 'installer/v2/pack.ps1' 'was'; Put 'Cargo.lock' 'was'; Put 'tests/a.ps1' 'was'; $was = Commit
$files = [ordered]@{ 'version.txt' = 'v'; 'winmakase.exe' = 'w'; 'hypr/winmakase-hypr.exe' = 'h'; 'cmds/winmakase-omarchy.exe' = 'c'; 'qs/bin/quickshell.exe' = 'q'; 'omarchy/shell/shell.qml' = 'o'; 'omarchy/default/hypr/bindings.lua' = 'b'; 'git/usr/bin/bash.exe' = 'g'; 'licences/a.txt' = 'l' }
function Kit([string]$Name, [hashtable]$Other = @{}, [switch]$Signed) {
  $all = [ordered]@{}; foreach ($k in $files.Keys) { $all[$k] = $files[$k] }; foreach ($k in $Other.Keys) { if ($null -eq $Other[$k]) { $all.Remove($k) } else { $all[$k] = $Other[$k] } }; $list = { param($More) @($all.Keys | ForEach-Object { "$($all[$_])$($_ -like '*.exe' ? $More : '')  $_" }) -join "`n" }
  Put "artifacts/rig/sets/$Name/zip/files.sha256" (& $list $(if ($Signed) { '-signed' })); if ($Signed) { Put "artifacts/rig/sets/$Name/zip/before-signing.sha256" (& $list) }; $Name
}
$old = Kit 'old'
# What is another in the source, in the kit's files, and the parts that this is about.
function Changes([string]$What, [string]$File, [string]$Kit, [string]$Want) {
  $had = $File -and (Test-Path "$lab/$File"); if ($File) { Put $File 'is' }; $is = Commit; $said = @((Changed-Parts $lab $old $was $Kit $is).Keys) -join ' '; if ($had) { Put $File 'was' } elseif ($File) { [IO.File]::Delete("$lab/$File") }
  if ($said -cne $Want) { $script:bad++; "RED   $($What): '$said', and it should be '$Want'" }
}
Changes 'nothing but the commit''s id in our programs' '' (Kit 'id' @{ 'winmakase.exe' = 'w2'; 'hypr/winmakase-hypr.exe' = 'h2'; 'cmds/winmakase-omarchy.exe' = 'c2'; 'version.txt' = 'v2' }) ''
Changes 'the same kit, signed' '' (Kit 'signed' @{} -Signed) ''
Changes 'a crate two steps below Noren' 'crates/noren-core/src/lib.rs' $old 'noren'
Changes 'the commands' 'crates/winmakase-omarchy/src/lib.rs' $old 'commands'
Changes 'the session' 'crates/winmakase-session/src/lib.rs' $old 'session'
Changes 'a crate that all three stand on' 'crates/winmakase-paths/src/lib.rs' $old 'noren commands session'
Changes 'a crate that no program names' 'crates/something/src/lib.rs' $old 'noren shell commands session'
Changes 'a library''s version' 'Cargo.lock' $old 'noren commands session'
Changes 'the installer' 'installer/v2/pack.ps1' $old 'session'
Changes 'a crate''s own tests, texts and our scenarios' 'crates/noren-core/tests/a.rs' $old ''
Changes 'texts' 'docs/a.md' $old ''
Changes 'a file of the repository that nobody has given to a part' 'strange.txt' $old 'noren shell commands session'
Changes 'the shell' '' (Kit 'shell' @{ 'qs/bin/quickshell.exe' = 'q2' }) 'shell'
Changes 'the shell, signed beside unsigned' '' (Kit 'shell-signed' @{ 'qs/bin/quickshell.exe' = 'q2' } -Signed) 'shell'
Changes 'Omarchy''s panels' '' (Kit 'panels' @{ 'omarchy/shell/shell.qml' = 'o2' }) 'shell commands'
Changes 'Omarchy''s keys' '' (Kit 'keys' @{ 'omarchy/default/hypr/bindings.lua' = 'b2' }) 'noren shell commands'
Changes 'a licence' '' (Kit 'licence' @{ 'licences/a.txt' = 'l2' }) ''
Changes 'a file that is gone' '' (Kit 'gone' @{ 'git/usr/bin/bash.exe' = $null }) 'shell commands'
Changes 'a folder that nobody has given to a part' '' (Kit 'new' @{ 'more/new.exe' = 'n' }) 'noren shell commands session'
# Who is asked. The lines, how each stood in the gate before, and whether its own files changed since.
function L([string]$Name, [string[]]$About, [bool]$Loaded = $false) { [pscustomobject]@{ name = $Name; loaded = $Loaded; person = $false; about = $About } }
$lines = @((L 'core' @()), (L 'its' @('noren')), (L 'two' @('shell', 'noren')), (L 'other' @('shell')), (L 'other-red' @('shell')), (L 'other-red' @('shell') $true), (L 'other-new' @('shell')), (L 'other-mended' @('shell')), (L 'naming' @('whole')), (L 'not-for-it' @('shell')))
$stood = @(foreach ($x in 'core GREEN', 'its GREEN', 'two GREEN', 'other GREEN', 'other-red GREEN', 'other-red RED loaded', 'other-mended GREEN', 'naming GREEN', 'not-for-it NOT-FOR-THIS-SHELL') { $n, $v, $w = $x -split ' '; [pscustomobject]@{ scenario = $n; verdict = $v.Replace('-', ' '); loaded = $w -eq 'loaded'; person = $false } })
$r = Who-Is-Asked $lines @('noren') $stood { param($E) $E.name -eq 'other-mended' }; $is = "$(@($r.asked | ForEach-Object { "$($_.name)$($_.loaded ? ' loaded' : '') ($($_.because))" }) -join '; ') | $(@($r.spared | ForEach-Object name) -join ', ')"
$should = 'core (always); its (noren); two (noren); other-red loaded (red before); other-new (not asked before); other-mended (its test changed) | other, other-red, naming, not-for-it'
if ($is -cne $should) { $bad++; "RED   who is asked: $is`n      and it should be: $should" }
# A line about the kit's files has no such word at all, and is asked like the core.
$r = Who-Is-Asked @([pscustomobject]@{ name = 'files'; loaded = $false; person = $false }) @('noren') @([pscustomobject]@{ scenario = 'files'; verdict = 'GREEN'; loaded = $false; person = $false }) { $false }; if ("$(@($r.asked)[0].because)" -cne 'always') { $bad++; "RED   a line about the kit's files is not asked" }
$r = Who-Is-Asked $lines @() $stood { $false }; if ((@($r.asked.name) -join ' ') -cne 'core other-red other-new') { $bad++; "RED   with nothing changed: $(@($r.asked.name) -join ' ')" }
foreach ($f in [IO.Directory]::GetFiles($lab, '*', 'AllDirectories')) { [IO.File]::SetAttributes($f, 'Normal'); [IO.File]::Delete($f) }; foreach ($d in [IO.Directory]::GetDirectories($lab, '*', 'AllDirectories') | Sort-Object Length -Descending) { [IO.Directory]::Delete($d) }; [IO.Directory]::Delete($lab)
if ($bad) { "$bad not so"; exit 1 }; 'what changed, and who is asked for it: 22 cases as they should be'
