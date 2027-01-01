# What most people do for a new version: they run its installer over the one they have, while Winmakase runs. The one before is the public installer in zip-before, as it was given out.
# Runs 2 times: the clipboard status reply was lost once after the Dogfood 6 upgrade
# Wants a new Windows: each upgrade starts with a clean guest
# Takes long: an installer is made for a try, and a session of each version runs
# Red means: after the new installer the old version still runs or comes up at the next start, something its user had changed is back as it was at first, or the old one can't be gone back to
# Must have run: winmakase-session, winmakase-hypr, quickshell
# Other builds: the kit before runs until the new one starts
. C:\kit\rig\session-tools.ps1
. C:\t\install\session.ps1
. C:\t\install\installer.ps1
$root = "$Local\Programs\Winmakase"
function Be([string]$Version) { $script:app = $script:folder = "$root\$Version"; $script:cli = "$app\winmakase.exe" }
function Runs-Now { (Strip) -gt 0 -and (Named (Ours) 'winmakase-session') -and (Named (Ours) 'quickshell') -and (Phase) -eq 'running' }
function Choices { "$((Say-To 'clipboard').said) $((Say-To 'weather').said) sign-in: $(At-SignIn)".Trim() -replace '\s+', ' ' }
try {
  Rig-Fonts; Open-Mine; New-Item -ItemType Directory -Force C:\old | Out-Null; if (-not (Make-Installer)[-1]) { return }
  $new = $exe; $old = @(Get-Item C:\t\install\zip-before\winmakase-*-setup.exe -ErrorAction SilentlyContinue | ForEach-Object { Copy-Item $_.FullName C:\old -PassThru })
  Must 'set-up: there is one installer of the version before' ($old.Count -eq 1 -and $old[0].Name -match '^winmakase-(\d+\.\d+\.\d+)-setup\.exe$') "$($old.Name -join ', ')"; $was = $Matches[1]; $old = $old[0].FullName
  Note 'the version before' "$was, $((Get-FileHash $old).Hash), signed by $(Signer $old)"
  subst T: /d | Out-Null; Rename-Item C:\t t-away; Rename-Item C:\git git-away; $before = Traces

  # Three choices of the first page, and each of them the other way afterwards, as somebody changes them later on.
  $r = Run-It $old "/SP- $quiet /MERGETASKS=`"signin,!weather`" /LOG=$Out\install-before.log"; Be $was; Must 'set-up: the version before is installed' ($r.code -eq 0 -and (Test-Path $cli)) "exit $($r.code) after $($r.seconds) s; $(Choices)"
  foreach ($c in 'autostart off', 'weather on', 'clipboard off') { $r = Say-To $c; Check "set-up: $c" ($r.code -eq 0) "exit $($r.code)" }
  $chosen = Choices; Start-It 'the version before'; Check-Up 'on the version before'; $at = Spread; $ran = (Rec).keeper.id

  $script:exe = $new; Enter-Alone
  Check 'the version that runs goes on while the new one is installed' ((Rec).keeper.id -eq $ran -and (Phase) -eq 'running') "keeper $ran before, $((Rec).keeper.id) now, $(Phase)"
  Keys '{ENTER}'; Be $kitVersion; $ms = Until 90 { (Runs-Now) -and -not (Running-From "$root\$was") }
  # Red here: somebody has run the new installer, and has the old version until they sign out, or none.
  Check 'the last Enter has the new version running, and nothing of the one before' ($ms -ge 0) "after $ms ms: $(Ids (Ours)); of the one before: $(Ids (Running-From "$root\$was")); $(Phase)"; Check-Up 'on the new version'; Check-Kept $at 'after the installer'; Shot 'after'
  $now = Choices; Check 'what was chosen since the first install is as it was' ($now -ceq $chosen) "$now; before: $chosen"
  $a = Get-ItemProperty "HKCU:\$appKey" -ErrorAction SilentlyContinue; $leads = (New-Object -ComObject WScript.Shell).CreateShortcut("$links\Start Winmakase.lnk").TargetPath; $says = (In-Terminal 'winmakase update') -replace '\s+', ' '
  Check 'Windows'' list of apps, the Start menu and a new terminal have the new one' ($a.DisplayVersion -eq $kitVersion -and $leads -like "$app\*" -and $says -like "*$app*") "$($a.DisplayVersion); $leads; $says"; End-It 'the new version'

  $said = In-Terminal 'winmakase back'; $code = $LASTEXITCODE; Be $was; Check 'winmakase back has the version before, which the installer left there' ($code -eq 0 -and (Test-Path $cli)) "exit $code, $($said.Trim() -replace '\s+', ' ')"
  Start-It 'the version before, once more'; Check 'and it runs' ([bool](Runs-Now)) "$(Ids (Ours)), $(Phase)"
  # Red here: whoever went back and then takes Winmakase off their PC keeps one of the two.
  $u = Quiet-Line; $r = Run-It $u[0] "$($u[1]) /EVERYTHING /LOG=$Out\uninstall.log"; $ms = Until 20 { -not (Test-Path $root) }; Check 'uninstalled out of the running session, with both versions and everything' ($r.code -eq 0 -and -not (Test-Path $root) -and -not (Test-Path $data)) "exit $($r.code) after $($r.seconds) s and $ms ms; $(Left-In $root, $data)"
  $see = @([Desk]::Visible() | ForEach-Object Handle); $gone = @($mine | Where-Object { $_ -notin $see -or (Is-Away $_) }); $ms = Until 5 { (Edges) -eq $edges -and [Outside]::Taskbar() -eq $bar }; $left = @(Running-From $root)
  Check 'and leaves plain Windows: nothing of ours runs, each window is in sight, the taskbar is back' ($left.Count -eq 0 -and $gone.Count -eq 0 -and $ms -ge 0) "$(Ids $left); hidden: $gone; $(Edges), before $edges; taskbar $([Outside]::Taskbar()), before $bar"
  Next-SignIn; $l = Compare-Traces $before (Traces); Check 'and Windows is as it was' $l.clean $l.said
} finally { Take-Away; $script:app = $root; Rig-Fonts -Back; Clean-Up }
