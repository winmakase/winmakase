# Noren in the Sandbox, on windows noren-try starts itself. crates/noren-win/sandbox/pack.ps1 writes this file from the
# template beside it: edit that one. Each part gives numbers from the profile and fails over its budget.
$parts = '@@PARTS@@'.Split(' ')
$sum = '@@HASH@@'
$exe = 'C:\t\tiler\noren-try.exe'
$ours = "$env:TEMP\noren-$PID"; New-Item -ItemType Directory -Force $ours | Out-Null
$is = (Get-FileHash $exe -Algorithm SHA256).Hash
Check 'the program here is the one that was packed' ($is -eq $sum) $is
$clock = [Diagnostics.Stopwatch]::StartNew()
$try = $null; $bad = New-Object Collections.ArrayList; $talk = $null

# ---- Talking to noren-try ----

function Open-Try([string]$Name, [string]$More = '') {
  $script:talk = "$Out\$Name.talk.txt"
  $i = New-Object Diagnostics.ProcessStartInfo $exe, "--profile $ours\$Name.log $More"
  $i.UseShellExecute = $false; $i.CreateNoWindow = $true; $i.WorkingDirectory = 'C:\Windows'
  $i.RedirectStandardInput = $true; $i.RedirectStandardOutput = $true; $i.RedirectStandardError = $true
  $script:try = [Diagnostics.Process]::Start($i)
}
function Ask([string]$Line) {
  $try.StandardInput.WriteLine($Line); $r = $try.StandardOutput.ReadLineAsync()
  # Nothing it is asked takes this long. Without a limit a stuck noren-try would hold the Sandbox until the rig ends the run.
  if (-not $r.Wait(40000)) { throw "no answer to '$Line' in 40 s" }
  $a = $r.Result; if ($null -eq $a) { throw "noren-try ended at '$Line': $($try.StandardError.ReadToEnd())" }
  [IO.File]::AppendAllText($talk, "$([int]$clock.ElapsedMilliseconds) > $Line`r`n  $a`r`n"); $a
}
# A step that has to work.
function Must([string]$Line) { $a = Ask $Line; if ($a -notmatch '^ok') { [void]$bad.Add("$Line -> $a") }; $a -replace '^(ok|no) ?', '' }
# What the profile said since the last time: when, for which request, what, and its fields.
function Lines {
  $n = [int](Must 'lines'); $all = @()
  for ($i = 0; $i -lt $n; $i++) {
    $l = $try.StandardOutput.ReadLine(); [IO.File]::AppendAllText($talk, "    $l`r`n"); $w = $l.Split(' ', 4); $f = @{}
    if ($w.Count -gt 3) { foreach ($m in [regex]::Matches($w[3], '(\w+)=("[^"]*"|\S+)')) { $f[$m.Groups[1].Value] = $m.Groups[2].Value.Trim('"') } }
    $all += [pscustomobject]@{ at = [long]$w[0]; press = $w[1]; what = $w[2]; more = $w[3]; f = $f }
  }
  $all
}
# Windows that were given up on.
function Let-Go($Lines) { @($Lines | Where-Object { $_.what -eq 'gave-up' -or ($_.what -eq 'odd' -and $_.f.what -eq 'let-go') }) }
function Close-Try([string]$Name) {
  $try.StandardInput.WriteLine('quit'); $left = $try.StandardOutput.ReadToEnd().Trim(); if (-not $try.WaitForExit(8000)) { [void]$bad.Add('it did not end'); $try.Kill() }
  Note "$Name, the desk's own counts" $left
  if ($left -notmatch 'refused_twice: 0, has_key: true') { [void]$bad.Add('Windows refused the foreground after our own key') }
  if ($left -notmatch 'opened: [1-9]\d*, strangers: 0 ') { [void]$bad.Add('the desk opened a program that is not ours, or none at all') }
  $e = $try.StandardError.ReadToEnd(); if ($e) { [void]$bad.Add("it said: $e") }
  Copy-Item "$ours\$Name.*" $Out
}
function Names([string]$With, [int]$Count) { (1..$Count | ForEach-Object { "$With$_" }) -join ',' }
function Stats($Values) {
  $s = @($Values | Sort-Object); if (-not $s) { return 'none' }
  $at = { param($p) $s[[math]::Min($s.Count, [math]::Ceiling($p * $s.Count)) - 1] }
  'p50 {0:0.0}, p95 {1:0.0}, max {2:0.0} of {3}' -f (& $at 0.5), (& $at 0.95), $s[-1], $s.Count
}
function Median($Values) { $s = @($Values | Sort-Object); if ($s) { $s[[math]::Floor(($s.Count - 1) / 2)] } else { -1 } }
# The median against a budget that grows with how slow this machine is right now, as the rig's own limits do.
function Budget([string]$Name, $Values, [double]$Max) {
  # No more than fourfold: one bad moment has been seen to say 17, and then no budget means anything.
  $m = Median $Values; $slow = [math]::Min(4, [math]::Max($slowAtStart, (Slowness)))
  Check $Name ($m -ge 0 -and $m -le $Max * $slow) "$(Stats $Values) ms, budget for the median $Max x $slow"
}
# Milliseconds from each request to the line of this kind that follows from it.
function After($Lines, [string]$What) {
  $asks = @{}
  foreach ($l in $Lines) { if ($l.what -eq 'ask') { $asks[$l.press] = $l } elseif ($l.what -eq $What -and $asks[$l.press] -and -not $l.f.expired) { ($l.at - $asks[$l.press].at + [int]$asks[$l.press].f.took_us) / 1000 } }
}
function Calls($Lines) { $n = 0; $Lines | Where-Object { $_.what -eq 'place' } | ForEach-Object { $n += [int]$_.f.calls }; $n }
function Part([string]$Name, [scriptblock]$Do) {
  if ($Name -notin $parts) { return }
  $bad.Clear(); $from = $clock.Elapsed.TotalSeconds
  try { & $Do } catch { [void]$bad.Add("$_ $($_.ScriptStackTrace)") }
  if ($try -and -not $try.HasExited) { $try.Kill() }
  Check "${Name}: every step went as it should" ($bad.Count -eq 0) $(if ($bad.Count) { "$($bad.Count): $(($bad | Select-Object -First 6) -join ' | ')" } else { "$([int]($clock.Elapsed.TotalSeconds - $from)) s" })
}

# ---- The parts ----

