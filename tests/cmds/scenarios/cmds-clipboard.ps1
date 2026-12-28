# Red means: copies are missing in the clipboard history, or a secret is kept in it.
# Or what was copied stays on the disk after the history was cleared or switched off, or the history comes back by itself.
# Runs once: the fault lost up to half of all copies, so of the ten in six seconds one was as good as always missing.
# The clipboard history: wl-paste, which fills it, the two commands that put an entry back, and flock, which pictures need.
# Helpers are in guest/clip.
# Must have run: quickshell, winmakase-hypr, wl-paste
function Native([string]$Exe, [string]$Arguments = '') {
  $i = New-Object Diagnostics.ProcessStartInfo $Exe, $Arguments; $i.UseShellExecute = $false; $i.CreateNoWindow = $true; $i.RedirectStandardOutput = $true; $i.RedirectStandardError = $true; $i.StandardOutputEncoding = [Text.Encoding]::UTF8
  $p = [Diagnostics.Process]::Start($i); $o = $p.StandardOutput.ReadToEndAsync(); $e = $p.StandardError.ReadToEndAsync(); if (-not $p.WaitForExit(60000)) { $p.Kill(); return 'no answer in 60 s' }; $script:code = $p.ExitCode; $script:err = $e.Result.Trim(); $o.Result
}
$kit = 'C:\t\cmds\clip'; $bash = 'C:\git\usr\bin\bash.exe'; $lf = [string][char]10
Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition ([IO.File]::ReadAllText("$kit\Clip.cs"))
# The watchers write down here when they heard of a copy and what became of it, not what it was.
$env:WINMAKASE_CLIPBOARD_LOG = 'C:\t\run\clipboard.log'; Remove-Item $env:WINMAKASE_CLIPBOARD_LOG -ErrorAction SilentlyContinue
function Stage([string]$Name) { try { [IO.File]::AppendAllText($env:WINMAKASE_CLIPBOARD_LOG, "$([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()) ---- $Name$lf") } catch { } }
Check-Omarchy 'before'
$file = 'C:\t\home\.local\state\omarchy\clipboard-history.json'; $wl = 'C:\t\cmds\wl-paste.exe'
# Windows PowerShell hands an array from ConvertFrom-Json on as one thing, unless it goes through a variable.
# "History" itself is an alias of PowerShell's own, and an alias comes before a function.
# Read without standing in the shell's way: while somebody reads a file the plain way, the shell can't put a new one in its place.
function Text-Of([string]$Path) { $f = New-Object IO.FileStream $Path, 'Open', 'Read', 'ReadWrite, Delete'; $r = New-Object IO.StreamReader $f; try { $r.ReadToEnd() } finally { $r.Dispose() } }
function Entries { try { $h = Text-Of $file | ConvertFrom-Json; @($h) } catch { @() } }
function Has([string]$Text) { @(Entries | Where-Object { $_.text -ceq $Text }).Count -gt 0 }
# How many copies the watchers have taken since the stage began, by what they write down. Of a secret they write nothing.
function Taken { $t = try { Text-Of $env:WINMAKASE_CLIPBOARD_LOG } catch { '' }; [regex]::Matches($t.Substring([math]::Max(0, $t.LastIndexOf(' ---- '))), ' copy \d+ ').Count }
function Copy-Until-Taken([string]$Text) { $n = Taken; [Clip]::Text($Text, '', 0, 0); $null = Until 15 { (Taken) -gt $n } }
$lies = 'whatever something newer replaces within 200 ms is dropped on purpose, so it has to lie there'
# A panel or a menu that is up, with the keyboard, before anything is typed; and away again.
function Opens([string]$What, [scriptblock]$Do) { $ms = Once $Do $shellOpened; Must "$What opens, with the keyboard" ($ms -ge 0 -and (Until 5 { (Front).Process -eq $shell.Id }) -ge 0) "$ms ms, in front $(Say-Front (Front))" }
function Closes { if ((Front).Process -eq $shell.Id) { Keys '{ESC}'; $null = Until 5 { (Front).Process -ne $shell.Id } } }

