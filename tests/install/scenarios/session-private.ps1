# Nobody else can change what runs as somebody, or what tells it what to do. In C:\Apps, where Windows lets every account of the PC write into a new folder, with a second user who tries it.
# That she can't read his copies is in cmds-clipboard.
# Red means: another user of the PC leaves a program or a line of config there that runs as somebody else.
# Must have run: winmakase-session, winmakase-hypr, quickshell
. C:\kit\rig\session-tools.ps1
. C:\t\install\uma.ps1
# The other way round from install, so that Say-To and the windows are his.
. C:\t\install\session.ps1 -Local 'C:\Apps'
$was = $env:LOCALAPPDATA; $first = $Local; $kept = "$data\home\.local\state\omarchy"; $history = "$kept\clipboard-history.json"
# Whether she can write into a folder of his, and read a file of his.
function She([string]$What, [string]$Path) { $line = if ($What -eq 'writes') { "[IO.File]::WriteAllText('$Path\hers.txt', 'hers')" } else { "[IO.File]::OpenRead('$Path').Close()" }; (As-Uma "try { $line; 'she can' } catch { 'refused: ' + `$_.Exception.InnerException.GetType().Name }").said.Trim() }
# By Windows' own tool: who is in the list of a file or folder.
function Who([string]$Path) { @(icacls $Path | Select-String '([^\\\s]+|\w+ \w+):\(' | ForEach-Object { ($_.Line.Replace($Path, '').Trim() -split ':\(')[0] }) | Sort-Object -Unique }
try {
  Bring-Uma; Lay-Out; $env:LOCALAPPDATA = $first; Remove-Item "$data\session.toml", "$data\config.toml", "$data\winmakase-folder.txt"; Rig-Fonts; Open-Mine
  $a = She 'writes' "$app\cmds"; Check 'set-up: before setup she can write beside his programs' ($a -eq 'she can') $a
  $r = Say-To 'start'; Check 'and so start refuses, and names who can' ($r.code -eq 1 -and $r.said -match 'Authenticated Users.* may change what is in' -and @(Ours).Count -eq 0) (($r.said -split [char]10 | Where-Object { $_ -match 'may change|may read' }) -join ' ')
  # What she could leave for him: a file beside the programs, a config that is read at the start, a link to a folder of hers.
  Set-Content "$data\winmakase-folder.txt" 'This folder belongs to Winmakase.'; New-Item -ItemType Directory -Force "$data\home\.config" | Out-Null; icacls $data /grant '*S-1-5-32-545:(OI)(CI)M' | Out-Null
  $p = (As-Uma "New-Item -ItemType Directory C:\Users\Public\hers, '$data\home\.config\hypr' | Out-Null; Set-Content '$data\home\.config\hypr\bindings.lua' 'error(1)'; cmd /c mklink /j $data\home\clip C:\Users\Public\hers").said; $planted = @("$app\cmds\hers.txt", "$data\home\.config\hypr\bindings.lua", "$data\home\clip")
  Check 'set-up: she has planted three things' (@($planted | Where-Object { Test-Path $_ }).Count -eq 3) ($p -replace '\s+', ' ')
  $r = Say-To 'setup --no-path'; Check 'setup keeps her out, and says so' ($r.code -eq 0 -and $r.said -match 'could change the programs, and no longer can') (($r.said -split [char]10 | Where-Object { $_ -match 'could|winmakase:|keeps|deleted|moved' }) -join ' ')
  $list = @(Get-ChildItem "$data\set-aside" -Recurse -Filter list.txt -ErrorAction SilentlyContinue | Get-Content) -join '; '; $still = @($planted | Where-Object { (Test-Path $_) -and ((Test-Path $_ -PathType Container) -or (Get-Content $_ -Raw) -match 'hers|error\(1\)') })
  Check 'nothing of hers is where it would be run or read, and it says where it is' ($still.Count -eq 0 -and $list -match "hypr\t$uma\thome\\\.config\\hypr" -and $r.said -match 'nothing reads it' -and (Test-Path C:\Users\Public\hers)) "still there: $($still -join ' '), the list: $list"
  $a = She 'writes' "$app\cmds"; $b = She 'writes' $app; $c = She 'writes' "$data\home"; $d = She 'reads' "$data\session.toml"; Check 'she can neither write nor read there now' (@($a, $b, $c, $d) -notcontains 'she can' -and $a -match 'refused') "$a; $b; $c; $d"
  $w = foreach ($p in $app, "$app\cmds", "$app\winmakase.exe", $data, "$data\home", "$data\session.toml") { (Who $p) -join ',' }; Check 'three have rights, by Windows'' own tool' (@($w | Where-Object { @($_ -split ',').Count -ne 3 }).Count -eq 0) ($w -join ' / ')
  Start-It 'in a private folder'; Check-Up 'in a private folder'; End-It 'in a private folder'

  # Somebody opens it up again.
  icacls "$app\omarchy\bin" /grant '*S-1-5-32-545:(OI)(CI)M' | Out-Null; $r = Say-To 'start'; Check 'who can change a program is named, and it does not start' ($r.code -eq 1 -and $r.said -match 'Users may change what is in' -and @(Ours).Count -eq 0) (($r.said -split [char]10 | Where-Object { $_ -match 'may change' }) -join ' ')
  $r = Say-To 'autostart on'
  Check 'a writable program child prevents registration' ($r.code -eq 1 -and $r.said -match 'Users may change what is in' -and !(At-SignIn)) $r.said
  $r = Say-To 'setup --no-path'; $a = She 'writes' "$app\omarchy\bin"; Check 'setup closes it again' ($r.code -eq 0 -and $a -match 'refused') "exit $($r.code), $a"
  # A link beside the programs may not lead out.
  New-Item -ItemType Junction "$app\cmds\out" -Target C:\Windows\Fonts | Out-Null
  $r = Say-To 'start'
  Check 'one beside the programs that leads out is refused' ($r.code -eq 1 -and $r.said -match 'leads out of' -and @(Ours).Count -eq 0) $r.said
  $r = Say-To 'autostart on'
  Check 'a program link leading out prevents registration' ($r.code -eq 1 -and $r.said -match 'leads out of' -and !(At-SignIn)) $r.said
  [IO.Directory]::Delete("$app\cmds\out")

  # The list of what to delete has to be his alone.
  Keep-Logs; icacls "$data\state" /grant '*S-1-5-32-545:(OI)(CI)M' | Out-Null; $r = Say-To 'remove'; Check 'remove goes by no list that others can change' ($r.code -ne 0 -and $r.said -match 'may change the list' -and (Test-Path "$data\state\setup.json")) (($r.said -replace '\s+', ' ').Trim()); $r = Say-To 'setup --no-path'

  # What the person copied goes, and what they made stays.
  Set-Content "$data\home\mine.txt" 'mine'; New-Item -ItemType Directory -Force "$kept\clipboard-images" | Out-Null; Set-Content "$kept\clipboard-images\a.png" 'a picture'; Set-Content $history '[]'; $r = Say-To 'remove'; $left = @(Get-ChildItem $kept -Force -ErrorAction SilentlyContinue | Where-Object { $_.Name -match '^(clipboard|notifications)' }).Name
  Check 'remove deletes the copies and the notifications, and keeps the home' ($r.code -eq 0 -and -not $left -and (Test-Path "$data\home\mine.txt")) "exit $($r.code), left: $left"
} finally { End-Uma; $env:LOCALAPPDATA = $was; Rig-Fonts -Back; Clean-Up }