# What windows that nobody looks at cost: up to fifty of them on a special workspace, beside five on two ordinary ones.
Part 'many' {
  Open-Try 'many'; Must 'apart special:agent' | Out-Null; $a = Names a 3; $b = Names b 2; $agents = @(); $mean = @{}
  foreach ($x in $a.Split(',')) { Must "app $x" | Out-Null }; Must 'workspace 2' | Out-Null; Must 'settle' | Out-Null; foreach ($x in $b.Split(',')) { Must "app $x" | Out-Null }
  foreach ($x in 'a1', 'b1') { Must "focus $x" | Out-Null; Must 'settle' | Out-Null }
  function Looks { $f = @{}; foreach ($m in [regex]::Matches((Must 'stats'), '(\w+): (\d+)')) { $f[$m.Groups[1].Value] = [long]$m.Groups[2].Value }; $f }
  foreach ($count in 0, 20, 50) {
    while ($agents.Count -lt $count) { $x = "s$($agents.Count + 1)"; Must "app $x" | Out-Null; Must "send $x special:agent" | Out-Null; Must 'settle' | Out-Null; $agents += $x }
    $n = 5 + $count; Must 'focus b1' | Out-Null; Must 'settle' | Out-Null; Must 'rest 1500' | Out-Null; Lines | Out-Null; $hidden = $(if ($count) { ",$($agents -join ',')" })
    foreach ($x in $agents) { Must "tell $x trace on" | Out-Null }; $from = Looks
    foreach ($i in 1..15) { foreach ($to in 1, 2) { Must "workspace $to" | Out-Null; Must 'settle' | Out-Null; Must 'rest 100' | Out-Null } }
    $to = Looks; foreach ($x in $agents) { Must "tell $x trace off" | Out-Null }; $l = Lines; Must "expect shown=$b hidden=$a$hidden front=b1" | Out-Null
    $looks = $to.looks - $from.looks; $mean[$n] = ($to.looks_us - $from.looks_us) / $looks / 1000
    Note "$n windows: a look in 30 switches" ('{0:0.00} ms on average, {1} looks, {2} windows asked everything' -f $mean[$n], $looks, ($to.read - $from.read))
    Budget "$n windows: a switch is in place" @(After $l 'settled') @@SWITCH3@@
    if ($count) { $t = @([regex]::Matches((Must 'heard TRACE'), '(s\d+) TRACE (\d+)([^;]*)')); $told = @($t | Where-Object { $_.Groups[2].Value -ne '0' }); Check "$n windows: nothing is asked of the $count nobody sees" ($t.Count -eq $count -and $told.Count -eq 0) "$($told.Count) of $($t.Count) got messages: $(($told | Select-Object -First 3 | ForEach-Object { $_.Value }) -join '; ')" }
  }
  Note 'the longest look of all' "$((Looks).longest_look_us / 1000) ms, windows opening included"
  Check 'a look does not grow with the windows nobody sees' ($mean[55] - $mean[5] -le 1 * [math]::Max($slowAtStart, (Slowness))) ('{0:0.00} ms with 5, {1:0.00} with 25, {2:0.00} with 55' -f $mean[5], $mean[25], $mean[55])
  $from = Looks; Lines | Out-Null; foreach ($i in 1..6) { Must 'wait 5000' | Out-Null }; $to = Looks; $l = Lines
  Check 'no call in a quiet half minute with 55 windows' ((Calls $l) -eq 0) "$(Calls $l) position calls"
  Note '55 windows: a quiet half minute' "$($to.looks - $from.looks) looks, $([math]::Round(($to.looks_us - $from.looks_us) / 1000, 1)) ms in all, $($to.read - $from.read) windows asked everything"; Close-Try 'many'
}

# Two full workspaces, forth and back.
Part 'switch' {
  foreach ($n in 3, 10) {
    $name = "switch-$n"; Open-Try $name; $a = Names a $n; $b = Names b $n
    foreach ($x in $a.Split(',')) { Must "app $x" | Out-Null }
    Must 'workspace 2' | Out-Null; Must 'settle' | Out-Null
    foreach ($x in $b.Split(',')) { Must "app $x" | Out-Null }
    foreach ($x in 'a1', 'b1') { Must "focus $x" | Out-Null; Must 'settle' | Out-Null }
    Must 'rest' | Out-Null; Lines | Out-Null
    foreach ($i in 1..20) {
      Must 'workspace 1' | Out-Null; Must 'settle' | Out-Null; Must "expect shown=$a hidden=$b front=a1" | Out-Null
      Must 'workspace 2' | Out-Null; Must 'settle' | Out-Null; Must "expect shown=$b hidden=$a front=b1" | Out-Null
    }
    Must 'rest' | Out-Null; $l = Lines
    Must "expect shown=$b hidden=$a front=b1 pixels" | Out-Null; Shot $name
    $places = @($l | Where-Object { $_.what -eq 'place' })
    Budget "$n windows a workspace: a switch is in place" @(After $l 'settled') $(if ($n -eq 3) { @@SWITCH3@@ } else { @@SWITCH10@@ })
    $let = @($l | Where-Object { $_.what -eq 'settled' -and $_.f.left -ne '0' }).Count; Check "$n windows a workspace: none was let be where it was" ($let -eq 0) "$let of 40 switches"
    Check "$n windows a workspace: one call for each window" ((Calls $l) -le 40 * (2 * $n + 1)) "$(Calls $l) calls in 40 switches of $(2 * $n) windows, in $($places.Count) batches"
    Note "$n windows a workspace: until the calls of a batch returned, ms" (Stats @($places | ForEach-Object { [int]$_.f.took_us / 1000 }))
    Note "$n windows a workspace: until Windows agreed on the focus, ms" (Stats @(After $l 'focus'))
    $told = @($l | Where-Object { $_.what -eq 'reveal' }).Count
    Check "$n windows a workspace: Chromium is told once a switch" ($told -eq 40) "$told times"
    Note "$n windows a workspace: second attempts" (@($l | Where-Object { $_.what -eq 'settled' } | ForEach-Object { [int]$_.f.retried }) | Measure-Object -Sum).Sum
    Note "$n windows a workspace: where the windows are" (Must 'view')
    Close-Try $name
  }
}

