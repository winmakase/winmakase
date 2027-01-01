# Everything that can be opened, in an installed Winmakase, whose folder has a name that people have: a picture of each, and what the shell says it couldn't open.
# The rig's scenarios do this below C:\t. An installed one has other folders, and for a day its launcher had no icons without a test saying so.
# Must have run: winmakase-session, winmakase-hypr, quickshell
. C:\kit\rig\session-tools.ps1
# An apostrophe, spaces, signs that bash and Qt read in their own way, an accent and Japanese, all in one, as each by itself was right on 25 December 2026 (session-names-1225-045948).
$person = "Pat O'Brien & Jos$([char]0xE9) $([char]0x7530)$([char]0x4E2D) 100% No#1 (a) `$HOME"
. C:\t\install\session.ps1 -Local "C:\Users\$person\AppData\Local"
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
$was = $env:LOCALAPPDATA
function Run-It([string]$Line) { [Desk]::Request($hyprPipe, "dispatch hl.dsp.exec_cmd('$Line')") | Out-Null }
function Shell-Says { $l = Shell-Log; @(if ($l) { Get-Content -LiteralPath $l.FullName }) }
function Picture([string]$File, [string]$Colour) { New-Item -ItemType Directory -Force (Split-Path $File) | Out-Null; $b = New-Object Drawing.Bitmap 640, 400; $g = [Drawing.Graphics]::FromImage($b); $g.Clear([Drawing.Color]::$Colour); $b.Save($File); $g.Dispose(); $b.Dispose() }
# What the shell says of files that it couldn't open. Omarchy itself has no picture for the two buttons "More" of its agents.
function No-File($Lines) { @($Lines | Where-Object { $_ -match 'Cannot open|unable to open|No such file|does not exist|not a valid|Failed to load' -and $_ -notmatch 'agents/assets/more-(subscriptions|providers)\.svg' }) }
$panels = 'audio', 'bluetooth', 'clock', 'monitor', 'network', 'power', 'weather', 'agents', 'reminders'
# Omarchy has no power panel on a PC without a battery, so there is nothing to open. This asks Windows what the shell asks it.
if ([Windows.Forms.SystemInformation]::PowerStatus.BatteryChargeStatus -eq 'NoSystemBattery') { $panels = @($panels | Where-Object { $_ -ne 'power' }); Note 'the power panel' 'not opened, as this machine has no battery' }
$opens = [ordered]@{ menu = 'omarchy-menu summon root'; themes = 'omarchy-theme-switcher'; wallpapers = 'omarchy-theme-bg-switcher'; keybindings = 'omarchy-menu-keybindings'; emojis = 'omarchy-menu-emoji'; timezones = 'omarchy-menu-timezone'; clipboard = 'omarchy-shell shell toggle omarchy.clipboard'; card = 'omarchy-notification-send --image /probe/card.png Look "with a picture"' }
foreach ($p in $panels) { $opens[$p] = "omarchy-shell shell summon omarchy.$p" }
# Most say so in the shell's log. The time zones are a page of Windows' own settings here, and a card says nothing: it is dark where it lies, and goes by itself.
function Settings-Page { $f = Front; if ($f.Class -eq 'ApplicationFrameWindow') { $f } }
function Open-One([string]$What) {
  $x = (Width) - 25; $ms = switch ($What) {
    'apps' { Opens 'the menu' { Chord $super, 0x20 } | Out-Host; Opens 'the list of apps' { Keys '{ENTER}' } | Out-Host; 0 }
    'timezones' { Run-It $opens[$What]; Until 15 { Settings-Page } }
    'card' { Appears $x 45 10 { Run-It $opens['card'] } }
    default { $said = Once { Run-It $opens[$What] } $shellOpened; if ($said -ge 0 -and (Until 5 { (Front).Process -eq (Shell-Id) }) -ge 0) { $said } else { -1 } }
  }
  Check "it opens: $What" ($ms -ge 0) "$ms ms, in front $(Say-Front (Front))" | Out-Host
}
function Close-One([string]$What) {
  $x = (Width) - 25; switch ($What) {
    'apps' { Closes 'the list of apps' { Keys '{ESC}' } }
    'timezones' { $page = Settings-Page; if ($page) { [Rough]::PostMessageW($page.Handle, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null }; $ms = Until 10 { -not (Settings-Page) }; Must 'the page of Windows'' settings goes' ($ms -ge 0) "$ms ms" | Out-Host }
    'card' { $ms = Until 15 { -not (Dark $x 45) }; Must 'the card goes by itself' ($ms -ge 0) "$ms ms" | Out-Host }
    default { Closes $What { Run-It 'omarchy-shell shell hideAll' } }
  }
}
try {
  $history = "$data\home\.local\state\omarchy\clipboard-history.json"; function Kept([string]$Text) { "$(Get-Content $history -Raw -ErrorAction SilentlyContinue)" -match $Text }
  function Watchers([DateTime]$Since) { Get-Process wl-paste -ErrorAction SilentlyContinue | Sort-Object StartTime | ForEach-Object { [math]::Round(($_.StartTime - $Since).TotalSeconds, 1) } }
  Lay-Out; $env:LOCALAPPDATA = $Local; Open-Mine
  # Red here: somebody whose name has more in it than English letters gets no desktop, or keys that do nothing. Asked first, so that it isn't taken for a fault of every picture below.
  $r = Say-To 'start'; $read = "$(@(Select-String -LiteralPath "$data\run\hypr\winmakase\hyprland.log" -Pattern 'config loaded' | ForEach-Object Line)[-1])"; Must "the session runs from a folder with an accent, Japanese and signs in its name" ($r.code -eq 0 -and $read -match ' 0 errors' -and (Phase) -eq 'running') "exit $($r.code) after $($r.seconds) s, $read, in $person"; Check-Up 'in that folder'; Check-Keys 'in that folder'; Close-Message
  # Compare the packed first-use prediction to Explorer's actual room before changing the theme.
  $firstSession = Rec
  $primary = @($firstSession.first | Where-Object { $_.x -eq 0 -and $_.y -eq 0 })
  $bare = @($firstSession.bare | Where-Object { $_.x -eq 0 -and $_.y -eq 0 })
  $height = [int][IO.File]::ReadAllText("$app/bar-height.txt")
  $expected = if ($primary.Count -eq 1 -and $bare.Count -eq 1) {
    $bare[0].edges[1] + [math]::Round($height * $primary[0].dpi / 96, [MidpointRounding]::AwayFromZero)
  } else { -1 }
  $ms = Until 30 { (Strip) -gt 0 }
  $top = Strip
  Check 'the first layout reserved the actual default bar' ($ms -ge 0 -and $top -eq $expected -and $top -eq $primary[0].edges[1]) "packed $height, scaled with bare edge $expected, reserved $top"
  $said = Until 30 { (Background) -eq '0-liftoff.webp' }; Run-It 'omarchy-theme-set nord'; $ms = Until 30 { try { [IO.File]::ReadAllText("$data\home\.local\state\omarchy\current\theme.name").Trim() -eq 'nord' -and (Background) -ne '0-liftoff.webp' } catch { } }; Check 'and a theme can be changed there, which bash does' ($said -ge 0 -and $ms -ge 0) "after $ms ms, background $(Background)"
  # Until the shell has read its plugins it refuses the menu, which is another fault than any asked for here (menu-early-1226-034359). It says when that is over.
  $ms = Until 90 { (Shell-Says) -match 'startup-reveal-done' }; Must 'the shell has begun' ($ms -ge 0) "after $ms ms more; it refused a menu $(@((Shell-Says) -match 'summon: unknown plugin').Count) times"
  # The colours come to the shell by another way than the background, so somebody can have the one without the other (session-look-1226-020933).
  Opens 'the menu in the new theme' { Run-It $opens['menu'] }; $ms = Until 5 { "$([Desk]::Pixel(960, 540))" -eq '46 52 64' }; Check 'and the shell has its colours' ($ms -ge 0) "after $ms ms, the menu is $([Desk]::Pixel(960, 540)), nord is 46 52 64"; Closes 'the menu in the new theme' { Run-It 'omarchy-shell shell hideAll' }
  # Back, as a card is found below by this theme's colour.
  $was = Background; Run-It 'omarchy-theme-set tokyo-night'; $ms = Until 30 { try { [IO.File]::ReadAllText("$data\home\.local\state\omarchy\current\theme.name").Trim() -eq 'tokyo-night' -and (Background) -ne $was } catch { } }; Check 'and back again' ($ms -ge 0) "after $ms ms, background $(Background)"
  Picture 'C:\probe\card.png' 'Orange'; Picture "$data\home\.config\omarchy\backgrounds\tokyo-night\of-mine.png" 'SeaGreen'
  Set-Clipboard 'a line of text'; $ms = Until 10 { Kept 'a line of text' }; $copied = [Drawing.Image]::FromFile('C:\probe\card.png'); [Windows.Forms.Clipboard]::SetImage($copied); $ms2 = Until 10 { Get-ChildItem "$data\home\.local\state\omarchy\clipboard-images" -ErrorAction SilentlyContinue }; Pause 1000 'the text that the picture would drive out is gone by then'
  Check 'the clipboard keeps a text and the picture after it' ($ms -ge 0 -and $ms2 -ge 0 -and (Kept 'a line of text')) "the text after $ms ms, the picture after $ms2 ms, and the text is still there: $(Kept 'a line of text')"
  # Red here: a copied picture lies on the disk and the history shows nothing, or leads to where no file is.
  $e = $null; $ms = Until 10 { $h = try { Still $history | ConvertFrom-Json } catch { }; $script:e = @($h | Where-Object { $_.path })[0]; $script:e }; $e = $script:e; Check 'and its history leads to the picture' ($ms -ge 0 -and $e.path -match '/home/\.local/state/omarchy/clipboard-images/([^/]+)$' -and (Test-Path -LiteralPath "$data\home\.local\state\omarchy\clipboard-images\$($Matches[1])")) "after $ms ms, $($e.path)"
  $all = @(); $quiet = @()
  foreach ($what in @($opens.Keys) + 'apps') {
    $upto = @(Shell-Says).Count
    Open-One $what; Pause 300 'the picture is of a panel that has come all the way'; Shot "look-$what"; Close-One $what; $new = @(Shell-Says | Select-Object -Skip $upto | Where-Object { $_ -match 'WARN|ERROR|CRIT|FATAL' })
    $all += @(No-File $new | ForEach-Object { "$($what): $_" })
    $lines = @($new | ForEach-Object { $_ -replace '^.*?(WARN|ERROR|CRIT|FATAL)', '$1' -replace '[0-9a-f]{16,}', '*' } | Select-Object -Unique | Select-Object -First 6); if ($lines) { Note "the shell at $what" ($lines -join ' / ') } else { $quiet += $what }
  }
  # A card whose picture isn't there, on purpose: the same search has to find what the shell says of it.
  $upto = @(Shell-Says).Count; Run-It 'omarchy-notification-send -t 1500 --image /probe/not-there.png Look planted'; $ms = Until 10 { No-File (Shell-Says | Select-Object -Skip $upto) | Where-Object { $_ -match 'not-there\.png' } }
  Note 'without a word of complaint' ($quiet -join ' '); Check 'set-up: a file that isn''t there is found in what the shell says' ($ms -ge 0) "after $ms ms"; Check 'the shell opens every file it wants to show' ($all.Count -eq 0) "$($all.Count) times not, $(@($all | Select-Object -First 3) -join ' / ')"
  Check-Icons
  # Red here: a picture that somebody chose by its own name, with a space in it, is written down and never seen.
  Picture "$data\home\red one.png" 'Firebrick'; [Desk]::Request($hyprPipe, 'dispatch hl.dsp.focus({ workspace = 8 })') | Out-Null; Run-It 'omarchy-theme-bg-set ~/"red one.png"'; $ms = Until 15 { "$([Desk]::Pixel(300, 500))" -eq '178 34 34' }; Shot 'red-one'
  Check 'a picture whose name has a space can be set, and is on the screen' ($ms -ge 0 -and (Background) -eq 'red one.png') "after $ms ms, $(Background), at 300,500 it is $([Desk]::Pixel(300, 500))"
  # Red here: a picture that lies outside C:\Users, on another drive for one, is written down and never seen, nor at the next start and on the lock screen. Red until the shell reads /c/... as a drive (session-look-1226-190023).
  Picture 'C:\probe\blue.png' 'RoyalBlue'; Run-It 'omarchy-theme-bg-set /c/probe/blue.png'; $ms = Until 15 { "$([Desk]::Pixel(300, 500))" -eq '65 105 225' }; Check 'a picture by its path with a drive can be set, and is on the screen' ($ms -ge 0 -and (Background) -eq 'blue.png') "after $ms ms, $(Background), at 300,500 it is $([Desk]::Pixel(300, 500))"
  Run-It 'omarchy-theme-bg-set ~/"red one.png"'; Until 15 { (Background) -eq 'red one.png' } | Out-Null; [Desk]::Request($hyprPipe, 'dispatch hl.dsp.focus({ workspace = 1 })') | Out-Null
  # Red here: whoever hides Omarchy's bar can't start Winmakase any more, or has the bar back at every start.
  $flag = "$data\home\.local\state\omarchy\toggles\bar-off"; Run-It 'omarchy-toggle-bar'; $ms = Until 15 { (Test-Path $flag) -and (Strip) -eq 0 }; Check 'the bar hides, and its room goes' ($ms -ge 0) "after $ms ms, strip $(Strip)"; End-It 'with the bar hidden'
  # The first copy of a new session was lost twice, and those after it were not: the shell starts what watches the clipboard late, and looks once at what is on it then. One that stays has to be kept.
  $r = Say-To 'start'; Check 'it starts with the bar hidden since the last time, and the bar stays hidden' ($r.code -eq 0 -and (Phase) -eq 'running' -and (Test-Path $flag) -and (Strip) -eq 0) "exit $($r.code) after $($r.seconds) s, $(Phase), strip $(Strip)"; $began = (Get-Process -Id (Rec).shell.id).StartTime; Set-Clipboard 'alone and early'; $at = [math]::Round(((Get-Date) - $began).TotalSeconds, 1); Until 20 { @(Watchers $began).Count -eq 2 -and (Kept 'alone and early') } | Out-Null; $watch = @(Watchers $began); $kept = Kept 'alone and early'
  $what = "made $at s after the shell started, the two that watch started after $($watch -join ' and ') s, kept: $kept"; if ($watch.Count -eq 2 -and $at -lt $watch[0]) { Check 'a copy that stays is kept, also when nobody watches yet' $kept $what } else { Note 'one copy, not early enough to say anything' $what }
  Run-It 'omarchy-toggle-bar'; $ms = Until 15 { (Strip) -gt 0 }; Check 'the bar shows again when somebody wants it' ($ms -ge 0 -and -not (Test-Path $flag)) "after $ms ms, strip $(Strip)"
  $watching = @(Ours | Where-Object ProcessName -eq 'wl-paste' | ForEach-Object Id)
  Check 'two clipboard watchers are up before stop' ($watching.Count -eq 2) "$watching"
  End-It 'after one copy'
  $left = @(Get-Process wl-paste -ErrorAction SilentlyContinue | Where-Object { $_.Id -in $watching })
  Check 'both clipboard watchers ended with the bar' ($left.Count -eq 0) "$(Ids $left)"

  # Red here: somebody whose name has letters that this Windows' code page lacks can't bring a new version, or write a report. The version here has no program in it and is given up again at once, as the question
  # is only whether it was unpacked.
  $down = "C:\Users\$person\Downloads"; New-Item -ItemType Directory -Force $down | Out-Null; [IO.File]::WriteAllText("$down\version.txt", "$kitVersion cccccccccccc$([char]10)"); [IO.File]::WriteAllText("$down\files.sha256", "$((Get-FileHash -LiteralPath "$down\version.txt").Hash.ToLowerInvariant())  version.txt$([char]10)")
  Push-Location -LiteralPath $down; C:\Windows\System32\tar.exe -a -cf small.zip version.txt files.sha256; $made = $LASTEXITCODE; Pop-Location; Check 'set-up: a package is made' ($made -eq 0) "exit $made"
  $s = Say-To 'setup --no-path'; $r = Say-To "update ""$down\small.zip"""; Check 'a new version is unpacked below that name' (Test-Path -LiteralPath "$([IO.Path]::GetDirectoryName($app))\winmakase-$kitVersion-ccccccc\version.txt") "setup: exit $($s.code), update: exit $($r.code), $(($r.said -replace '\s+', ' ').Trim())"
  $r = Say-To 'report --yes'; Check 'and a report is written there' ($r.code -eq 0 -and @(Get-ChildItem -LiteralPath $data -Filter 'winmakase-report-*.zip').Count -eq 1) "exit $($r.code), $(@($r.said -split [char]10 | Where-Object { $_ -match 'Written|could not' }) -join ' ')"
  # Red here: something of ours still leads to where the rig's own scenarios have it.
  # Only a folder that is there: with -Recurse, Windows PowerShell looks for one that isn't on the whole of C:, which took all of this scenario's 7 minutes (session-look-1226-184233).
  $more = @(if (Test-Path C:\t) { Get-ChildItem C:\t -Recurse -Force | ForEach-Object FullName }); Check 'nothing is written where the rig has its own' (-not (Test-Path C:\t)) (@($more | Select-Object -First 4) -join ', ')
  Keep-Logs; $r = Say-To 'remove'; Note 'remove at the end' "exit $($r.code)"
} finally { $env:LOCALAPPDATA = $was; if ($copied) { $copied.Dispose() }; Clean-Up; try { [IO.Directory]::Move("C:\Users\$person", "C:\old\$([guid]::NewGuid().ToString('N').Substring(0, 8))") } catch { "$_" } }