# ---- Without the shell: what the program itself says ----
$text = "winmakase t$([char]0xe4)xt $([char]0x65e5)$([char]0x672c) $([char]0xd83d)$([char]0xde00)" + [char]13 + $lf + 'line two'
[Clip]::Text($text, '', 0, 0); $got = Native $wl '--type text --no-newline'; Check 'text comes out as it went in' ($got -ceq $text) "$($got.Length) of $($text.Length) characters, exit $code $err"
$got = Native $wl; Check 'and with a new line at the end by default' ($got -ceq $text + $lf)
$got = Native $wl '--list-types'; Check 'its types' ($got.Trim() -eq "text/plain;charset=utf-8$($lf)text/plain" -and $code -eq 0) ($got.Trim() -replace $lf, ' ')
$got = Native $wl '--type image/png'; Check 'no picture where there is none' ($got -eq '' -and $code -eq 1) "exit $code"
$marks = 'ExcludeClipboardContentFromMonitorProcessing', 'Clipboard Viewer Ignore', 'CanIncludeInClipboardHistory=0', 'CanUploadToCloudClipboard=0', 'CanIncludeInClipboardHistory=?'
$bad = @(foreach ($m in $marks) { [Clip]::Text('hunter2-direct', $m, 0, 0); foreach ($a in '--type text --no-newline', '', '--type image/png') { $got = Native $wl $a; if ($got -ne '' -or $code -ne 1) { "$m, '$a': '$got', exit $code" } }; $got = (Native $wl '--list-types').Trim(); if ($got -ne 'x-kde-passwordManagerHint' -or $code -ne 0) { "$m, types: '$got', exit $code" } })
Check 'a secret is not given out, whoever asks' ($bad.Count -eq 0) ($bad -join '; ')
# A code from a notification. Omarchy's shell takes it off the clipboard after a minute, and asks first, in these words, whether it is still there.
$null = Native 'C:\t\cmds\wl-copy.exe' '--sensitive -- 432817'; $got = Native $wl '--no-newline'; $asked = $code; $others = @(foreach ($a in '', '--type text --no-newline', '--type image/png') { Native $wl $a }) -join ''; $types = (Native $wl '--list-types').Trim()
Check 'but a code that we copied is told to the one who will clear it, and to nobody else' ($got -ceq '432817' -and $asked -eq 0 -and $others -eq '' -and $types -eq 'x-kde-passwordManagerHint') "it hears '$got', exit $asked; the others '$others'; types: $types"
[Clip]::Text('allowed', 'CanIncludeInClipboardHistory=1', 0, 0); $got = Native $wl '--no-newline'; Check 'a mark that allows it is no secret' ($got -ceq 'allowed') $got
[Clip]::Clear(); $got = Native $wl '--list-types'; Check 'an empty clipboard is exit code 1' ($got -eq '' -and $code -eq 1) "exit $code"
[Clip]::Picture(640, 360); $null = Native $bash '/t/cmds/clip/png.sh'
$p = try { New-Object Drawing.Bitmap 'C:\t\run\p.png' } catch { }; Check 'a picture comes out as png' ($p -and $p.RawFormat.Guid -eq [Drawing.Imaging.ImageFormat]::Png.Guid -and "$($p.Width)x$($p.Height)" -eq '640x360' -and $p.GetPixel(600, 300).ToArgb() -eq [Drawing.Color]::FromArgb(200, 30, 60).ToArgb() -and $p.GetPixel(10, 10).ToArgb() -eq [Drawing.Color]::Gold.ToArgb()) "$($p.Width)x$($p.Height) $err"; if ($p) { $p.Dispose() }