# The ways to move the foreground, from a thread nobody pressed a key for.
Part 'front' {
  $apps = foreach ($n in 'one', 'two') {
    $i = New-Object Diagnostics.ProcessStartInfo $exe, "app $n at=$(if ($n -eq 'one') { 100 } else { 900 }),200,700,500"; $i.UseShellExecute = $false; $i.CreateNoWindow = $true; $i.RedirectStandardInput = $true; $i.RedirectStandardOutput = $true; $i.WorkingDirectory = 'C:\Windows'
    $p = [Diagnostics.Process]::Start($i); $p.StandardInput.WriteLine('go'); [pscustomobject]@{ p = $p; hwnd = $p.StandardOutput.ReadLine().Split(' ')[1]; rest = $p.StandardOutput.ReadToEndAsync() }
  }
  $said = @(& C:\t\tiler\front.exe $apps[0].hwnd $apps[1].hwnd 200); $said | Set-Content "$Out\front.txt"
  foreach ($a in $apps) { $a.p.StandardInput.Close(); if (-not $a.p.WaitForExit(5000)) { $a.p.Kill() } }
  foreach ($s in $said -match '^TROUBLE') { [void]$bad.Add($s) }
  # Without these keys the bare call always works, and the probe would show nothing.
  $keys = ($apps | ForEach-Object { [regex]::Matches($_.rest.Result, 'KEY 74 ').Count } | Measure-Object -Sum).Sum
  Check 'the windows in front got the keys typed before each try' ($keys -ge 3200) "$keys of 3200"
  foreach ($s in $said -match '^(LOCK|FRONT)') { Note "foreground, $($s.Split(' ')[1])" $s }
  foreach ($way in @@SURE@@) { $row = "$($said -match "^FRONT $way ")"; Check "foreground by ${way}: every time" ($row -match 'became=200 of=200 ') $row }
}

# A chord caught by a hook, and a key typed right after it.
Part 'keys' {
  foreach ($way in 'leader', 'claim') {
    $said = @(& C:\t\tiler\keys.exe $exe "$ours\keys-$way.log" $way 20); $said | Set-Content "$Out\keys-$way.txt"; Copy-Item "$ours\keys-$way.log" $Out
    foreach ($s in $said -match '^TROUBLE') { [void]$bad.Add("${way}: $s") }
    $rows = @($said -match '^KEYS'); foreach ($r in $rows) { Note "${way}: $($r.Substring(5).Split(' ')[0])" $r.Substring(5) }
    Check "${way}: the chords were all tried" ($rows.Count -eq 12) $rows.Count
    $late = @($rows | Where-Object { $_ -match 'after=(20|50) ' -and $_ -notmatch 'reached=20 ' })
    Check "${way}: a key typed 20 ms after the chord always reaches the new window" ($late.Count -eq 0) ($late -join '; ')
    $f = @(Get-Content "$Out\keys-$way.log" | Where-Object { $_ -match '^\d+ \d+ focus .*after_ms=(\d+)' } | ForEach-Object { [int]$Matches[1] })
    $e = @(Get-Content "$Out\keys-$way.log" | Where-Object { $_ -match 'focus .*expired' }).Count
    Check "${way}: Windows agreed to every focus change" ($e -eq 0 -and $f.Count -ge 240) "$($f.Count) agreed, $e expired"
    Budget "${way}: until Windows agreed" $f @@FOCUS@@
  }
}

# A focus that the mouse brings has no key behind it. How often does Windows refuse the plain call, and what does our own key cost then?
# With nobody else hearing the keys, with a program that hears each one first and passes it on, and with one that is slow to.
Part 'mouse' {
  Open-Try 'mouse'; Must 'app a' | Out-Null; Must 'app b' | Out-Null; Must 'follow on' | Out-Null; Must 'settle' | Out-Null; Must 'rest' | Out-Null; $never = 0
  $to = @(foreach ($n in 'b', 'a') { [Desk]::Visible() | Where-Object { $_.Title -eq "noren-try $n" } | Select-Object -First 1 })
  # Not in $w: the rig's Until has a stopwatch of that name, which is the one its block would see.
  foreach ($other in -1, 0, 15) {
    $hook = $null; $who = switch ($other) { -1 { 'nobody else hears the keys' } 0 { 'another program hears each key first' } default { "one that takes $other ms for each" } }
    if ($other -ge 0) {
      $i = New-Object Diagnostics.ProcessStartInfo 'C:\t\tiler\keys.exe', "hook $other"; $i.UseShellExecute = $false; $i.CreateNoWindow = $true; $i.RedirectStandardInput = $true; $i.RedirectStandardOutput = $true; $i.WorkingDirectory = 'C:\Windows'
      $hook = [Diagnostics.Process]::Start($i); if ($hook.StandardOutput.ReadLine() -ne 'ok') { [void]$bad.Add('no second keyboard hook') }
    }
    foreach ($before in 'nothing', 'a key', 'a click') {
      Lines | Out-Null
      foreach ($i in 0..39) {
        $goal = $to[$i % 2]; switch ($before) { 'a key' { Keys 'j' } 'a click' { [Desk]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [Desk]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero) } }; Start-Sleep -Milliseconds 80
        [Desk]::SetCursorPos($goal.X + [int]($goal.W / 2), $goal.Y + [int]($goal.H / 2)) | Out-Null; [Desk]::mouse_event(1, 3, 3, 0, [UIntPtr]::Zero)
        if ((Until 1 { [long][Desk]::GetForegroundWindow() -eq [long]$goal.Handle }) -lt 0) { $never++ }; Start-Sleep -Milliseconds 60
      }
      $f = @(Lines | Where-Object { $_.what -eq 'focus' }); $k = @($f | Where-Object { $_.f.key -ne 'no' }); $ms = { param($Of, $What, $By) Stats @($Of | Where-Object { $_.f[$What] } | ForEach-Object { [int]$_.f[$What] / $By }) }
      Note "mouse, $who, after $($before)" ("our key needed $($k.Count) of $($f.Count) times ($(($k | Group-Object { $_.f.key } | ForEach-Object { "$($_.Count) $($_.Name)" }) -join ', ')); the plain call, ms: $(& $ms $f 'call_us' 1000); " +
        "there without the key, ms: $(& $ms @($f | Where-Object { $_.f.key -eq 'no' }) 'after_ms' 1); with it: $(& $ms $k 'after_ms' 1), of which the key was on its way $(& $ms $k 'key_us' 1000) and the second call took $(& $ms $k 'again_us' 1000)")
    }
    if ($hook) { $hook.StandardInput.Close(); if (-not $hook.WaitForExit(5000)) { $hook.Kill() } }
  }
  Check 'the mouse always brings the focus' ($never -eq 0) "$never of 360 times it did not"; Close-Try 'mouse'
}

# The first click on a window that has never been in front (clicked.ps1). Noren has no keys, so the key is a request here.
Part 'clicked' {
  . C:\t\tiler\clicked.ps1
  foreach ($on in 'off', 'on') {
    Open-Try "clicked-$on"; Must "follow $on" | Out-Null
    First-Clicks "follow-$on" 20 { param($Name, $More) [long](Must "app $Name $More") } { [long](Must 'front') } { Must 'close' | Out-Null } { Must 'settle' | Out-Null; Start-Sleep -Milliseconds 60 }
    Close-Try "clicked-$on"
  }
}

