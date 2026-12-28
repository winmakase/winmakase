# Apps that have just been put in: does the menu have them, and does a name find only its own app?
# Red means: an app that somebody has just put in is missing from the menu, or one that he took away is still there, or a new one's name finds and opens another one that the same program runs, as the browser is for a web app.
# Runs once: what a shell can miss by a moment is tried three times in here.
# Takes long: the shell is started again three times and Explorer twice, and each time an app that has just been put in is looked for. 2:40 in all.
# Must have run: quickshell, winmakase-hypr
function Native([string]$Exe, [string]$Arguments = '') {
  $i = New-Object Diagnostics.ProcessStartInfo "C:\t\cmds\$Exe.exe", $Arguments
  $i.UseShellExecute = $false; $i.CreateNoWindow = $true; $i.RedirectStandardOutput = $true; $i.RedirectStandardError = $true; $i.StandardOutputEncoding = [Text.Encoding]::UTF8
  $w = [Diagnostics.Stopwatch]::StartNew(); $p = [Diagnostics.Process]::Start($i); $o = $p.StandardOutput.ReadToEndAsync(); $e = $p.StandardError.ReadToEndAsync()
  $ended = $p.WaitForExit(240000); $ms = [math]::Round($w.Elapsed.TotalMilliseconds, 1); if (-not $ended) { $p.Kill() }
  $said = foreach ($t in $o, $e) { if ($t.Wait(2000)) { $t.Result } else { ' (something still holds its output open)' } }
  [pscustomobject]@{ ms = $ms; code = $(if ($ended) { $p.ExitCode } else { -1 }); said = $(if ($ended) { ($said -join '').Trim() } else { "no answer in 240 s $said" }) }
}
# What the shell has stored of the apps, as it writes it (desktopentry_win.cpp, storeEntries): the next one begins with that. Of each app its name, what it starts and the words it is found by beside its name.
function Stored-Apps {
  $f = "$env:LOCALAPPDATA\quickshell\cache\apps\list"; if (-not (Test-Path $f)) { return }
  try { $r = New-Object IO.FileStream $f, 'Open', 'Read', 'ReadWrite, Delete'; $b = New-Object byte[] $r.Length; $null = $r.Read($b, 0, $b.Length); $r.Dispose() } catch { return }
  $script:at = 0
  function Num { $n = [uint32]0; foreach ($k in 0..3) { $n = $n * 256 + $b[$script:at + $k] }; $script:at += 4; $n }
  function Text { $n = Num; if ($n -eq [uint32]::MaxValue) { return '' }; $s = [Text.Encoding]::BigEndianUnicode.GetString($b, $script:at, $n); $script:at += $n; $s }
  function Texts { $n = Num; @(for ($k = 0; $k -lt $n; $k++) { Text }) }
  $null = Num; $many = Num
  for ($i = 0; $i -lt $many; $i++) { $id = Text; $name = Text; $class = Text; $hidden = $b[$script:at] -ne 0; $script:at++; $null = Text; $starts = Text; $command = @(Texts); $words = @(Texts); [pscustomobject]@{ Id = $id; Name = $name; Starts = $starts; Command = $command -join ' '; Words = $words -join ', '; Hidden = $hidden } }
}
$menu = 'C:\ProgramData\Microsoft\Windows\Start Menu\Programs'; $env:WINMAKASE_MOUNT = 'C:/t'
# As a web app is to a browser: each a link of its own to one program, with other arguments. It writes down that it ran.
function New-Link([string]$Name) { $l = (New-Object -ComObject WScript.Shell).CreateShortcut("$menu\$Name.lnk"); $l.TargetPath = 'C:\Windows\System32\cmd.exe'; $l.Arguments = "/c echo $Name> C:\t\run\$Name.txt"; $l.WorkingDirectory = ''; $l.Save() }
function In-List([string]$Name) { $Name -in @(Stored-Apps | ForEach-Object Name) }
function Opens([string]$Name) {
  $ms = Once { Native 'omarchy-menu' 'summon apps' } $shellOpened; Must "the menu opens for $Name, with the keyboard" ($ms -ge 0 -and (Until 5 { (Front).Process -eq $shell.Id }) -ge 0) "$ms ms, in front $(Say-Front (Front))"
  Keys $Name.ToLower(); Pause 300 'somebody who types fast and knows what he wants'; Shot "found-$Name"; Keys '{ENTER}'; $ms = Until 10 { Test-Path "C:\t\run\$Name.txt" }
  $did = @(Get-ChildItem C:\t\run\Zw*.txt -ErrorAction SilentlyContinue | ForEach-Object BaseName) -join ', '
  Check "$Name opens $Name and nothing else" ($ms -ge 0 -and $did -eq $Name) "after $ms ms; what ran: '$did', in front $(Say-Front (Front))"
  Remove-Item C:\t\run\Zw*.txt -ErrorAction SilentlyContinue; if ((Front).Process -eq $shell.Id) { Keys '{ESC}'; $null = Until 5 { (Front).Process -ne $shell.Id } }
  Get-Process cmd -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne [IntPtr]::Zero } | Stop-Process -Force
}
try {
  Check-Omarchy 'before'
  Limit 'the shell answers' (Start-Shell) 30000; Plain-Wallpaper; $ms = Until 60 { @(Stored-Apps).Count }; Must 'set-up: the shell keeps a list of the apps' ($ms -ge 0) "after $ms ms, $(@(Stored-Apps).Count) apps"
  New-Link 'Zwalpha'; $ms = Until 30 { In-List 'Zwalpha' }; Check 'a shell that runs has an app that has just been put in' ($ms -ge 0) "after $ms ms"; if ($ms -ge 0) { Opens 'Zwalpha' }
  # A shell that starts at that moment, as after an update or a sign-in. Windows itself lists such an app only 2 to 3 s later.
  foreach ($n in 'Zwbeta', 'Zwgamma', 'Zwdelta') {
    Stop-Process -Id $shell.Id -Force; $null = Until 10 { -not (Get-Process quickshell -ErrorAction SilentlyContinue) }; New-Link $n; $r = Native 'omarchy-restart-shell'
    $new = @(Get-Process quickshell -ErrorAction SilentlyContinue)[0]; Must "a shell comes back after $n was put in" ($null -ne $new) "exit $($r.code) after $($r.ms) ms, $($r.said)"; $script:shell = $new
    $ms = Until 30 { In-List $n }; Check "a shell that starts right after $n was put in has it" ($ms -ge 0) "$ms ms after it had started"; if ($ms -ge 0) { Opens $n }
  }
  $others = @(Stored-Apps | Where-Object { $_.Words -match 'Zw' }); Check 'none of their names finds another app' ($others.Count -eq 0) (@($others | ForEach-Object { "'$($_.Name)' is found by '$($_.Words)'" }) -join ', ')
  # Each by itself, one after another: a shell that is told of a change too early misses some and not others (port-apps-1226-153639).
  $left = @(); foreach ($n in 'Zwalpha', 'Zwbeta', 'Zwgamma') { Remove-Item "$menu\$n.lnk"; if ((Until 30 { -not (In-List $n) }) -lt 0) { $left += $n } }; Check 'an app that is taken away leaves the list' (-not $left) "still there after 30 s: $($left -join ', ')"
  # Explorer is what tells of a change, and a new one knows of nobody who asked the old one. Twice, as whoever asks a new one in the first milliseconds of its desktop is told nothing for good, and that moment is chance (port-apps-moment-1226-165151, -165443).
  $deaf = @(); foreach ($n in 'Zwepsilon', 'Zwzeta') {
    $old = @(Get-Process explorer -ErrorAction SilentlyContinue | ForEach-Object Id); Get-Process explorer -ErrorAction SilentlyContinue | Stop-Process -Force
    if ((Until 15 { Get-Process explorer -ErrorAction SilentlyContinue | Where-Object { $_.Id -notin $old } }) -lt 0) { Start-Process explorer.exe }
    # By its own desktop: a window of the taskbar's class is there all the time, as the shell has one for the tray.
    $ms = Until 30 { @([Desk]::Visible() | Where-Object { $_.Class -eq 'Progman' -and $_.Process -notin $old -and $_.Process -ne $shell.Id }).Count }; Must "set-up: another Explorer is there with its desktop, for $n" ($ms -ge 0) "after $ms ms"; $null = At-Rest { @([Desk]::Visible()).Count } 3000 20
    New-Link $n; $ms = Until 30 { In-List $n }; if ($ms -lt 0) { $deaf += $n } else { Note "$n is there" "after $ms ms"; Opens $n }
  }
  Check 'a shell that runs has a new app also after Explorer was started again' (-not $deaf) "missing after 30 s: $($deaf -join ', ')"
  Check 'the shell is still running' (Shell-Alive)
  Check-Omarchy 'after'
} finally { Remove-Item "$menu\Zw*.lnk" -ErrorAction SilentlyContinue }
