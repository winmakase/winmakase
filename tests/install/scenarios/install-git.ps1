# Setup copies bash from the Git for Windows that somebody has: what it says when there is none or an old one, and what is left when Git goes afterwards.
# Red means: somebody without Git gets half an install, or a desktop ends with the Git it came from.
# Wants a new Windows: nobody may have had Winmakase there
# Must have run: winmakase-session, winmakase-hypr, quickshell
. C:\kit\rig\session-tools.ps1
. C:\t\install\session.ps1
. C:\t\install\installer.ps1
$root = "$Local\Programs\Winmakase"
function Check-Refused([string]$When, $R, [string]$Words) {
  Check "$When, setup refuses and says how to get one" ($R.code -eq 1 -and $R.said -match $Words -and $R.said -match 'winget install Git\.Git') "exit $($R.code): $($R.said)"
  $now = @(Get-ChildItem $app -Recurse -File).Count; Check "$When, nothing has changed" ($now -eq $files -and -not (Test-Path $data) -and -not (Test-Path "$links\Start Winmakase.lnk")) "$now files of $files, $(Left-In $data)"
}
function Check-Installer([string]$When, [string]$Words) {
  $log = "$Out\installer-$($When -replace ' ', '-').log"; $r = Run-It $exe "/SP- $quiet /LOG=$log"; $said = [IO.File]::ReadAllText($log)
  Check "$When, the installer says so and installs nothing" ($r.code -eq 1 -and $said -match $Words -and -not (Test-Path $root) -and -not (Test-Path "HKCU:\$appKey")) "exit $($r.code) after $($r.seconds) s, $(Left-In $root)"
}
try {
  Check 'set-up: nobody has had Winmakase here' (-not (Test-Path $root) -and -not (Test-Path $data)) (Left-In $root, $data)
  Rig-Fonts; Open-Mine; New-Item -ItemType Directory -Force C:\old | Out-Null; if (-not (Make-Installer)[-1]) { return }
  $zip = Get-Item "$zips\winmakase-*.zip" | Select-Object -First 1; $script:app = $script:folder = "$env:USERPROFILE\$($zip.BaseName)"; $script:cli = "$app\winmakase.exe"; New-Item -ItemType Directory $app | Out-Null; C:\Windows\System32\tar.exe -xf $zip.FullName -C $app
  $files = @(Get-ChildItem $app -Recurse -File).Count; subst T: /d | Out-Null; Rename-Item C:\t t-away; Rename-Item C:\git git-away
  Check 'the package has no bash of its own' (-not (Test-Path "$app\git\usr\bin\bash.exe")) "$((Get-ChildItem "$app\git" -Recurse -File | ForEach-Object Name) -join ' ')"

  $forAll, $forOne | Remove-Item; Check-Refused 'without Git' (Say-To 'setup') 'this PC has none'; Check-Installer 'without Git' 'this PC has none'
  Git-Is $forAll 'C:\git-away' '2.9.3'; Check-Refused 'with an old Git' (Say-To 'setup') '2\.9\.3'; Check-Installer 'with an old Git' '2\.9\.3'; Remove-Item $forAll
  # scoop writes nothing into the registry, and its git is a small program that starts the real one. This one answers as that does.
  New-Item -ItemType Directory C:\shims | Out-Null; Add-Type -TypeDefinition 'public static class Shim { public static void Main(string[] a) { System.Console.WriteLine(a[0] == "--version" ? "git version 2.99.1.windows.1" : "C:/git-away/ucrt64/libexec/git-core"); } }' -OutputAssembly C:\shims\git.exe -OutputType ConsoleApplication
  $path = $env:PATH; $env:PATH = "C:\shims;$path"; try { $said = (& $cli git find 2>&1 | Out-String).Trim() } finally { $env:PATH = $path }; Check 'one that only the PATH leads to is found' ($said -match '^Git for Windows 2\.99\.1\.windows\.1, in C:.git-away$') $said

  # From here on it is the oldest that setup takes, in every scenario else the one that we build with.
  New-Item -ItemType Directory C:\oldest | Out-Null; C:\Windows\System32\tar.exe -xf C:\t-away\install\git-2.42.0.2.zip -C C:\oldest; Git-Is $forAll 'C:\oldest' '2.42.0.2'; $r = Say-To 'setup'; $copied = @(Get-Content "$app\git\copied.txt" -ErrorAction SilentlyContinue)
  Check 'with Git, setup copies bash' ($r.code -eq 0 -and $copied.Count -gt 150 -and (Test-Path "$app\git\usr\bin\bash.exe")) "exit $($r.code) after $($r.seconds) s, $($copied[0]), $($copied.Count - 1) files"
  Rename-Item C:\oldest gone; $r = Say-To 'start'; Check 'with Git gone it starts' ($r.code -eq 0) "exit $($r.code) after $($r.seconds) s"; Check-Up 'with Git gone'; Check-Keys 'with Git gone'; Check-Bash 'with the oldest Git'
  $s = Say-To 'status'; Check 'status says where bash is from' ($s.said -match "bash: from Git for Windows $([regex]::Escape($copied[0]))") $s.said
  $r = Say-To 'setup'; Check 'a version that was set up needs no Git to be set up once more' ($r.code -eq 0) "exit $($r.code) after $($r.seconds) s"
  Rename-Item C:\gone oldest; $r = Say-To 'git'; Check 'bash is not copied again under a session' ($r.code -eq 1 -and $r.said -match 'winmakase stop') "exit $($r.code): $($r.said)"
  $r = Say-To 'stop'; Check 'stop' ($r.code -eq 0) "exit $($r.code)"; Check-Back 'after it'; $r = Say-To 'git'; Check 'and it is without one' ($r.code -eq 0) "exit $($r.code) after $($r.seconds) s: $($r.said)"
  [IO.File]::Delete("$app\git\usr\bin\perl.exe"); $r = Say-To 'setup'; Check 'setup brings back what a virus scanner took' ($r.code -eq 0 -and (Test-Path "$app\git\usr\bin\perl.exe")) "exit $($r.code) after $($r.seconds) s"
  $r = Say-To 'remove --everything'; Check 'removed, with everything' ($r.code -eq 0 -and -not (Test-Path $data)) "exit $($r.code)"
} finally { Take-Away; Rig-Fonts -Back; Clean-Up }