# A window that closes gives the focus to one that is hidden, unless Noren is first.
Part 'close' {
  Open-Try 'close'; Must 'app v2' | Out-Null; Must 'workspace 2' | Out-Null; Must 'settle' | Out-Null; Must 'app h1' | Out-Null
  foreach ($how in 'Noren closes it', 'it closes itself', 'it is killed') {
    $times = if ($how -eq 'it is killed') { 10 } else { 30 }; $up = @(); $longest = @(); Lines | Out-Null; $n = 0
    foreach ($i in 1..$times) {
      Must 'focus v2' | Out-Null; Must 'settle' | Out-Null; $x = "x$(($n++))-$($how.Split(' ')[-1])"
      Must "app $x" | Out-Null; Must 'focus h1' | Out-Null; Must 'settle' | Out-Null; Must "focus $x" | Out-Null; Must 'settle' | Out-Null; Must 'rest 60' | Out-Null
      Must 'watch h1' | Out-Null
      # A key typed by another program into the window that goes, or Windows refuses us nothing.
      Must 'heard KEY' | Out-Null; Keys 'j'; if ((Until 1 { (Must 'heard KEY') -match "$x KEY 74 " }) -lt 0) { [void]$bad.Add("$x got no key") }
      Must 'mark gone' | Out-Null
      switch ($how) { 'Noren closes it' { Must "close $x" | Out-Null } 'it closes itself' { Must "tell $x quit" | Out-Null } default { Must "kill $x" | Out-Null } }
      Must 'until 3000 shown=v2 hidden=h1 front=v2' | Out-Null; Must 'rest 100' | Out-Null
      if ((Must 'watched') -match 'times=(\d+) longest_ms=([\d.]+)') { $up += [int]$Matches[1]; $longest += [double]$Matches[2] }
    }
    $l = Lines; $times_up = @($up | Where-Object { $_ }).Count
    if ($how -eq 'Noren closes it') { Check "${how}: the hidden window never shows" ($times_up -eq 0) "$times_up of $times, longest $($longest | Measure-Object -Maximum | ForEach-Object Maximum) ms" }
    else {
      Note "${how}: the hidden window came up" "$times_up of $times"
      Budget "${how}: the hidden window is gone again" $longest @@SURFACED@@
      # After each mark the first line is from when Noren saw it, and the first focus line is Noren putting it right.
      $f = @(); $all = @(); $mark = 0; $saw = 0
      foreach ($k in $l) {
        if ($k.what -eq 'mark') { $mark = $k.at; $saw = 0; continue }; if (-not $mark) { continue }
        if (-not $saw) { $saw = $k.at - [int]$k.f.took_us }
        if ($k.what -eq 'focus') { if ($k.f.expired) { [void]$bad.Add("${how}: a focus request expired") } else { $f += ($k.at - $saw) / 1000; $all += ($k.at - $mark) / 1000 }; $mark = 0 }
      }
      Budget "${how}: from seeing it until the right window has the focus" $f @@REFOCUS@@
      Note "${how}: from telling it to go until then, ms" (Stats $all)
    }
    Note "${how}: intruders Noren saw, ms" (Stats @($l | Where-Object { $_.what -eq 'intruder' } | ForEach-Object { [int]$_.f.above_ms }))
  }
  Close-Try 'close'
}

# It outranks the backdrop, so it is left alone and shows everywhere.
Part 'ontop' {
  Open-Try 'ontop'; Must 'app a1' | Out-Null; Must 'app t topmost at=300,300,400,300' | Out-Null; Must 'workspace 2' | Out-Null; Must 'settle' | Out-Null; Must 'app b1' | Out-Null
  Must 'focus a1' | Out-Null; Must 'settle' | Out-Null; Must 'rest' | Out-Null; Must 'tell t trace on' | Out-Null
  foreach ($i in 1..10) {
    Must 'workspace 2' | Out-Null; Must 'settle' | Out-Null; Must 'expect shown=b1,t hidden=a1 ontop=t front=b1' | Out-Null
    Must 'workspace 1' | Out-Null; Must 'settle' | Out-Null; Must 'expect shown=a1,t hidden=b1 ontop=t front=a1 pixels' | Out-Null
  }
  Must 'tell t trace off' | Out-Null; Must 'wait 100' | Out-Null; $t = Must 'heard TRACE'
  Check 'an always-on-top window is not touched' ($t -match ' TRACE 0 ?$') $t
  $v = Must 'view'; Check 'it is listed as always on top' ($v -match 't#\d+ .*?AlwaysOnTop') $v
  # A visible one that becomes one, and is one no longer.
  Must 'tell a1 topmost on' | Out-Null; Must 'until 2000 ontop=a1' | Out-Null; Must 'wait 150' | Out-Null; Must 'rest' | Out-Null; $v = Must 'view'; Check 'one that stays on top is left alone from then on' ($v -match 'a1#\d+ .*?AlwaysOnTop') $v
  Must 'workspace 2' | Out-Null; Must 'settle' | Out-Null; Must 'expect shown=a1,b1,t' | Out-Null
  Must 'tell a1 topmost off' | Out-Null; Must 'rest' | Out-Null; Must 'expect shown=a1,b1,t' | Out-Null
  Note 'one that is always on top for a while ends up' (Must 'view'); Close-Try 'ontop'
}