# ---- The line for a text is wl-paste's own, not the script's ----
# It has to be the one that Omarchy's script prints. If a newer Omarchy prints another one, this is where it shows.
Stage 'the line'; $tricky = 'a "q" \ ' + $text + (-join (9, 1, 8, 12, 27, 127, 47, 0x2028 | ForEach-Object { [char]$_ })); Remove-Item C:\t\run\script.txt -ErrorAction SilentlyContinue; [Clip]::Text('there already', '', 0, 0)
$w = Start-Process $wl '--type text --watch /t/omarchy/shell/plugins/clipboard/capture.sh text' -PassThru -NoNewWindow -RedirectStandardOutput C:\t\run\ours.txt -RedirectStandardError C:\t\run\ours.err.txt; $ms = Until 10 { (Taken) -gt 0 }; $first = [int]($ms -ge 0)
Check 'what is there already when it begins to listen is told as well, once' ((Taken) -eq 1) "$(Taken) times, after $ms ms"; if ($first) { $null = Native $bash '/t/cmds/clip/line.sh' }
foreach ($t in $tricky, '', '   ', ('long ' * 60000)) { Copy-Until-Taken $t; $null = Native $bash '/t/cmds/clip/line.sh' }
[Clip]::Text('hunter2-line', $marks[0], 0, 0); Pause 1000 $lies; Copy-Until-Taken 'after the secret'; $null = Native $bash '/t/cmds/clip/line.sh'
$null = Until 10 { (Text-Of C:\t\run\ours.txt) -match 'after the secret' }; Stop-Process -Id $w.Id -Force; [void]$w.WaitForExit(20000); $ours, $theirs = 'ours', 'script' | ForEach-Object { try { [IO.File]::ReadAllText("C:\t\run\$_.txt") } catch { "$_" } }
Check 'the line for a text is the one Omarchy''s script prints, and a secret gets none' ($theirs.Length -gt 300000 -and @($theirs.Trim().Split([char]10)).Count -eq 5 + $first -and $ours -ceq $theirs) "$(@($ours.Trim().Split([char]10)).Count) lines and $($ours.Length) characters, the script's $($theirs.Length); it starts with $($theirs.Substring(0, [math]::Min(150, $theirs.Length)))"

