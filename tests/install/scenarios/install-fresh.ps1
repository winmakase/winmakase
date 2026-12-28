# The installer with Enter alone, then the zip with setup and start. Only the installer run opts into timings, after checking the file.
# The zip run chooses nothing. What a scenario prepares it doesn't test: until 2026-12-24 all of them set the tiler,
# and nobody saw that a first start asked for one that the package didn't have.
# Takes long: it is installed twice, by the installer and out of the zip, with a third install in between that fails on purpose
# Red means: the first thing a stranger does with Winmakase doesn't work, or an install or uninstall that failed says that all is well.
# Wants a new Windows: nobody may have had Winmakase there
# Must have run: winmakase-session, winmakase-hypr, quickshell
. C:\kit\rig\session-tools.ps1
. C:\t\install\session.ps1
. C:\t\install\installer.ps1
$root = "$Local\Programs\Winmakase"
function Say-Settings([string]$When) { Note "the settings $When, as setup wrote them" "$(((Get-Content "$data\session.toml" -ErrorAction SilentlyContinue) -match '^\w') -join ', '); a config.toml: $(Test-Path "$data\config.toml")" }
# The first background of Omarchy's first theme, where no window is: an empty workspace, below the bar, as eight by five patches of colour. What they
# should be was taken from the file, 5120 x 2880, cut to this screen of 1918 x 1066 as Omarchy cuts it, with Windows' own reader and not with Qt's. A
# picture that is not drawn leaves one plain colour, whether it is the theme's or that of a window in front.
$liftoff = '613082 6c328b 863185 963482 a8447e cf4a73 f1526a bf496a 993c80 ac477f b84676 af4470 d75165 ff7d59 9d5070 7e3369 723170 89356d e56565 d46c5e ec7a59 cc5f62 722c69 ca635f 271646 4b2259 873552 a45557 c36357 5e205b 7d2b4d ce6353 2d1443 461b44 41173d 551f42 541b41 591f3f 521f3b 5b213b'.Split(' ')
function Check-Picture([string]$When) {
  $to = { param($n) [Desk]::Request($hyprPipe, "dispatch hl.dsp.focus({ workspace = $n })") | Out-Null; Until 5 { [Desk]::Request($hyprPipe, 'j/activeworkspace') -match "`"id`":\s*$n\b" } | Out-Null }; & $to 8
  $s = [Desk]::Screen()[0]; $wide = $s.R - $s.L; $high = $s.B - $s.T; $script:off = @(); $script:got = @()
  # A change of workspace has its film, so it is looked at until it is right.
  $ms = Until 10 { $script:off, $script:got = Patches; $off[20] -lt 8 -and $off[35] -lt 25 }; Shot "background-$($When -replace ' ', '-')"
  Check "the theme's first background is on the screen $When" ((Background) -eq '0-liftoff.webp' -and $ms -ge 0) "after $ms ms; Omarchy has $(Background); patches are off by $([int]$off[20]) of 255 in the middle, $([int]$off[35]) at the 36th of 40; screen $wide x $high, first patches $(($got[0..3] | ForEach-Object { '{0:x2}{1:x2}{2:x2}' -f $_.R, $_.G, $_.B }) -join ' ')"
  & $to 1
}
# How far each of the forty is off, sorted, and what they are.
function Patches {
  $i = New-Object Drawing.Bitmap $wide, $high; $g = [Drawing.Graphics]::FromImage($i); $g.CopyFromScreen($s.L, $s.T, 0, 0, $i.Size); $g.Dispose()
  $o = New-Object Drawing.Bitmap 8, 5; $g = [Drawing.Graphics]::FromImage($o); $g.InterpolationMode = 'HighQualityBicubic'; $g.PixelOffsetMode = 'HighQuality'; $g.DrawImage($i, (New-Object Drawing.Rectangle 0, 0, 8, 5), 0, 40, $wide, ($high - 40), 'Pixel'); $g.Dispose()
  $got = @(foreach ($y in 0..4) { foreach ($x in 0..7) { $o.GetPixel($x, $y) } }); $off = @(for ($n = 0; $n -lt 40; $n++) { $c = [Drawing.ColorTranslator]::FromHtml("#$($liftoff[$n])"); ([math]::Abs($c.R - $got[$n].R) + [math]::Abs($c.G - $got[$n].G) + [math]::Abs($c.B - $got[$n].B)) / 3 } ) | Sort-Object; $i.Dispose(); $o.Dispose()
  $off, $got
}
try {
  Check 'set-up: nobody has had Winmakase here' (-not (Test-Path $root) -and -not (Test-Path $data)) (Left-In $root, $data)
  Rig-Fonts; Open-Mine; New-Item -ItemType Directory -Force C:\old | Out-Null; if (-not (Make-Installer)[-1]) { return }
  $zip = Get-Item "$zips\winmakase-*.zip" | Select-Object -First 1; $mineZip = "$env:USERPROFILE\$($zip.Name)"; Copy-Item $zip.FullName $mineZip
  subst T: /d | Out-Null; Rename-Item C:\t t-away; Rename-Item C:\git git-away

  Enter-Alone; Say-Settings 'from the installer'
  $first = @(Get-Content "$data\session.toml")
  Check 'setup shows defaults without choosing them' ($first -contains '# taskbar = "hide"' -and $first -contains '# banners = "hide"' -and $first -contains '# profile = false' -and -not ($first -match '^\s*[^#\s]')) ($first -join ' ')
  Add-Content "$data\session.toml" 'profile = true'
  # Red here: Windows names nobody as the maker of what a stranger runs first, or of what takes it away again.
  if ($ready) { $who = @($exe, "$root\uninstall\unins000.exe" | ForEach-Object { Signer $_ }); Check 'the installer and the uninstaller that it leaves are signed as our programs are' (@($who | Where-Object { $_ -cne 'CN=Christopher Hynes' }).Count -eq 0) ($who -join ', ') } else { Note 'the installer''s signature' 'none, as it was made here for a try' }
  Keys '{ENTER}'; $up = Until 60 { (Strip) -gt 0 -and (Named (Ours) 'quickshell') -and (Phase) -eq 'running' }
  Check 'installed with Enter alone, it starts' ($up -ge 0) "after $up ms: $(Ids (Ours)), strip $(Strip), $(Phase)"; Check-Up 'from the installer'; Shot 'from-the-installer'; Check-Picture 'from the installer'
  # The first start did it, with the desktop gone, and a menu that somebody asked for right then came four seconds later, over what he had opened since (readme-walk-1227-122045).
  # One is left: the logo in Omarchy's start picture, which lies outside the folder that the shell compiles.
  $l = "$(Get-Content "$data\home\.local\state\winmakase\logs\shell-*.log" -ErrorAction SilentlyContinue | Where-Object { $_ -match ' load step=loaded ' } | Select-Object -First 1)"
  Check 'setup has compiled what the first start loads' ($l -match ' cached=(\d+) compiled=[01]\b' -and [int]$Matches[1] -gt 50) $(if ($l) { $l } else { 'shell timing log off or missing the load stage, expected profile = true in session.toml' })
  $r = Say-To 'stop'; Check 'stop' ($r.code -eq 0) "exit $($r.code) after $($r.seconds) s"; Check-Back 'after the installer''s'; Copy-Item "$data\logs" "$Out\logs-installer" -Recurse
  # When setup can't be done or undone, whoever ran the installer has to hear of it, and what it says it left has to be there.
  # Both refuse at once: one finds a folder that isn't marked as ours, the other a list that somebody else could have changed.
  Rename-Item "$data\winmakase-folder.txt" away.txt; $r = Run-It $exe "/SP- $quiet /LOG=$Out\not-ours.log"; Rename-Item "$data\away.txt" winmakase-folder.txt; Check 'an install that could not set itself up says so with its exit code' ($r.code -eq 1) "exit $($r.code) after $($r.seconds) s"
  icacls "$data\state" /grant '*S-1-5-32-545:(OI)(CI)M' | Out-Null; $u = Quiet-Line; $r = Run-It $u[0] "$($u[1]) /LOG=$Out\uninstall-refused.log"; icacls "$data\state" /remove:g '*S-1-5-32-545' /T | Out-Null
  Check 'an uninstall that could not undo setup says so, and leaves everything' ($r.code -ne 0 -and (Test-Path $cli) -and (Test-Path "HKCU:\$appKey") -and (Test-Path "$links\Start Winmakase.lnk")) "exit $($r.code) after $($r.seconds) s"
  $u = Quiet-Line; $r = Run-It $u[0] "$($u[1]) /EVERYTHING /LOG=$Out\uninstall.log"; $ms = Until 20 { -not (Test-Path $root) }; Check 'uninstalled, with everything' ($r.code -eq 0 -and -not (Test-Path $root) -and -not (Test-Path $data)) "exit $($r.code) after $($r.seconds) s and $ms ms; $(Left-In $root, $data)"

  $script:app = $script:folder = "$env:USERPROFILE\$($zip.BaseName)"; $script:cli = "$app\winmakase.exe"; New-Item -ItemType Directory $app | Out-Null; C:\Windows\System32\tar.exe -xf $mineZip -C $app
  $r = Say-To 'setup'; Check 'setup, out of the zip' ($r.code -eq 0) "exit $($r.code) after $($r.seconds) s"; Say-Settings 'from the zip'
  $r = Say-To 'start'; Check 'start, and nothing between the two' ($r.code -eq 0) "exit $($r.code) after $($r.seconds) s: $(($r.said -split [char]10 | Where-Object { $_ -match ' NO |winmakase:' }) -join ' ')"; Check-Up 'from the zip'; Shot 'from-the-zip'
  # Nobody has chosen a key here, so it is the Windows key.
  Check-Keys 'with nothing chosen'
  # The shell starts its helper for Linux' input methods by /usr/bin/python3, over and over, unless the settings name one keyboard.
  $link = "$app\git\usr\bin\python3.exe"; $python = { @(Ours | Where-Object { $_.Name -match '^python' }) }; $held = @(& $python)
  # It stays for as long as whoever started it holds its input open, as the shell does. So one is started here in the same way, and the same look has to find it.
  $i = New-Object Diagnostics.ProcessStartInfo $link, "$app\omarchy\default\input-methods\indicator.py"; $i.UseShellExecute = $false; $i.RedirectStandardInput = $true; $i.CreateNoWindow = $true; $one = [Diagnostics.Process]::Start($i); Pause 1000 'one that does not stay has ended by then'; $seen = @(& $python | Where-Object { $_.Id -eq $one.Id }); $one.StandardInput.Close(); $one.WaitForExit(5000) | Out-Null
  Check 'set-up: a python3 that somebody keeps running is seen' ($seen.Count -eq 1) "$($one.Id) of $(Ids $seen)"; Check 'bash has a python3, and the shell keeps none running' ((Test-Path $link) -and (Get-FileHash $link).Hash -eq (Get-FileHash "$app\cmds\winmakase-omarchy.exe").Hash -and (Test-Path "$data\home\.config\fcitx5\profile") -and -not $held) "$link $(Test-Path $link), running $(Ids $held)"
  $r = Say-To 'stop'; Check 'stop once more' ($r.code -eq 0) "exit $($r.code) after $($r.seconds) s"; Check-Back 'after the zip''s'; Copy-Item "$data\logs" "$Out\logs-zip" -Recurse
  Check-Bash 'from the zip'
  $timings = @(Get-ChildItem "$data\home\.local\state\winmakase\logs\*.log" -ErrorAction SilentlyContinue | Where-Object { $_.Name -ne 'omarchy.log' })
  Check 'the first session with no choices writes no timings' ($timings.Count -eq 0) "$($timings.Name -join ', ')"
  foreach ($verb in 'check', 'report --yes') {
    $r = Say-To $verb
    $hint = @($r.said -split [char]10) -match 'Timing log is off.*profile = true.*session\.toml.*restart'
    Check "$verb explains how to turn on timings" ($r.code -eq 0 -and @($hint).Count -eq 1) "exit $($r.code), $hint"
  }
  # Removal leaves reports to their owner. Put this one aside with the guest's other test files.
  Move-Item "$data\winmakase-report-*.zip" C:\old
  $marked = Marks; $r = Say-To 'remove --everything'; Check 'removed, with everything' ($r.code -eq 0 -and -not (Test-Path $data)) "exit $($r.code)"
  Check 'no window says any longer where it belonged' ($marked -gt 0 -and (Marks) -eq 0) "$marked did before, $(Marks) now"
} finally { Take-Away; Rig-Fonts -Back; Clean-Up }