# A hidden window that raises itself.
Part 'raise' {
  Open-Try 'raise'; Must 'app a1' | Out-Null; Must 'workspace 2' | Out-Null; Must 'settle' | Out-Null; Must 'app h1' | Out-Null; Must 'focus a1' | Out-Null; Must 'settle' | Out-Null; Must 'rest' | Out-Null; Lines | Out-Null
  Must 'watch h1' | Out-Null
  foreach ($i in 1..5) { Must 'wait 1100' | Out-Null; Must 'tell h1 raise' | Out-Null; Must 'wait 100' | Out-Null }
  Note 'raising itself the ordinary way, 5 times' (Must 'watched'); Must 'expect shown=a1 hidden=h1 front=a1' | Out-Null; $longest = @()
  foreach ($i in 1..20) {
    Must 'wait 1100' | Out-Null; Must 'watch h1' | Out-Null; Must 'tell h1 flip' | Out-Null; Must 'wait 60' | Out-Null; Must 'until 1000 shown=a1 hidden=h1 front=a1' | Out-Null
    if ((Must 'watched') -match 'times=(\d+) longest_ms=([\d.]+)') { if ($Matches[1] -ne '0') { $longest += [double]$Matches[2] } }
  }
  $l = Lines; Budget 'one that turns always-on-top on and off is back under' $longest @@SURFACED@@
  Note 'as Noren saw it, ms' (Stats @($l | Where-Object { $_.what -eq 'intruder' } | ForEach-Object { [int]$_.f.above_ms }))
  Check 'it is put back every time and not given up on' ((Let-Go $l).Count -eq 0) "$(Calls $l) calls"
  # One that never stops.
  Must 'app p pushy' | Out-Null; Must 'rest' | Out-Null; Must 'focus a1' | Out-Null; Must 'settle' | Out-Null; Lines | Out-Null; Must 'send p 2' | Out-Null; Must 'rest 1500' | Out-Null
  $l = Lines; $g = @(Let-Go $l)
  Check 'one that never stops is let go' ($g.Count -eq 1 -and $g[0].f.how -eq 'moved-back') "$(($g | ForEach-Object more) -join '; ') after $(Calls $l) calls"
  Must 'workspace 2' | Out-Null; Must 'settle' | Out-Null; Must 'rest 1500' | Out-Null; $n = Calls (Lines); Must 'wait 2000' | Out-Null; $n2 = Calls (Lines)
  Check 'and then there is peace' ($n2 -eq 0) "$n calls for the next switch, $n2 in the 2 s after it"
  Close-Try 'raise'
}

# One window that takes no messages, coming or going, while the others move.
Part 'hung' {
  Open-Try 'hung'; foreach ($x in 'a1', 'a2', 's') { Must "app $x" | Out-Null }; Must 'workspace 2' | Out-Null; Must 'settle' | Out-Null; foreach ($x in 'b1', 'b2') { Must "app $x" | Out-Null }
  foreach ($x in 'b1', 'a1') { Must "focus $x" | Out-Null; Must 'settle' | Out-Null }; Must 'rest' | Out-Null; Lines | Out-Null
  $others = @(); $woke = @()
  foreach ($hang in 150, 400, 700, 700, 700, 700, 7000, 7000) {
    foreach ($side in 'going', 'coming') {
      $to, $shown, $hidden = if ($side -eq 'going') { 2, 'b1,b2', 'a1,a2' } else { 1, 'a1,a2', 'b1,b2' }
      Must "tell s hang $hang" | Out-Null; Must 'wait 20' | Out-Null; if ($hang -gt 5000) { Must 'wait 5600' | Out-Null }
      Must "workspace $to" | Out-Null; $others += [double](Must "until 1000 shown=$shown hidden=$hidden")
      if ($hang -gt 5000) { Shot "hung-$side" }
      $s = if ($side -eq 'going') { "shown=$shown hidden=$hidden,s" } else { "shown=$shown,s hidden=$hidden" }
      $woke += [double](Must "until 9000 $s"); Must 'rest' | Out-Null
      $v = Must 'view'; if ($v -match '(Fights|RefusesSize)') { [void]$bad.Add("after $hang ms $side it was given up on: $v") }
    }
  }
  $l = Lines
  Budget 'the others are in place while one hangs' $others @@HUNG@@
  Note 'from then until the one that hung was in place too, ms' ($woke -join ' ')
  $longest = ($l | Where-Object { $_.what -eq 'place' } | ForEach-Object { [int]$_.f.took_us / 1000 } | Measure-Object -Maximum).Maximum
  Check 'no batch of calls waits for it' ($longest -lt 500) "longest $longest ms"
  Must 'tell s hang 3000' | Out-Null; Must 'wait 20' | Out-Null; Must 'focus s' | Out-Null; Must 'wait 400' | Out-Null; Must 'workspace 2' | Out-Null
  Note 'focus asked of one that hangs, then another workspace' (Must 'until 2000 shown=b1,b2 hidden=a1,a2'); Must 'wait 3000' | Out-Null; Must 'rest' | Out-Null
  Must 'expect shown=b1,b2 hidden=a1,a2,s' | Out-Null
  Note 'and the profile says' ((Lines | ForEach-Object { "$($_.press) $($_.what) $($_.more)" }) -join '; ')
  Close-Try 'hung'
}

# Windows' own switcher, onto a window of a hidden workspace.
Part 'alttab' {
  Open-Try 'alttab'; foreach ($x in 'v1', 'v2') { Must "app $x" | Out-Null }; Must 'workspace 2' | Out-Null; Must 'settle' | Out-Null; foreach ($x in 'h1', 'h2') { Must "app $x" | Out-Null }
  $alone = @(); $risen = @()
  foreach ($i in 1..12) {
    Must 'focus h1' | Out-Null; Must 'settle' | Out-Null; Must 'focus v1' | Out-Null; Must 'settle' | Out-Null; Must 'rest' | Out-Null; Lines | Out-Null; Must 'watch h1,h2' | Out-Null
    Must 'alttab 1' | Out-Null; Must 'until 3000 shown=h1,h2 hidden=v1,v2 front=h1' | Out-Null; Must 'rest 200' | Out-Null
    if ((Must 'watched') -match 'h1 times=\d+ longest_ms=\S+ total_ms=([\d.]+); h2 times=\d+ longest_ms=\S+ total_ms=([\d.]+)') { $alone += [double]$Matches[1] - [double]$Matches[2] }
    $l = Lines; $up = $l | Where-Object { $_.what -eq 'mark' } | Select-Object -Last 1; $r = $l | Where-Object { $_.what -eq 'reveal' } | Select-Object -Last 1; if ($r) { $risen += ($r.at - $up.at) / 1000 } else { [void]$bad.Add('no reveal after Alt+Tab') }
  }
  Budget 'the chosen window is alone on screen' $alone @@ALONE@@
  Budget 'from letting go of Alt until its whole workspace is up' $risen @@ALTTAB@@
  Must 'expect shown=h1,h2 pixels' | Out-Null; Shot 'alttab'; Close-Try 'alttab'
}