# ---- With the shell. A secret lies there when it starts. ----
[Clip]::Text('hunter2-at-start', $marks[0], 0, 0); Stage 'the shell'
Limit 'the shell answers' (Start-Shell) 30000
$watching = Until 20 { @(Get-Process wl-paste -ErrorAction SilentlyContinue).Count -eq 2 }; Check 'the shell runs its two watchers' ($watching -ge 0) "after $watching ms, $(@(Get-Process wl-paste -ErrorAction SilentlyContinue).Count) run"
$ids = @(Get-Process wl-paste -ErrorAction SilentlyContinue | ForEach-Object Id | Sort-Object) -join ' '
[Clip]::Text($text, '', 0, 0); $ms = Until 20 { Has $text } # the watchers run, whether they listen already or not
Check 'a copy is in the history, whole' ($ms -ge 0) "$ms ms"
Check 'the secret from before the start is not in it, nor anything else' (@(Entries).Count -eq 1) "$(@(Entries).Count) entries"
# Every mark there is, and one of them that comes 1 ms and 100 ms after its copy.
Stage 'secrets'; $n = 0; $bad = @(foreach ($c in 0..6) { $m = ($marks + $marks[0], $marks[0])[$c]; $later = (0, 0, 0, 0, 0, 1, 100)[$c]; $n++; [Clip]::Text("hunter2-$n", $m, $later, 0); Pause 1000 $lies; [Clip]::Text("after-$n", '', 0, 0); if ((Until 15 { Has "after-$n" }) -lt 0) { "after-$n did not come" }; if ((Test-Path $file) -and (Text-Of $file) -match 'hunter2') { "$m, added after $later ms" } })
Check 'secrets are not in the history, and what follows them is' ($bad.Count -eq 0) "$n secrets; $($bad -join '; ')"
function Logged([string]$Stage) { $on = $false; $all = try { $f = [IO.File]::Open($env:WINMAKASE_CLIPBOARD_LOG, 'Open', 'Read', 'ReadWrite,Delete'); $r = New-Object IO.StreamReader $f; $r.ReadToEnd(); $r.Close() } catch { '' }; $n = @(foreach ($l in "$all".Split([char]10)) { if ($l -match '---- (.*)') { $on = $matches[1] -eq $Stage } elseif ($on -and $l -match ' copy (\d+) ') { $matches[1] } }); @($n | Sort-Object -Unique).Count }
$ms = Until 5 { (Logged 'secrets') -ge $n }; Check 'the log does not even say that there was a secret' ((Logged 'secrets') -eq $n) "$(Logged 'secrets') copies in it, $n of them ordinary"
Stage 'held'; [Clip]::Watch(); [Clip]::Text('while-held', '', 0, 1500); $null = [Clip]::Longest(); $seen = [Clip]::Others(''); Check 'set-up: whoever keeps the clipboard is seen' ($seen -ge 1400) "$seen ms of 1500 in one piece, by $([Clip]::Held())"; $ms = Until 15 { Has 'while-held' }; Check 'a copy is not lost when another program keeps the clipboard' ($ms -ge 0) "$ms ms after 1500 ms"
Stage 'ten quick ones and a big picture'; [Clip]::Watch(); 1..10 | ForEach-Object { [Clip]::Text("quick-$_", '', 0, 0); Pause 600 'a hurry, but no closer, as of two within 200 ms the first is dropped on purpose' }; $big = Taken; [Clip]::Picture(3840, 2160); $null = Until 20 { (Taken) -ge $big + 2 }; $all = [Clip]::Longest(); $ours = [Clip]::Others('powershell')
Check 'nobody waits for the clipboard because of it' ($ours -le 150) "at most $ours ms in one piece, by whoever copies $all ms; held by $([Clip]::Held())"
$ms = Until 20 { @(1..10 | Where-Object { -not (Has "quick-$_") }).Count -eq 0 }; Check 'ten copies in six seconds are all there' ($ms -ge 0) "$ms ms later, missing: $((1..10 | Where-Object { -not (Has "quick-$_") }) -join ' ')"
Stage 'one more'; [Clip]::Text('one more', '', 0, 0); $ms = Until 15 { Has 'one more' }; Check 'and a single one afterwards' ($ms -ge 0) "$ms ms"
# A copy that is replaced before it could be looked at again must not get through. Tried again when the Sandbox was too slow for the 50 ms, or so
# slow that the watcher only ever saw the second.
function Soon { $all = try { $f = [IO.File]::Open($env:WINMAKASE_CLIPBOARD_LOG, 'Open', 'Read', 'ReadWrite,Delete'); $r = New-Object IO.StreamReader $f; $r.ReadToEnd(); $r.Close() } catch { '' }; $m = [regex]::Matches("$all", 'replaced too soon so far: (\d+)'); if ($m.Count) { [int]$m[$m.Count - 1].Groups[1].Value } else { -1 } }
Stage 'two at once'; $tries = 0; do {
  $tries++; [Clip]::Text("calm-$tries", '', 0, 0); $null = Until 15 { Has "calm-$tries" }; $was = Soon
  [Clip]::Text("early-$tries", '', 0, 0); $gap = [Diagnostics.Stopwatch]::StartNew(); Pause 50 'this is the gap that is tested'; [Clip]::Text("late-$tries", '', 0, 0); $gap = $gap.ElapsedMilliseconds
  $ms = Until 15 { Has "late-$tries" }; $early = Has "early-$tries"; $soon = (Soon) - $was
} while ($tries -lt 8 -and ($gap -gt 120 -or ($ms -ge 0 -and -not $early -and $soon -eq 0)))
Check 'of two copies 50 ms apart only the second is there, and the log says so once' ($ms -ge 0 -and -not $early -and $soon -eq 1) "try $tries, $gap ms apart; the first is there: $early, the second after $ms ms; the log counts $soon more"
Stage 'announced'; [Clip]::Announced('only announced'); $ms = Until 15 { Has 'only announced' }; Check 'a copy that is only announced is there too' ($ms -ge 0) "$ms ms, asked for $([Clip]::Asked) times"

