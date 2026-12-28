# For a scenario that restarts Windows in the middle, after C:\t\install\session.ps1. The rig runs it a second time from its first line, with $Part 2 and with what
# the first part gave along in $Kept. What somebody does in the evening is the first part, what they find in the morning the second.

# The left end of our bar: Omarchy's mark is a letter of the one font that setup brings, and the numbers of the workspaces are of the other.
function Save-Corner([string]$File) { $i = New-Object Drawing.Bitmap 128, 22; $g = [Drawing.Graphics]::FromImage($i); try { $g.CopyFromScreen(8, 2, 0, 0, $i.Size); $i.Save($File, [Drawing.Imaging.ImageFormat]::Png) } finally { $g.Dispose(); $i.Dispose() } }
# How many of its 2816 pixels are another colour in the second picture. The background shines through and is the same.
function Corner-Off([string]$One, [string]$Two) {
  $a = New-Object Drawing.Bitmap $One; $b = New-Object Drawing.Bitmap $Two; $n = 0
  try { foreach ($y in 0..21) { foreach ($x in 0..127) { $p = $a.GetPixel($x, $y); $q = $b.GetPixel($x, $y); if ([math]::Abs($p.R - $q.R) + [math]::Abs($p.G - $q.G) + [math]::Abs($p.B - $q.B) -gt 60) { $n++ } } } } finally { $a.Dispose(); $b.Dispose() }; $n
}
# Omarchy's own start covers the whole screen with one colour and its name in the middle, and stands still for a while. That is no bar.
function Has-Ink([string]$File) { $i = New-Object Drawing.Bitmap $File; $n = 0; try { $z = $i.GetPixel(0, 0); foreach ($y in 0..21) { foreach ($x in 0..127) { $p = $i.GetPixel($x, $y); if ([math]::Abs($p.R - $z.R) + [math]::Abs($p.G - $z.G) + [math]::Abs($p.B - $z.B) -gt 60) { $n++ } } } } finally { $i.Dispose() }; $n -ge 100 }
$corner = 'C:\probe\corner.png'; $same = 28 # one in a hundred
function Corner-Now { $f = "C:\probe\corner-$([guid]::NewGuid().ToString('N')).png"; Save-Corner $f; $f }

function Evening {
  Lay-Out -Bare; $names = Rig-Names; Check 'set-up: the rig''s own copies of the fonts are known to Windows until they are taken away' ($names.Count -gt 0) "$names"; Rig-Fonts; Open-Mine; New-Item -ItemType Directory -Force C:\probe | Out-Null; $r = Say-To 'setup'; Check 'setup' ($r.code -eq 0) "exit $($r.code)"
  Check 'nobody asked for it, so it is not to start at sign-in' (-not (At-SignIn)) "$(At-SignIn)"; $r = Say-To 'autostart on'; Check 'autostart on' ($r.code -eq 0 -and (At-SignIn)) "exit $($r.code), $(At-SignIn)"
  # Red here: whoever has other programs in Run waits for ours behind them. On a PC with seven it was 58 s.
  Check 'a task of the user''s own starts it, and nothing in Run does as well' ([bool](Its-Task) -and -not (In-Run)) "task: $((Its-Task).TaskName); in Run: $(In-Run)"
  Start-It 'in the evening'; Check-Up 'in the evening'; Check-Hidden 'in the evening'; $fonts = Families; Check 'both fonts are there in the evening' ($fonts -eq 'JetBrainsMono NF omarchy') $fonts
  [Desk]::SetCursorPos(960, 700) | Out-Null; $ms = Until 40 { Save-Corner $corner; Pause 1000 'at rest is what looks the same a second later'; (Has-Ink $corner) -and (Corner-Off $corner (Corner-Now)) -eq 0 }; Must 'the left end of the bar is there and at rest' ($ms -ge 0) "$ms ms"; Copy-Item $corner "$Out\corner-evening.png"; Shot 'evening'
  # In the morning no message may be there, so the count has to see one that is.
  Start-Process "$app\winmakase-session.exe" open; $ms = Until 15 { (Messages) -eq 1 -and (Message) -ne [IntPtr]::Zero }; Check 'set-up: a message that is open is counted' ($ms -ge 0) "$(Messages) after $ms ms: $(Message-Text)"; Close-Message; Until 10 { (Messages) -eq 0 } | Out-Null
  # One that has nothing to do with us starts at the sign-in too. When Windows doesn't run that one, nothing is known about ours.
  Set-ItemProperty $run RigControl 'cmd.exe /c echo ran>C:\probe\started.txt'
  # And this one before anything of the user's, as Windows waits for it: how light or dark the programs are in plain Windows.
  Set-ItemProperty HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\RunOnce RigLook 'cmd.exe /c reg.exe query HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize /v AppsUseLightTheme>C:\probe\look.txt'
  # Else the rig finds its own folders gone and puts everything in again, with the fonts for the whole machine.
  Rename-Item C:\t-away t; Rename-Item C:\git-away git; subst T: C:\t
  $script:keep = @{ boot = (Get-CimInstance Win32_OperatingSystem).LastBootUpTime.ToString('o'); edges = $edges; bar = $bar; look = $look; snaps = $snaps; lines = @(Get-Content $log).Count }
}
function Rig-Names { , @((Get-Item $rigFonts).GetValueNames() | Where-Object { $_ -match '^(JetBrainsMonoNerdFont|omarchy)' }) }
# What has to be so before anything here says something about us.
function Morning {
  $since = (Get-CimInstance Win32_OperatingSystem).LastBootUpTime; Check 'set-up: Windows was restarted' ($since -gt ([datetime]::Parse($Kept.boot)).AddSeconds(20)) "it runs since $($since.ToString('HH:mm:ss'))"
  $back = Rig-Names; Check 'set-up: the rig''s own copies of the fonts stayed away' ($back.Count -eq 0) "$back"
  $ms = Until 90 { Test-Path C:\probe\started.txt }; Remove-ItemProperty $run RigControl -ErrorAction SilentlyContinue; Check 'set-up: Windows has run what starts at the sign-in' ($ms -ge 0) "$ms ms"
}
# The record alone won't do: that of a session that Windows cut off goes on saying that it runs. A new one has written its own before it starts the bar.
function Runs { (Phase) -eq 'running' -and (Named (Ours) 'winmakase-session') -and (Named (Ours) 'quickshell') }
# What a program started by a scheduled task gets is less, and so is what whoever Windows holds back starts (the port's find on lane1's test machine).
function Ranks { @(Ours | Where-Object { $_.ProcessName -match '^(winmakase-session|winmakase-hypr|quickshell)$' } | ForEach-Object { "$($_.ProcessName) $([Rank]::Of($_.Id))" }) }
function Are-AUsers($Ranks) { @($Ranks).Count -ge 3 -and @(@($Ranks) -notmatch 'processors 8, disk 2, memory 5$').Count -eq 0 }
function Since-Evening([string]$Pattern) { @(Get-Content $log | Select-Object -Skip $Kept.lines) -match $Pattern -join ' / ' }
function Check-Letters([string]$When) {
  $fonts = Families; Check "both fonts are there $When" ($fonts -eq 'JetBrainsMono NF omarchy') $fonts; $script:off = -1
  $ms = Until 30 { $script:off = Corner-Off $corner (Corner-Now); $script:off -le $same }; Copy-Item (Corner-Now) "$Out\corner-$($When -replace ' ', '-').png"; Check "Omarchy's mark and the numbers beside it look as in the evening $When" ($ms -ge 0) "after $ms ms, $off of 2816 pixels are different"
}