# What goes wrong with single windows.
Part 'odd' {
  Open-Try 'odd'; Must 'app a1' | Out-Null; Must 'app wide least=1400,300' | Out-Null; Must 'rest' | Out-Null; Must 'expect shown=a1,wide' | Out-Null
  Note 'one that needs 1400' (Must 'view'); Must 'kill wide' | Out-Null
  Must 'app small most=500,400' | Out-Null; Must 'rest' | Out-Null; Must 'expect shown=a1,small' | Out-Null; Must 'kill small' | Out-Null
  Must 'app max maximized' | Out-Null; Must 'rest' | Out-Null; Must 'expect shown=a1,max pixels' | Out-Null; Note 'one that opens maximised' (Must 'view')
  Must 'tell max show maximized' | Out-Null; Must 'rest 600' | Out-Null; Note 'and maximises itself again' (Must 'view'); Must 'expect shown=a1,max' | Out-Null
  Must 'tell max show minimized' | Out-Null; Must 'rest' | Out-Null; Note 'minimised' (Must 'view'); Must 'focus max' | Out-Null; Must 'settle' | Out-Null; Must 'rest' | Out-Null; Must 'expect shown=a1,max front=max' | Out-Null; Must 'kill max' | Out-Null
  Must 'app fix fixed at=500,200,420,320' | Out-Null; Must 'rest' | Out-Null; Must 'expect shown=a1,fix' | Out-Null; Note 'one of a fixed size' (Must 'view'); Must 'kill fix' | Out-Null
  # Dialogs.
  Must 'app d asks' | Out-Null; Must 'focus d' | Out-Null; Must 'settle' | Out-Null; Must 'close d' | Out-Null; Must 'adopt d q' | Out-Null; Must 'rest' | Out-Null; Note 'a dialog' (Must 'view')
  Must 'focus d' | Out-Null; Must 'settle' | Out-Null; Must 'expect shown=a1,d,q front=q' | Out-Null
  Must 'workspace 2' | Out-Null; Must 'settle' | Out-Null; Must 'rest' | Out-Null; Must 'expect hidden=a1,d,q front=backdrop' | Out-Null; Shot 'empty-workspace'
  $s = [Desk]::Screen()[0]; $middle, $edge = [Desk]::Pixel(200, 200), [Desk]::Pixel(200, $s.B - 12)
  Check 'the taskbar is still there on an empty workspace' ("$middle" -ne "$edge") "the middle is $middle, the taskbar $edge"
  Must 'workspace 1' | Out-Null; Must 'settle' | Out-Null; Must 'rest' | Out-Null; Must 'expect shown=a1,d,q front=q' | Out-Null; Must 'kill d' | Out-Null; Must 'rest' | Out-Null
  # Fullscreen, floating, dragged.
  Must 'app f' | Out-Null; Must 'focus f' | Out-Null; Must 'fullscreen f' | Out-Null; Must 'settle' | Out-Null; Must 'expect shown=f front=f' | Out-Null; Note 'fullscreen' (Must 'view'); Must 'leave f' | Out-Null; Must 'settle' | Out-Null
  Must 'float f on' | Out-Null; Must 'settle' | Out-Null; Must 'rest' | Out-Null; Must 'expect shown=a1,f' | Out-Null; $was = Must 'view'
  Note 'dragged by its title' "$(Must 'drag f 150,120'), $was"; Must 'rest' | Out-Null; Must 'expect shown=a1,f' | Out-Null; Note 'and then' (Must 'view')
  Must 'float f off' | Out-Null; Must 'settle' | Out-Null; Must 'rest' | Out-Null; Must 'expect shown=a1,f' | Out-Null; Lines | Out-Null
  Note 'a tile dragged' (Must 'drag f 150,120'); Must 'rest' | Out-Null; Must 'expect shown=a1,f' | Out-Null; Note 'what that took' ((Lines | ForEach-Object { "$($_.what) $($_.more)" }) -join '; ')
  # One that goes back where it was.
  Must 'app st stubborn at=100,100,500,400' | Out-Null; Must 'rest 600' | Out-Null; $l = Lines; $v = Must 'view'
  Check 'one that always moves back is let go' ($v -match 'st#\d+ .*?Fights') "$(Calls $l) calls, $v"; Must 'kill st' | Out-Null
  Must 'app slow slow=40' | Out-Null; Must 'rest 600' | Out-Null; Must 'expect shown=a1,f,slow' | Out-Null; $v = Must 'view'; Check 'a slow one is waited for' ($v -notmatch 'slow#[^;]*(Fights|RefusesSize)') $v
  # A program that is not ours, in the job.
  Must 'run cm C:\Windows\System32\charmap.exe' | Out-Null; Must 'rest' | Out-Null; Must 'expect shown=a1,f,slow,cm' | Out-Null; Must 'workspace 2' | Out-Null; Must 'settle' | Out-Null; Must 'rest' | Out-Null; Must 'expect hidden=a1,f,slow,cm' | Out-Null
  Must 'workspace 1' | Out-Null; Must 'settle' | Out-Null; Must 'rest' | Out-Null; Must 'expect shown=a1,f,slow,cm' | Out-Null; Note 'with charmap' (Must 'view'); Shot 'odd'
  Close-Try 'odd'
}

# Two monitors where there is one, then one of the two, then none, then all again. Windows knows nothing of it.
Part 'monitors' {
  Open-Try 'monitors'; foreach ($x in 'a1', 'a2') { Must "app $x" | Out-Null }; Must 'workspace 5' | Out-Null; Must 'settle' | Out-Null; Must 'app h1' | Out-Null; Must 'workspace 1' | Out-Null; Must 'settle' | Out-Null; Must 'rest' | Out-Null; Lines | Out-Null
  Must 'watch h1' | Out-Null; $first = $null
  foreach ($to in 'split', 'left', 'split', 'none', 'split', 'whole') {
    Must "monitors $to" | Out-Null; Must 'rest' | Out-Null; $v = Must 'view'; Note "monitors $to" $v
    if ($to -ne 'none') { Must 'expect shown=a1,a2 hidden=h1' | Out-Null }
    if ($to -eq 'split' -and -not $first) {
      # A window of its own for the right one.
      Must 'focus a2' | Out-Null; Must 'settle' | Out-Null; Must 'go right' | Out-Null; Must 'settle' | Out-Null; Must 'app r1' | Out-Null; Must 'rest' | Out-Null; $first = Must 'view'; Must 'watched' | Out-Null; Must 'watch h1' | Out-Null
    } elseif ($to -eq 'split') { Must 'expect shown=r1' | Out-Null; Check 'both monitors have what they had' ($v -eq $first) "$v, and before $first" }
    elseif ($to -eq 'left') { Must 'expect hidden=r1' | Out-Null }
  }
  $w = Must 'watched'; Check 'the hidden window never shows meanwhile' ($w -match 'times=0 ') $w
  Note 'what was said' ((Lines | Where-Object { $_.what -in 'monitors', 'place' } | ForEach-Object { "$($_.what) $($_.more)" }) -join '; '); Close-Try 'monitors'
}

