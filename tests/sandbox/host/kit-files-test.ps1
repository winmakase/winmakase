#Requires -Version 7
# What the gate says of a kit's files, on small programs that are made here with and without what it asks for.  pwsh -File tests/sandbox/host/kit-files-test.ps1
$ErrorActionPreference = 'Stop'; . "$PSScriptRoot/kit-files.ps1"; $kit = "$([IO.Path]::GetTempPath())kit-files-$PID"; $bad = 0; $n = 0
function Made([string]$Name, [string]$Says, [string[]]$More = @(), [string]$Text = 'x') {
  $exe = "$kit/$Name"; $null = [IO.Directory]::CreateDirectory((Split-Path $exe)); $src = "$exe.cs"; [IO.File]::WriteAllText($src, "using System.Reflection; $Says static class P { static void Main() { System.Console.Write(`"$Text`"); } }")
  $out = & "$env:WINDIR/Microsoft.NET/Framework64/v4.0.30319/csc.exe" /nologo @More "/out:$($exe.Replace('/', '\'))" $src.Replace('/', '\'); if ($LASTEXITCODE) { throw "$Name did not compile: $out" }; [IO.File]::Delete($src)
}
function Is([string]$Line, [string[]]$Want, [int]$Looked) {
  $script:n++; $j = Judge-Files $Line $kit $parts @('Users\somebody', 'D:/work'); $missing = @($Want | Where-Object { $w = $_; -not @($j.wrong | Where-Object { $_ -match $w }) })
  if ($missing -or @($j.wrong).Count -ne $Want.Count -or $j.looked.Count -ne $Looked) { $script:bad++; "RED   '$Line' says '$($j.wrong -join ' | ')' of $($j.looked.Count), and it should be '$($Want -join ' | ')' of $Looked" }
}
$parts = "$([IO.Path]::GetTempPath())kit-files-$PID-parts.txt"; [IO.File]::WriteAllLines($parts, @('# part | version | licence | texts | source | owed | in git | its programs', 'Winmakase | 1 | MIT | a.txt | here | |', "Omarchy's speed test | 0.2.4 | MIT | b.txt | there | | | cmds/speed.exe by Emir Beganovic, omarchy-speedtest"))
$his = '[assembly: AssemblyCompany("Emir Beganovic"), AssemblyProduct("omarchy-speedtest"), AssemblyTitle("A speed test"), AssemblyFileVersion("0.2.4.0"), AssemblyInformationalVersion("0.2.4+d1115fc1440b")]'
$ours = '[assembly: AssemblyCompany("Winmakase"), AssemblyProduct("Winmakase"), AssemblyTitle("A test"), AssemblyFileVersion("0.1.18.0"), AssemblyInformationalVersion("0.1.18+0123456789ab")]'
try {
  Made 'ours.exe' $ours; Made 'git/usr/bin/theirs.exe' '[assembly: AssemblyCompany("Somebody"), AssemblyTitle("Theirs")]' @() 'ReadProcessMemory'
  [IO.File]::WriteAllText("$kit/version.txt", '0.1.18 0123456789ab')
  Is 'install: every program says who made it, except git' @() 1
  Is 'install: every program says who made it' @('^git/usr/bin/theirs\.exe: its maker is ''Somebody''') 2
  Is 'tiler: no program has ReadProcessMemory, except git/usr/bin/theirs.exe' @() 1
  Is 'tiler: no program has ReadProcessMemory' @('^git/usr/bin/theirs\.exe has ReadProcessMemory$') 2
  Made 'new/built.exe' $ours @() 'C:\\\\Users\\\\Somebody\\\\x'; [IO.File]::WriteAllText("$kit/new/note.txt", 'from d:/work/x and D:\work\y'); $two = @('^new/built\.exe has Users\\somebody 1 times$', '^new/note\.txt has D:/work 2 times$')
  $line = 'install: no file has a path of the PC it was built on'; Is $line $two 5; Is "$line, except new" @() 3; $n++; if (-not $(try { $null = Judge-Files $line $kit $parts } catch { "$_" })) { $bad++; 'RED   it judges paths that nobody named' }; [IO.File]::Delete("$kit/new/built.exe"); [IO.File]::Delete("$kit/new/note.txt")
  Made 'new/silent.exe' ''; Made 'new/no-rights.exe' $ours @('/nowin32manifest'); Made 'new/dirty.exe' $ours.Replace('+0123456789ab', '-dirty')
  Is 'install: every program says who made it, except git' @('^new/silent\.exe: its maker', '^new/no-rights\.exe: it does not ask for the rights', '^new/dirty\.exe: its product''s version is ''0\.1\.18-dirty''') 4
  foreach ($f in 'silent', 'no-rights', 'dirty') { [IO.File]::Delete("$kit/new/$f.exe") }
  # Somebody else's program says whose it is by the list of parts, word for word, and ours says that it is ours.
  Made 'cmds/speed.exe' $his; Is 'install: every program says who made it, except git' @() 2
  Made 'cmds/speed.exe' $ours; Is 'install: every program says who made it, except git' @('^cmds/speed\.exe: its maker is ''Winmakase'' and by the list of parts ''Emir Beganovic'', its product is ''Winmakase'' and by the list of parts ''omarchy-speedtest''$') 2
  Made 'cmds/speed.exe' $his.Replace('Beganovic', 'B.'); Is 'install: every program says who made it, except git' @('^cmds/speed\.exe: its maker is ''Emir B\.'' and by the list of parts ''Emir Beganovic''$') 2; [IO.File]::Delete("$kit/cmds/speed.exe")
  Made 'cmds/mine.exe' $his; Is 'install: every program says who made it, except git' @('^cmds/mine\.exe: its maker is ''Emir Beganovic'' and it should be ''Winmakase'', as no part in the list names this program, its product is ''omarchy-speedtest'' and it should be ''Winmakase''$') 2; [IO.File]::Delete("$kit/cmds/mine.exe")
  $n++; if ($null -ne (Judge-Files 'rig: shell -Loaded on sandbox' $kit)) { $bad++; 'RED   it took a scenario for a line about files' }
  # A release and a dogfood build can have the same numeric version. One stale executable must fail in either direction.
  $line = 'rig: every program says who made it, except git'
  $dog = $ours.Replace('0.1.18+', '0.1.18-dogfood+')
  Made 'tools/fc-match.exe' $ours.Replace('+0123456789ab', '')
  [IO.File]::WriteAllText("$kit/version.txt", '0.1.18')
  Is $line @('^version\.txt: missing or invalid') 2
  [IO.File]::WriteAllText("$kit/version.txt", '0.1.18 0123456789ab')
  Is $line @() 2
  Made 'ours.exe' $dog
  Is $line @('^ours\.exe: its product''s version is ''0\.1\.18-dogfood\+0123456789ab''') 2
  [IO.File]::WriteAllText("$kit/version.txt", '0.1.18-dogfood 0123456789ab')
  Is $line @('^tools/fc-match\.exe: its product''s version is ''0\.1\.18''') 2
  Made 'tools/fc-match.exe' $dog.Replace('+0123456789ab', '')
  Is $line @() 2
  Made 'ours.exe' $ours
  Is $line @('^ours\.exe: its product''s version is ''0\.1\.18\+0123456789ab''') 2
  Made 'ours.exe' $dog.Replace('0123456789ab', '0123456789ac')
  Is $line @('^ours\.exe: its product''s version is ''0\.1\.18-dogfood\+0123456789ac''') 2
  Made 'ours.exe' $dog.Replace('0.1.18.0', '0.1.17.0')
  Is $line @('^ours\.exe: its version is ''0\.1\.17\.0''') 2
} finally { foreach ($f in [IO.Directory]::GetFiles($kit, '*', 'AllDirectories')) { [IO.File]::Delete($f) }; foreach ($d in [IO.Directory]::GetDirectories($kit, '*', 'AllDirectories') | Sort-Object Length -Descending) { [IO.Directory]::Delete($d) }; [IO.Directory]::Delete($kit); [IO.File]::Delete($parts) }
if ($bad) { "$bad not so"; exit 1 }; "what the gate says of a kit's files: $n cases as they should be"