# ---- Pictures, for which Omarchy's script wants flock ----
$ms = Until 20 { @(Entries | Where-Object type -eq 'image').Count -gt 0 }; Check 'the big picture is there as well' ($ms -ge 0) "$ms ms later"
Stage 'a picture'; $old = @(Entries | Where-Object type -eq 'image' | ForEach-Object path); $script:i = $null; [Clip]::Picture(800, 450); $ms = Until 20 { $script:i = @(Entries | Where-Object { $_.type -eq 'image' -and $_.path -notin $old })[0]; $null -ne $script:i }
$png = if ($i) { $i.path -replace '^/t/', 'C:\t\' }; $p = if ($png -and (Test-Path $png)) { New-Object Drawing.Bitmap $png }; Check 'a copied picture is in the history, and whole' ("$($p.Width)x$($p.Height)" -eq '800x450') "after $ms ms: $($i | ConvertTo-Json -Compress)"; if ($p) { $p.Dispose() }

# Secret pictures, each followed by an ordinary one. Which is which goes by the width.
$images = 'C:\t\home\.local\state\omarchy\clipboard-images'
function Wide([string]$Raw) { if ($Raw.Length -gt 24 -and $Raw.Substring(1, 3) -ceq 'PNG') { [int]$Raw[18] * 256 + [int]$Raw[19] } else { 0 } }
function Widths { foreach ($f in Get-ChildItem $images -Filter *.png -ErrorAction SilentlyContinue) { try { Wide ([Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes($f.FullName))) } catch { } } }
Stage 'secret pictures'; $bad = @(foreach ($n in 1..3) { [Clip]::Pixels(300 + $n, 200, $marks[$n - 1], (0, 1, 100)[$n - 1]); Pause 1000 $lies; [Clip]::Pixels(500 + $n, 200, '', 0); if ((Until 20 { @(Widths) -contains 500 + $n }) -lt 0) { "the one after $n did not come" }; if (@(Widths) -contains 300 + $n) { "$n is on the disk" } })
Check 'secret pictures are not kept, and what follows them is' ($bad.Count -eq 0 -and (Logged 'secret pictures') -eq 3) "$($bad -join '; '); the log has $(Logged 'secret pictures') copies"

# Two watchers hear of every copy, one for texts and one for pictures, and each takes its own kind once. So a copy that is both is two entries, as on Linux.
$null = Until 15 { @(Entries | Where-Object type -eq 'image').Count -ge @(Widths).Count } # the last picture is on the disk before it is in the history
Stage 'both kinds'; $kinds = [ordered]@{
  'a text' = { [Clip]::Text('only a text', '', 0, 0) }; 'a picture' = { [Clip]::Pixels(511, 200, '', 0) }; 'a text and a picture' = { [Clip]::Both('cells of a table', 512, 200, '', 0) }; 'a picture with a blank text' = { [Clip]::Both(' ', 513, 200, '', 0) }
  'a secret of both' = { [Clip]::Both('hunter2-both', 308, 200, $marks[0], 0) }; 'a secret of both, marked later' = { [Clip]::Both('hunter2-both', 309, 200, $marks[0], 100) } }
# A plain copy after each. Once both watchers have taken that one, they are done with all that came before it.
$n = 0; $new = foreach ($k in $kinds.Keys) { $n++; $was = @(Entries).Count; & $kinds[$k]; if ($k -match 'secret') { Pause 1000 $lies } else { $null = Until 20 { @(Entries).Count -ge $was + ('a text and a picture' -eq $k) + 1 } }; $t = Taken; [Clip]::Text("end-$n", '', 0, 0); $null = Until 15 { (Taken) -ge $t + 2 -and (Has "end-$n") }; $now = @(Entries | Where-Object { $_.text -cne "end-$n" }); "$($k): $(if ($now.Count -gt $was) { (@($now[0..($now.Count - $was - 1)] | ForEach-Object type) | Sort-Object) -join ' and ' } else { 'none' })" }; $wide = @(Widths)
Check 'each kind in a copy is one entry, and a secret of both kinds is none' (($new -join '; ') -ceq 'a text: text; a picture: image; a text and a picture: image and text; a picture with a blank text: image; a secret of both: none; a secret of both, marked later: none' -and -not ($wide | Where-Object { $_ -in 308, 309 })) "$($new -join '; '); widths on the disk: $($wide -join ' ')"

# ---- Putting an entry back ----
$typed = 'C:\t\run\typed.txt'; Add-Type -OutputAssembly C:\t\run\box.exe -OutputType WindowsApplication -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition ([IO.File]::ReadAllText("$kit\Box.cs"))
[Clip]::Text($text, '', 0, 0); $null = Until 15 { @(Entries)[0].text -ceq $text }; [Clip]::Text('the newest', '', 0, 0); $null = Until 15 { @(Entries)[0].text -ceq 'the newest' }
Get-Process SystemSettings -ErrorAction SilentlyContinue | Stop-Process -Force # a scenario before this one in the same Sandbox may have opened it
$b = Start-Process C:\t\run\box.exe $typed -PassThru; $null = Until 20 { $b.Refresh(); $b.MainWindowHandle -ne [IntPtr]::Zero }; Click 400 450; $null = Until 5 { "$((Front).Process)" -eq "$($b.Id)" }; $before = Say-Front (Front); Check 'set-up: the window to paste into is in front' ("$((Front).Process)" -eq "$($b.Id)") $before
$said = ''; Opens 'the history' { $script:said = Ipc shell summon omarchy.clipboard '{}' }; Shot 'history'; Keys '{DOWN}'; Pause 300 'somebody who reads the line'; Keys '{ENTER}'; $ms = Until 10 { Still $typed }
$got = Still $typed; Shot 'pasted'; Check 'the second entry lands in the window from before' ($got -ceq $text) "$ms ms, $($got.Length) of $($text.Length) characters; before: $before, now: $(Say-Front (Front)); $("$said".Trim())"
Check 'and stands first in the history now' ((Until 10 { @(Entries)[0].text -ceq $text }) -ge 0)
if (-not $b.HasExited) { Stop-Process -Id $b.Id -Force }
if ($i) { Stage 'a picture put back'; [Clip]::Text('something else', '', 0, 0); $null = Until 15 { Has 'something else' }; $null = Native C:\t\cmds\omarchy-clipboard-paste-file.exe "--copy-only image/png $($i.path)"; $exit = $code; $p = [Windows.Forms.Clipboard]::GetImage(); Check 'a picture can be put back' ($p -and "$($p.Width)x$($p.Height)" -eq '800x450' -and $p.GetPixel(10, 10).ToArgb() -eq [Drawing.Color]::Gold.ToArgb()) "$($p.Width)x$($p.Height), exit $exit $err, it has: $([Windows.Forms.Clipboard]::GetDataObject().GetFormats() -join ', ')" }
# The clipboard still has that picture, and the shell has it on top again. Deleting the entry has to take its file along.
if ($i) {
  $null = Until 15 { @(Entries)[0].type -eq 'image' }; $top = @(Entries)[0]; $png = "$($top.path)" -replace '^/t/', 'C:\t\'; $there = $top.type -eq 'image' -and $png -and (Test-Path $png)
  Opens 'the history' { Ipc shell summon omarchy.clipboard '{}' }; if ($there) { Keys '{DELETE}' }; $ms = if ($there) { Until 15 { -not (Test-Path $png) } } else { -1 }; Shot 'deleted'; Closes
  Check 'deleting a picture''s entry deletes its file' ($there -and $ms -ge 0 -and @(Entries | Where-Object { $_.path -eq $top.path }).Count -eq 0) "$ms ms, was there: $there"
}

# ---- Nothing secret anywhere, and the watchers are the same as at the start ----
$found = @{ hunter2 = @(); 'after-1' = @() }; $secret = @(); $ordinary = @(); $read = 0; $latin = [Text.Encoding]::GetEncoding(28591)
Copy-Item $file "$Out\history.json" -ErrorAction SilentlyContinue; Copy-Item $env:WINMAKASE_CLIPBOARD_LOG "$Out\clipboard.log" -ErrorAction SilentlyContinue
foreach ($f in Get-ChildItem C:\t\home, C:\t\run, C:\git\tmp, $env:TEMP, "$Out\shell.txt", "$Out\shell.err.txt" -Recurse -File -Force -ErrorAction SilentlyContinue) {
  try { $s = [IO.File]::Open($f.FullName, 'Open', 'Read', 'ReadWrite,Delete'); $m = New-Object IO.MemoryStream; $s.CopyTo($m); $s.Close(); $raw = $latin.GetString($m.ToArray()); $read++ } catch { continue }
  $wide = Wide $raw; if ($wide -in 301..309) { $secret += $f.FullName }; if ($wide -in 501..507) { $ordinary += $f.FullName }
  foreach ($k in @($found.Keys)) { if ($raw.Contains($k) -or $raw.Contains($k.ToCharArray() -join [string][char]0)) { $found[$k] += $f.FullName } }
}
Check 'no file has a secret text in it' ($found.hunter2.Count -eq 0 -and $found['after-1'].Count -gt 0) "$read files read; $($found.hunter2 -join ', '); the same search finds an ordinary copy in $($found['after-1'].Count)"
Check 'nor is any file a secret picture' ($secret.Count -eq 0 -and $ordinary.Count -ge 3) "$($secret -join ', '); the same search finds $($ordinary.Count) ordinary ones"

Copy-Item $env:WINMAKASE_CLIPBOARD_LOG "$Out\clipboard.log" -Force -ErrorAction SilentlyContinue
Check 'the watchers never ended' (((Get-Process wl-paste -ErrorAction SilentlyContinue | ForEach-Object Id | Sort-Object) -join ' ') -eq $ids) $ids
Check 'the shell is still running' (Shell-Alive)

# ---- The switch for the history: off deletes, stays off when shell.json is lost, and on brings it back ----
# That nobody else can read what is kept is setup's, and session-private's to see.
$ours = 'C:\t\cmds\winmakase-omarchy.exe'; $dir = 'C:\t\home\.local\state\omarchy'; $file = "$dir\clipboard-history.json"; $images = "$dir\clipboard-images"
$own = 'C:\t\home\.config\omarchy\shell.json'
function Entries { try { @(Still $file | ConvertFrom-Json | ForEach-Object { $_ }) } catch { @() } }
function Has([string]$Text) { @(Entries | Where-Object { $_.text -ceq $Text }).Count -gt 0 }
function Watchers { @(Get-Process wl-paste -ErrorAction SilentlyContinue).Count }
function Switch-Says { (Native $ours 'clipboard-history').Trim() }
function Left-Over { @(Get-ChildItem $dir -Force -ErrorAction SilentlyContinue | Where-Object Name -like 'clipboard*' | ForEach-Object Name) -join ' ' }
[Clip]::Text('one to hear them by', '', 0, 0); $null = Until 15 { Has 'one to hear them by' }
[Clip]::Text('one that is kept', '', 0, 0); $ms = Until 15 { Has 'one that is kept' }; Must 'a copy is kept while it is on' ($ms -ge 0) "after $ms ms"
# Where nothing may be kept, the copy gets several times as long as one that is kept needs on this PC.
$long = [math]::Max(1000, 5 * $ms); $why = "a copy that is kept was in the file after $ms ms"; Note 'how long a copy is waited for that must not come' "$long ms: $why"
[Clip]::Picture(640, 360); $ms = Until 20 { @(Entries)[0].type -eq 'image' }; Must 'a picture that is copied comes to the top of the list' ($ms -ge 0) "after $ms ms" # one that lay on the clipboard before is in the list already

# ---- Clearing all of it in the panel ----
Opens 'the history' { Ipc shell summon omarchy.clipboard '{}' }; Keys '+{DELETE}'; Pause 300 'somebody who knows the question'; Shot 'clear'; Keys '{ENTER}'
$ms = Until 15 { @(Entries).Count -eq 0 -and @(Get-ChildItem "$images\*.png" -ErrorAction SilentlyContinue).Count -eq 0 }; Shot 'cleared'; Closes
Check 'clearing the history empties the list and deletes the pictures' ($ms -ge 0) "after $ms ms, $(@(Entries).Count) entries, $(@(Get-ChildItem "$images\*.png" -ErrorAction SilentlyContinue).Count) pictures"

# ---- Off and on by the menu's rows. One that the menu doesn't offer does nothing ----
[Clip]::Text('before off', '', 0, 0); $null = Until 15 { Has 'before off' }; [Clip]::Picture(500, 300); $null = Until 20 { @(Get-ChildItem "$images\*.png" -ErrorAction SilentlyContinue).Count -gt 0 }; $there = Left-Over
$null = New-Item -ItemType Directory -Force "$dir\clipboard-open"; [IO.File]::WriteAllText("$dir\clipboard-open\clipboard.abc.txt", 'opened once')
Opens 'the menu' { Native C:\t\cmds\omarchy-menu.exe 'summon trigger.toggle.clipboard-history' }; Shot 'menu-on'; Closes
$null = Native C:\t\cmds\omarchy-menu.exe 'summon trigger.toggle.clipboard-history.off'; $ms = Until 15 { -not (Left-Over) -and (Watchers) -eq 0 }; Pause $long "nothing may come back: $why"; $left = Left-Over
Check 'the menu''s row turns it off: everything is deleted, and nothing comes back' ($there -and $ms -ge 0 -and -not $left -and (Switch-Says) -eq 'off') "there was: $there; gone after $ms ms; $long ms later: '$left'; $(Watchers) watchers; the switch says $(Switch-Says)"
Shot 'off-card'; [Clip]::Text('while off', '', 0, 0); Pause $long $why; Check 'a copy is not kept while it is off' (-not (Has 'while off') -and -not (Left-Over)) (Left-Over)
$null = Native 'C:\t\cmds\wl-copy.exe' '--sensitive -- 581439'; $got = Native $wl '--no-newline'; Check 'a code can still be cleared while it is off' ($got -ceq '581439' -and -not (Left-Over)) "the one who clears it hears '$got', exit $code; kept: '$(Left-Over)'"
Opens 'the menu' { Native C:\t\cmds\omarchy-menu.exe 'summon trigger.toggle.clipboard-history' }; Shot 'menu-off'; Closes

# Omarchy's own settings have the history on, and they count when the user's are lost.
$listed = { try { @((Still $own | ConvertFrom-Json).disabledPlugins) -contains 'omarchy.clipboard' } catch { $false } }
Stop-Process -Id $shell.Id -Force; [void]$shell.WaitForExit(20000); [IO.File]::WriteAllText($own, '{ "version": 1, broken'); $null = Start-Shell; $ms = Until 15 { (Watchers) -eq 2 }; [Clip]::Text('with broken settings', '', 0, 0); Pause $long $why
Check 'off holds when shell.json is broken' ($ms -ge 0 -and @(Entries).Count -eq 0 -and (Switch-Says) -eq 'off') "the shell ran $(Watchers) watchers, so it goes by Omarchy's settings; $(@(Entries).Count) entries; the switch says $(Switch-Says)"
Stop-Process -Id $shell.Id -Force; [void]$shell.WaitForExit(20000); Remove-Item $own; $null = Start-Shell; $null = Until 15 { (& $listed) -and (Watchers) -eq 0 }; [Clip]::Text('with new settings', '', 0, 0); Pause $long $why
Check 'and when it is gone, and is written into the new one' ((& $listed) -and (Watchers) -eq 0 -and @(Entries).Count -eq 0) "listed: $(& $listed), $(Watchers) watchers, $(@(Entries).Count) entries"

# ---- On again, and "delete", which leaves the switch alone ----
$null = Native C:\t\cmds\omarchy-menu.exe 'summon trigger.toggle.clipboard-history.on'; $ms = Until 20 { (Watchers) -eq 2 }; [Clip]::Text('on again', '', 0, 0); $kept = Until 15 { Has 'on again' }; Shot 'on-card'
Check 'the menu''s other row turns it on, and it is back at once' ($ms -ge 0 -and $kept -ge 0 -and -not (& $listed)) "the watchers run after $ms ms, a copy is kept after $kept ms"
Stop-Process -Id $shell.Id -Force; [void]$shell.WaitForExit(20000); $gone = Until 10 { (Watchers) -eq 0 }; Check 'the watchers end with the shell' ($gone -ge 0) "after $gone ms"; $null = Native $ours 'clipboard-history delete'; $one = "$code $err"; $left = Left-Over; $null = Native $ours 'clipboard-history delete'
Check '"delete" without a shell deletes and leaves the switch, and a second one has nothing to do' ($one.Trim() -eq '0' -and $code -eq 0 -and -not $left -and (Switch-Says) -eq 'on') "exit $one, then $code $err; left: '$left'; the switch says $(Switch-Says)"
Check-Omarchy 'after'