# The display itself: another size, a strip that a bar reserves, and no display for a while.
Part 'display' {
  # The desk's recorder, when the kit has it: what it writes here is a recording for noren-core's tests.
  $rec = if (Test-Path C:\t\tiler\deskrec.exe) { Start-Process C:\t\tiler\deskrec.exe -ArgumentList $Out -PassThru -WindowStyle Hidden }
  $i = New-Object Diagnostics.ProcessStartInfo 'C:\t\tiler\bar.exe'; $i.UseShellExecute = $false; $i.CreateNoWindow = $true; $i.RedirectStandardInput = $true; $i.RedirectStandardOutput = $true; $i.WorkingDirectory = 'C:\Windows'
  $bar = [Diagnostics.Process]::Start($i); $bar.StandardOutput.ReadLine() | Out-Null
  function Bar([string]$Line) { $bar.StandardInput.WriteLine($Line); if ($bar.StandardOutput.ReadLine() -ne 'ok') { [void]$bad.Add("the bar would not $Line") } }
  # Explorer does nothing about the first strip a window asks for.
  Bar 'reserve 26'; Start-Sleep 1; Bar 'release'; Start-Sleep 1
  Open-Try 'display' '--elevated boss'; $first = $try.StandardOutput.ReadLine(); if ($first -notmatch '^ok') { [void]$bad.Add("the elevated one: $first") }
  foreach ($x in 'h1', 'h2') { Must "app $x" | Out-Null }; Must 'float h2 on' | Out-Null; Must 'workspace 2' | Out-Null; Must 'settle' | Out-Null
  foreach ($x in 'a1', 'a2', 'f', 'm', 'n') { Must "app $x" | Out-Null }; Must 'float f on' | Out-Null; Must 'rest' | Out-Null; Must 'drag f 180,90' | Out-Null
  Must 'tell n show minimized' | Out-Null; Must 'rest' | Out-Null; Must 'focus a1' | Out-Null; Must 'settle' | Out-Null; Must 'rest' | Out-Null
  $up = 'shown=a1,a2,f,m,boss hidden=h1,h2 front=a1'; Must "expect $up" | Out-Null; Must 'expect shown=a2 pixels' | Out-Null; Lines | Out-Null; $was = Must 'view'; Note 'before' $was; Shot 'display-before'
  # Windows gives a monitor another name when it returns, and an elevated window is not ours to put back.
  function Same($View) { ($View -replace 'monitor \S+' -replace 'boss#[^;]*') -eq ($was -replace 'monitor \S+' -replace 'boss#[^;]*') }
  $shell = @(Get-Process explorer | ForEach-Object Id) -join ','
  # Does something to the display and waits until Noren has dealt with it. `rest` waits longer than anything that has been seen to follow.
  function Change([string]$What, [scriptblock]$Do, [int]$Rest = 1500, [double]$Max = 0) {
    Must 'watch h1,h2' | Out-Null; Must 'screen seen' | Out-Null; & $Do; Must 'screen 15000' | Out-Null; Must "rest $Rest" | Out-Null; Must "until 3000 $up" | Out-Null; Must 'expect shown=a2 pixels' | Out-Null
    $w = Must 'watched'; $l = Lines; $m = @($l | Where-Object { $_.what -eq 'monitors' })
    Check "${What}: no hidden window shows" ([regex]::Matches($w, 'times=0 ').Count -eq 2) $w
    Check "${What}: nobody is given up on" ((Let-Go $l).Count -eq 0) ((Let-Go $l | ForEach-Object more) -join '; ')
    $said = ($l | Where-Object { $_.what -in 'monitors', 'place', 'focus', 'settled', 'gave-up', 'odd' } | ForEach-Object { "$($_.at) $($_.what) $($_.more)" }) -join '; '
    Note "${What}: settled, ms after the first sign" (@($m | ForEach-Object { "$($_.f.settled_ms) and ours in place at $($_.f.rebuilt_ms)" }) -join ', then '); Note "${What}: what was said" $said; Note "${What}: then" (Must 'view')
    if ($Max) { Check "${What}: the wait is no longer than it says" ($m.Count -gt 0 -and [int]$m[0].f.settled_ms -le $Max) "$($m[0].f.settled_ms) ms, at most $Max" }
    Shot "display-$($What -replace '\W+', '-')"
  }
  Change 'smaller' { Ask-Host 'resize 1500 900' }
  Must 'tell a2 hang 9000' | Out-Null
  Change 'larger again, while a window hangs' { Ask-Host 'resize 1940 1110' } 4000
  $v = Must 'view'; Check 'after two sizes everything is where it was' (Same $v) "$v, and before $was"
  Change 'a strip reserved' { Bar 'reserve 26' } 600 1000
  Change 'the strip released' { Bar 'release' } 600 1000
  $v = Must 'view'; Check 'after the strip everything is where it was' (Same $v) "$v, and before $was"
  # While it is away a window is minimised, as Windows can do with those of a monitor that goes.
  Must 'watch h1,h2' | Out-Null; Must 'screen seen' | Out-Null; Ask-Host 'disconnect'; $gone = Must 'screen 15000'; Must 'tell m show minimized' | Out-Null; Start-Sleep 4
  $w = Must 'watched'; $l = Lines; Note 'the display is gone' "$gone; $(($l | ForEach-Object { "$($_.at) $($_.what) $($_.more)" }) -join '; ')"; Note 'and there are' (Must 'view'); Note 'and the hidden windows meanwhile' $w
  Change 'the display is back' { Ask-Host 'connect'; if ((Until 30 { [Desk]::InputDesktop() -eq 'Default' }) -lt 0) { [void]$bad.Add('the desktop did not come back') } } 4000
  $v = Must 'view'; Check 'with the display back everything is where it was' (Same $v) "$v, and before $was"
  Note 'Explorer before and after' "$shell, $(@(Get-Process explorer -ErrorAction SilentlyContinue | ForEach-Object Id) -join ',')"
  foreach ($i in 1..3) { Must 'workspace 1' | Out-Null; Must 'settle' | Out-Null; Must 'expect shown=h1,h2 hidden=a1,a2,f,m' | Out-Null; Must 'workspace 2' | Out-Null; Must 'settle' | Out-Null; Must "expect $up" | Out-Null }
  Close-Try 'display'; $bar.StandardInput.Close(); if (-not $bar.WaitForExit(5000)) { $bar.Kill(); [void]$bad.Add('the bar did not end') }; if ($rec) { $rec.Kill(); $rec.WaitForExit() }
}

