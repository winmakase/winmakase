# The one-button installer for somebody without administrator rights, at 150 percent as most laptops have it, with a space in the name of the user's folder, in a session of their own that
# Windows itself signed them in to. Part 1 makes the account, and Windows is restarted into it.
# Red means: somebody without administrator rights is asked for a password, gets a session that doesn't work, or, once it is uninstalled, has lost a file or their PATH or keeps something of ours in Windows.
# Takes long: a real account signs in, and Windows lays things into it for a while
# Must have run: winmakase-session, winmakase-hypr, quickshell
. C:\kit\rig\session-tools.ps1
. C:\t\install\session.ps1
. C:\t\install\installer.ps1
$who = 'Pat Smith'; $percent = 150
Add-Type -Namespace W -Name Dpi -MemberDefinition '[DllImport("user32")] public static extern uint GetDpiForSystem();'
$root = "$Local\Programs\Winmakase"
# What part 1 does. $her has what part 2 needs and the word to sign her in with, and nothing when the installer couldn't be made.
function New-Her {
  if (-not (Make-Installer)[-1]) { return }; Rig-Fonts
  $public = 'C:\Users\Public\winmakase'; New-Item -ItemType Directory -Force $public | Out-Null; Copy-Item $exe $public
  # Else the first sign-in of a new account shows a page of Microsoft's questions over everything.
  $k = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\OOBE'; New-Item -Force $k | Out-Null; Set-ItemProperty $k DisablePrivacyExperience 1 -Type DWord
  # A new account is a copy of this one, so that is where a scaling can be set before its first sign-in.
  reg load HKU\new C:\Users\Default\NTUSER.DAT | Out-Null; reg add 'HKU\new\Control Panel\Desktop' /v LogPixels /t REG_DWORD /d ([int]($percent * 0.96)) /f | Out-Null; reg add 'HKU\new\Control Panel\Desktop' /v Win8DpiScaling /t REG_DWORD /d 1 /f | Out-Null; reg unload HKU\new | Out-Null; if ($LASTEXITCODE) { throw 'NOT A RESULT: the hive of new accounts stayed loaded' }
  # An account of this machine alone, which is thrown away after the turn. Nobody ever sees the word.
  $word = [guid]::NewGuid().ToString('N') + 'aA1!'; New-LocalUser -Name $who -Password (ConvertTo-SecureString $word -AsPlainText -Force) -PasswordNeverExpires | Out-Null; Add-LocalGroupMember -SID S-1-5-32-545 -Member $who
  $script:her = @{ keep = @{ exe = "$public\$(Split-Path $exe -Leaf)" }; word = $word }
}
# Part 2, in her own session.
function Her-Session { try {
  $me = [Security.Principal.WindowsIdentity]::GetCurrent(); $admin = @($me.Groups | ForEach-Object Value) -contains 'S-1-5-32-544'
  Check 'set-up: an ordinary user is signed in, and no administrator' ($me.Name -like "*\$who" -and -not $admin) "$($me.Name), one of the administrators: $admin"
  $ms = Until 180 { (Taskbar-Of) -and (Taskbar-Seen) }; $now = [W.Dpi]::GetDpiForSystem() / 0.96; Check "set-up: Windows shows its taskbar, at $percent percent" ($ms -ge 0 -and $now -eq $percent -and (Edges) -match " $([int](48 * $percent / 100))$") "$ms ms, $now percent, edges $(Edges)"; Check 'set-up: the rig''s own copies of the fonts stayed away' (-not (Families)) (Families)
  # Windows goes on laying things into a new account for a while, and opens Start over everything at its first sign-in.
  $script:before = Traces; $ms = Until 180 { $was = $before; Pause 10000 'done is what stays the same this long'; $script:before = Traces; -not (Compare-Object $was $before) }; Check 'set-up: Windows has done with the new account' ($ms -ge 0) "$ms ms, $($before.Count) things"
  # A quoted entry with a semicolon in it, an empty one, variables, a letter that isn't English, and more than the 2047 characters that Windows' own page for it took for long.
  $q = [char]34; Set-Path 'ExpandString' (@('%USERPROFILE%\AppData\Local\Microsoft\WindowsApps', "$($q)C:\Program Files\one; two$q", '', '%NOT_THERE%\bin', "C:\Jos$([char]0xE9)") + @(1..150 | ForEach-Object { "C:\folder number $_" }) + '' -join ';'); $path = Raw-Path; $script:before = Traces
  # Start may still be open then. Escape doesn't close it, a click beside it does (restart-user-1225-011746).
  if ((Say-Front (Front)) -match '^(SearchHost|StartMenuExperienceHost)') { Click ([int]((Width) * 0.85)) 900; Until 5 { (Say-Front (Front)) -notmatch '^(SearchHost|StartMenuExperienceHost)' } | Out-Null; Note 'Start was open, and a click beside it' "has in front now: $(Say-Front (Front))" }; Open-Mine

  # As winget runs it, and without the two things that Omarchy keeps and asks for.
  $r = Run-It $Kept.exe "/SP- $quiet /BY=winget /MERGETASKS=`"!clipboard,!weather`" /LOG=$Out\install.log"; Check 'it installs without an administrator' ($r.code -eq 0 -and (Test-Path $cli)) "exit $($r.code) after $($r.seconds) s"
  $a = Get-ItemProperty "HKCU:\$appKey" -ErrorAction SilentlyContinue; Check 'it is in this user''s list of apps, and not in the machine''s' ($a.DisplayName -eq 'Winmakase' -and -not (Test-Path "HKLM:\$appKey")) "$($a.DisplayName) $($a.DisplayVersion)"
  $u = (Say-To 'update').said; $b = "$((Say-To 'clipboard').said.Trim()) $((Say-To 'weather').said.Trim())"; Check 'it knows that winget brought it, and has no clipboard history and no weather, as asked' ($u -match 'winget upgrade --id' -and $b -eq 'off off') "$b; $($u -replace '\s+', ' ')"
  Check 'winmakase is on the PATH, which had an entry of every odd kind' ((Raw-Path) -cne $path -and (In-Terminal 'winmakase version') -match 'winmakase \d') "$($path.Length) characters, now $((Raw-Path).Length)"
  $l = Compare-Traces $script:before (Traces); Check 'set-up: what it brought is seen by the look that is for after it is gone' (-not $l.clean -and $l.said -match 'Uninstall|Winmakase') $l.said
  # Opens and Closes wait for the shell's own timings.
  Add-Content "$data\session.toml" 'profile = true'
  $r = Say-To 'check'; Check 'check says yes, that every file is as it was packed, and nothing of an administrator' ($r.code -eq 0 -and $r.said -match 'every file is as it was packed' -and $r.said -notmatch $runsAsAdmin) (($r.said -split [char]10 | Where-Object { $_ -match '^  (NO|note)|packed' }) -join ' ')
  Start-It 'as an ordinary user'; Check-Up 'as an ordinary user'; Check-Hidden 'as an ordinary user'; $fonts = Families; Check 'both fonts are there' ($fonts -eq 'JetBrainsMono NF omarchy') $fonts; Check 'the bar is as high as the scaling asks' ([math]::Abs((Strip) - 26 * $percent / 100) -le 1) "$(Strip) px"; Shot 'started'; Opens 'the menu' { Chord $super, 0x20 }; Shot 'menu'; Closes 'the menu' { Keys '{ESC}' }
  Check-Keys 'as an ordinary user'
  $n = @(Get-Process charmap).Count
  Opens 'the menu again' { Chord $super, 0x20 }; Opens 'the launcher' { Keys '{ENTER}' }; Shot 'launcher'; Keys 'character map'; Pause 500 'a person reads the line that is left'; Shot 'launcher-typed'; Keys '{ENTER}'
  $ms = Until 10 { @(Get-Process charmap).Count -gt $n }; Check 'the launcher finds a program and starts it' ($ms -ge 0) "$ms ms"
  # What the uninstall leaves of it is asked at the end, with everything else.
  $r = Say-To 'autostart on'; Check 'she may have it start when she signs in, by a task of her own' ($r.code -eq 0 -and [bool](Its-Task) -and -not (In-Run)) "exit $($r.code); $(At-SignIn); $($r.said -replace '\s+', ' ')"
  End-It 'as an ordinary user'

  Start-It 'to be uninstalled while it runs'; Set-Content "$data\home\mine.txt" 'mine'; $u = Quiet-Line; $r = Run-It $u[0] "$($u[1]) /LOG=$Out\uninstall.log"; $ms = Until 20 { -not (Test-Path $root) }
  Check 'it uninstalls out of the running session' ($r.code -eq 0 -and -not (Test-Path "HKCU:\$appKey") -and -not (Test-Path $root)) "exit $($r.code) after $($r.seconds) s and $ms ms; $(Left-In $root)"; $names = @(Get-ChildItem $data -ErrorAction SilentlyContinue).Name -join ' '; Check 'their own files stay, and nothing else' ((Test-Path "$data\home\mine.txt") -and $names -eq 'home winmakase-folder.txt') $names
  Check 'the edges and the taskbar are as they were' ((Until 5 { (Edges) -eq $edges -and [Outside]::Taskbar() -eq $bar }) -ge 0) "$(Edges), before $edges; taskbar $([Outside]::Taskbar()), before $bar"
  Next-SignIn; $l = Compare-Traces $script:before (Traces | Where-Object { $_ -ne $data }); Check 'and Windows is as it was' $l.clean $l.said; Check 'the PATH too, to the letter' ((Raw-Path) -ceq $path) "$($path.Length) characters, now $((Raw-Path).Length)"; Shot 'gone'
} finally { Take-Away; Clean-Up } }
if ($Part -eq 1) { New-Her | Out-Host; if ($her) { Restart-Windows $her.keep -As $who -Password $her.word } } else { Her-Session }