# An elevated program, as it is to an ordinary one.
Part 'elevated' {
  Open-Try 'elevated' '--elevated boss'; $first = $try.StandardOutput.ReadLine(); [IO.File]::AppendAllText($talk, "  $first`r`n"); if ($first -notmatch '^ok') { [void]$bad.Add("the elevated one: $first") }
  Must 'app a1' | Out-Null; Must 'workspace 2' | Out-Null; Must 'settle' | Out-Null; Must 'app b1' | Out-Null; Must 'rest' | Out-Null; Must 'tell boss trace on' | Out-Null
  foreach ($i in 1..5) { Must 'workspace 1' | Out-Null; Must 'settle' | Out-Null; Must 'expect shown=a1 hidden=b1 front=a1' | Out-Null; Must 'workspace 2' | Out-Null; Must 'settle' | Out-Null; Must 'expect shown=b1 hidden=a1 front=b1' | Out-Null }
  Must 'tell boss trace off' | Out-Null; Must 'wait 100' | Out-Null; $t = Must 'heard TRACE'; $v = Must 'view'
  Check 'an elevated window is marked and left alone' ($v -match 'boss#\d+ .*?Elevated' -and $t -match ' TRACE 0 ?$') "$t; $v"; Shot 'elevated'; Close-Try 'elevated'
}

# A window of a program noren-try did not start, and a quiet half minute.
Part 'foreign' {
  $i = New-Object Diagnostics.ProcessStartInfo $exe, 'app foreign at=600,300,700,500'; $i.UseShellExecute = $false; $i.CreateNoWindow = $true; $i.RedirectStandardInput = $true; $i.RedirectStandardOutput = $true; $i.WorkingDirectory = 'C:\Windows'
  $p = [Diagnostics.Process]::Start($i); $p.StandardInput.WriteLine('go'); $hwnd = $p.StandardOutput.ReadLine().Split(' ')[1]; $was = [Desk]::Describe([IntPtr][long]$hwnd)
  $p.StandardInput.WriteLine('trace on')
  Open-Try 'foreign'; Must 'app a1' | Out-Null; Must 'app a2' | Out-Null; Must 'workspace 2' | Out-Null; Must 'settle' | Out-Null; Must 'app b1' | Out-Null
  foreach ($i in 1..10) { Must 'workspace 1' | Out-Null; Must 'settle' | Out-Null; Must 'workspace 2' | Out-Null; Must 'settle' | Out-Null }
  Must 'float a1 on' | Out-Null; Must 'monitors split' | Out-Null; Must 'monitors whole' | Out-Null; Must 'rest' | Out-Null
  $v = Must 'view'; $listed = [regex]::Matches($v, '#\d+').Count; $now = [Desk]::Describe([IntPtr][long]$hwnd)
  $p.StandardInput.WriteLine('trace off'); do { $t = $p.StandardOutput.ReadLine() } while ($t -and $t -notmatch '^TRACE')
  Check 'a window we did not start is never listed' ($listed -eq 3 -and $v -notmatch "#$hwnd ") "handle $hwnd; $v"
  Check 'and never touched' ($t -match '^TRACE 0 ?$' -and "$($now.X) $($now.Y) $($now.W) $($now.H) $($now.ExStyle)" -eq "$($was.X) $($was.Y) $($was.W) $($was.H) $($was.ExStyle)") "$t, at $($now.X),$($now.Y),$($now.W),$($now.H)"
  Lines | Out-Null; foreach ($i in 1..6) { $p.StandardInput.WriteLine("move $(600 + $i),300,700,500"); Must 'wait 5000' | Out-Null }
  $l = Lines; Check 'no call in a quiet half minute' ((Calls $l) -eq 0) "$(Calls $l) position calls, while the other window moved 6 times"
  $p.StandardInput.Close(); Close-Try 'foreign'
}

# Explorer goes and comes back. Last, because it upsets the rest.
Part 'explorer' {
  Open-Try 'explorer'; foreach ($x in 'a1', 'a2') { Must "app $x" | Out-Null }; Must 'workspace 2' | Out-Null; Must 'settle' | Out-Null; foreach ($x in 'b1', 'b2') { Must "app $x" | Out-Null }; Must 'focus a1' | Out-Null; Must 'settle' | Out-Null; Must 'rest' | Out-Null
  Note 'before' (Must 'view'); Lines | Out-Null; Must 'watch b1,b2' | Out-Null
  Get-Process explorer | Stop-Process -Force; Until 6 { [Desk]::FindWindowW('Shell_TrayWnd', [NullString]::Value) -eq [IntPtr]::Zero } | Out-Null
  $down = @(); foreach ($i in 1..5) { Must 'workspace 2' | Out-Null; Must 'settle' | Out-Null; Must 'expect shown=b1,b2 hidden=a1,a2' | Out-Null; Must 'workspace 1' | Out-Null; Must 'settle' | Out-Null; Must 'expect shown=a1,a2 hidden=b1,b2' | Out-Null }
  Note 'while Explorer is down, or just back' (Must 'view'); $down = @(After (Lines) 'settled')
  $back = Until 8 { [Desk]::FindWindowW('Shell_TrayWnd', [NullString]::Value) -ne [IntPtr]::Zero }
  if ($back -lt 0) { Start-Process C:\Windows\explorer.exe -WorkingDirectory C:\Windows; $back = Until 30 { [Desk]::FindWindowW('Shell_TrayWnd', [NullString]::Value) -ne [IntPtr]::Zero } }
  Must 'wait 6000' | Out-Null; Must 'rest' | Out-Null; Must 'expect shown=a1,a2 hidden=b1,b2 pixels' | Out-Null
  Note 'the hidden windows meanwhile' (Must 'watched'); Note 'after' (Must 'view')
  $up = @(); Lines | Out-Null; foreach ($i in 1..5) { Must 'workspace 2' | Out-Null; Must 'settle' | Out-Null; Must 'expect shown=b1,b2 hidden=a1,a2' | Out-Null; Must 'workspace 1' | Out-Null; Must 'settle' | Out-Null; Must 'expect shown=a1,a2 hidden=b1,b2' | Out-Null }
  Budget 'a switch without Explorer is in place' $down @@SWITCH3@@; Budget 'and with it back' @(After (Lines) 'settled') @@SWITCH3@@; Shot 'explorer-back'; Close-Try 'explorer'
}

Note 'parts' "$($parts -join ' ') in $([int]$clock.Elapsed.TotalSeconds) s"
$left = @(Get-Process | Where-Object { $_.Path -like 'C:\t\tiler\*' }).Count
Check 'nothing of ours is left running' ($left -eq 0) $left
