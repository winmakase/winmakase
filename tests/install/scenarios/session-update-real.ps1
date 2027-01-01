# One kit over the one before it, both of them the very files that somebody gets: the kit in zip-before is unpacked, set up and used, winmakase update takes the one in zip-next, then one whose
# shell doesn't start, as with a library that a PC lacks, then one that is whole, and winmakase back goes back to the first on the home that the second has used.
# Takes long: two kits are unpacked and a third is made, and a session of each runs
# Must have run: winmakase-session, winmakase-hypr, quickshell
# Other builds: it makes a package whose quickshell.exe is a program of Windows', to see an update fail
. C:\kit\rig\session-tools.ps1
. C:\t\install\session.ps1
$place = "$env:USERPROFILE\kits"; $current = "$data\home\.local\state\omarchy\current"
function Be([string]$Name) { $script:app = $script:folder = "$place\$Name"; $script:cli = "$app\winmakase.exe" }
# The file that the background's link leads to, as Windows writes it.
function Leads-To { $t = [Text.Encoding]::Unicode.GetString([IO.File]::ReadAllBytes("$current\background")).TrimEnd([char]0) -replace '^[^/]*(?=/)'; if ($t -match '^/([a-z])/(.*)$') { "$($Matches[1]):\$($Matches[2])".Replace('/', '\') } else { "C:$t".Replace('/', '\') } }
# What a person chose stays: the theme, its second background, a line in the config, the taskbar. And the background is a file that is there.
function Check-Chosen([string]$When) {
  $name = [IO.File]::ReadAllText("$current\theme.name").Trim(); $to = Leads-To
  Check "what was chosen is there $When" ($name -eq 'nord' -and (Background) -eq $chosen -and (Test-Path $to) -and [IO.File]::ReadAllText("$data\session.toml") -ceq $settings -and @(Get-Content "$data\config.toml")[-1] -eq '# mine' -and [Environment]::GetEnvironmentVariable('PATH', 'User') -eq $path) "$name, $(Background), before $chosen, at $to"
}
# A package of another commit, whole, or with another program in place of its shell. Its entries of the zip are changed where they lie: to pack 4090 files anew took 33 s of each run.
function Make-Package([string]$From, [string]$Commit, [switch]$Broken) {
  Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem; $file = "C:\old\from $Commit.zip"; New-Item -ItemType Directory -Force C:\old | Out-Null; Copy-Item $From $file -Force; $zip = [IO.Compression.ZipFile]::Open($file, 'Update')
  try {
    $r = New-Object IO.StreamReader $zip.GetEntry('files.sha256').Open(); $l = @($r.ReadToEnd() -split '\r?\n' | Where-Object { $_ -and $_ -notlike '*  version.txt' -and -not ($Broken -and $_ -like '*  qs/bin/quickshell.exe') }); $r.Dispose()
    $new = [ordered]@{ 'version.txt' = [Text.Encoding]::ASCII.GetBytes("$kitVersion $Commit$([char]10)") }; if ($Broken) { $new['qs/bin/quickshell.exe'] = [IO.File]::ReadAllBytes('C:\Windows\System32\where.exe') }
    $sha = [Security.Cryptography.SHA256]::Create(); foreach ($f in $new.Keys) { $l += "$([BitConverter]::ToString($sha.ComputeHash($new[$f])).Replace('-', '').ToLowerInvariant())  $f" }; $new['files.sha256'] = [Text.Encoding]::UTF8.GetBytes(($l -join "`r`n") + "`r`n")
    foreach ($f in $new.Keys) { $zip.GetEntry($f).Delete(); $s = $zip.CreateEntry($f, 'NoCompression').Open(); $s.Write($new[$f], 0, $new[$f].Length); $s.Dispose() }
  } finally { $zip.Dispose() }
  Check "set-up: a package of $Commit is made" ($l.Count -gt 3500) "$($l.Count) files, $([int]((Get-Item $file).Length / 1MB)) MB" | Out-Host; $file
}
# Where the list of what is set up, the Start menu, the sign-in, a new terminal and the keeper that runs lead, when that isn't the kit that is meant.
function Lead-Elsewhere {
  $all = ([IO.File]::ReadAllText("$data\state\setup.json") | ConvertFrom-Json).app, (New-Object -ComObject WScript.Shell).CreateShortcut("$links\Stop Winmakase.lnk").TargetPath, (At-SignIn), (In-Terminal 'winmakase update'), [Desk]::PathOf([int](Rec).keeper.id)
  foreach ($a in $all) { if ("$a".Replace('/', '\') -notlike "*$app*") { "'$("$a".Trim() -replace '\s+', ' ')'" } }
}
try {
  Rig-Fonts; Open-Mine; New-Item -ItemType Directory -Force C:\old, $place | Out-Null
  $old = @(Get-Item C:\t\install\zip-before\winmakase-*.zip); $new = @(Get-Item C:\t\install\zip-next\winmakase-*.zip); Check 'there are two kits, and not the same' ($old.Count -eq 1 -and $new.Count -eq 1 -and $old[0].Name -ne $new[0].Name) "$($old.Name), $($new.Name)"
  $old = Copy-Item $old[0].FullName C:\old -PassThru; $new = Copy-Item $new[0].FullName C:\old -PassThru; foreach ($k in $old, $new) { Note 'a kit' "$($k.Name), $((Get-FileHash $k.FullName).Hash)" }
  subst T: /d | Out-Null; Rename-Item C:\t t-away; Rename-Item C:\git git-away
  # The update names the folder by the version and the commit in the package, whatever the zip is called: a try's zip has another name.
  $next = $new.BaseName -replace '^winmakase-(signed-)?try-', 'winmakase-'

  Be $old.BaseName; New-Item -ItemType Directory $app | Out-Null; C:\Windows\System32\tar.exe -xf $old.FullName -C $app; $r = Say-To 'setup'; Check 'setup of the kit before' ($r.code -eq 0) "exit $($r.code)"
  $beforeVersion = (Say-To 'version').said.Trim(); $fromVersion = ([IO.File]::ReadAllText("$app\version.txt").Trim() -split ' ')[0]
  $r = Say-To 'autostart on'; $r = Say-To 'taskbar leave'
  # A line from when the main key was a choice, as a home may still have it. A kit that knows no such choice has to start with it, and its keys to work.
  $own = [IO.File]::ReadAllText("$data\session.toml") -replace '(?m)^super = .*\n'; [IO.File]::WriteAllText("$data\session.toml", "super = ""caps,win""`n$own"); Start-It 'the kit before'; Check-Up 'on the kit before'
  foreach ($line in 'omarchy theme set nord', 'omarchy theme bg next') { $said = In-Terminal $line; Check "$line, on the kit before" ($LASTEXITCODE -eq 0) "exit $LASTEXITCODE $($said -replace '\s+', ' ')" }
  if (-not (Test-Path "$data\config.toml")) { New-Item -ItemType File "$data\config.toml" | Out-Null }; Add-Content "$data\config.toml" '# mine'
  # Turn on the guest's timing log before taking the settings snapshot the update must preserve.
  $own = [IO.File]::ReadAllText("$data\session.toml") -replace '(?m)^profile\s*=.*$', ''
  [IO.File]::WriteAllText("$data\session.toml", "profile = true`n$own")
  $settings = [IO.File]::ReadAllText("$data\session.toml"); $path = [Environment]::GetEnvironmentVariable('PATH', 'User'); $chosen = Background; Note 'the background that was chosen' "$chosen, at $(Leads-To)"; Give-Title 'on the kit before'; $in = @([Holds]::In($data, $odd)); Note 'the title of a window, on the kit before, is in' "$($in.Count) files: $(($in | Select-Object -First 8) -join ' | ')"
  $at = Spread; $knows = (Marks) -gt 0; Shot 'before'

  $w = [Diagnostics.Stopwatch]::StartNew(); $said = In-Terminal "winmakase update ""$($new.FullName)"""; $code = $LASTEXITCODE; $s = [math]::Round($w.Elapsed.TotalSeconds, 1); Add-Content "$Out\said.txt" "=== update, exit $code after $s s", $said; $was = $app; Be $next
  Check 'winmakase update has the new kit running' ($code -eq 0 -and (Named (Ours) 'winmakase-session') -and (Named (Ours) 'winmakase-hypr') -and (Named (Ours) 'quickshell')) "exit $code after $s s, from the new folder $(Ids (Ours))"; Check 'in under a minute' ($s -lt 60) "$s s"; Check 'nothing of the kit before runs' (@(Running-From $was).Count -eq 0) (Ids (Running-From $was))
  $afterVersion = (Say-To 'version').said.Trim()
  Check "the installed command updates from $fromVersion to $kitVersion" ($beforeVersion -like "winmakase $fromVersion (*" -and $afterVersion -like "winmakase $kitVersion (*" -and (Get-Content "$app\version.txt" -Raw) -like "$kitVersion *") "$beforeVersion to $afterVersion"
  # Red here: whoever had it start at the sign-in waits behind what stands in Run for good, or gets two of ours.
  $ms = Until 20 { (Its-Task) -and -not (In-Run) }; Check 'what starts it at the sign-in is a task now, and no value in Run' ($ms -ge 0 -and (At-SignIn) -like "*$app*") "$ms ms; $(At-SignIn); in Run: $(In-Run)"
  $script:shellSaid = $false; Check-Up 'on the new kit'; Check-Keys 'on the new kit'; Check-Untold 'right after the update'; Check-Chosen 'after the update'; Check 'the background is the new kit''s own' ((Leads-To) -like "$app\*") (Leads-To); Shot 'after'
  # A Noren from before 24 December 2026 leaves nothing on the windows, so the first start of a later one can't know where they belong.
  if ($knows) { Check-Kept $at 'after the update' } else { Note 'the kit before leaves no word on the windows, so after the update they are' "$(Where-Mine); before: $at" }
  Check 'a home from before gets the python3 link and the keyboard''s settings' ((Test-Path "$app\git\usr\bin\python3.exe") -and (Test-Path "$data\home\.config\fcitx5\profile")) ''
  $said = In-Terminal 'omarchy theme bg next'; Check 'the next background, on the new kit' ($LASTEXITCODE -eq 0 -and (Background) -ne $chosen -and (Test-Path (Leads-To))) "exit $LASTEXITCODE, $(Background)"; $chosen = Background
  # The bar can be up before the plugins compile. Count through settled for this shell only.
  # The splash logo lies outside the folder compiled ahead. Time the whole stall, not one step.
  $newShellPid = (Named (Ours) 'quickshell').Id
  $logs = "$data\home\.local\state\winmakase\logs"
  $trace = @{ settled = ''; worst = 0 }
  $wait = Until 45 {
    Start-Sleep -Milliseconds 500
    $mine = $false
    foreach ($line in (Get-ChildItem $logs -Filter 'shell-*.log' -ErrorAction SilentlyContinue | Sort-Object LastWriteTime | Get-Content)) {
      if ($line -match ' shell start ') { $mine = $line -match " pid=$newShellPid " }
      if (-not $mine) { continue }
      if ($line -match ' shell stall ms=(\d+) ') { $trace.worst = [Math]::Max($trace.worst, [int]$Matches[1]) }
      if ($line -match ' shell load step=settled ') { $trace.settled = $line; return $true }
    }
  }
  $warm = $wait -ge 0 -and $trace.settled -match ' cached=(\d+) compiled=[01]\b' -and [int]$Matches[1] -gt 50
  Check 'the updated shell starts warm through settled' $warm "longest stall $($trace.worst) ms, $($trace.settled)"
  End-It 'the new kit'

  $said = In-Terminal 'winmakase back'; Check 'winmakase back' ($LASTEXITCODE -eq 0) "exit $LASTEXITCODE"; Be $old.BaseName
  # Red here: the kit that somebody went away from comes up at the next sign-in, and the one they went back to can't turn that off.
  Check 'after going back a value in Run starts it, which every kit knows, and no task does' (-not (Its-Task) -and (In-Run) -like "*$app*") "task: $((Its-Task).TaskName); in Run: $(In-Run)"
  Start-It 'the kit before, on the home of the new one'; $later = Running-From "$place\$next"; Check 'nothing of the new kit runs' ($later.Count -eq 0) (Ids $later); $script:shellSaid = $false; Check-Up 'on the kit before, on that home'; Check-Keys 'on the kit before, on that home'; Check-Chosen 'after going back'; End-It 'after going back'

  # Red here: after an update that doesn't work somebody has no desktop of ours any more, or everything leads to the version that doesn't start.
  Be $next; $r = Say-To 'setup'; Check 'the new kit is set up once more' ($r.code -eq 0) "exit $($r.code)"; Start-It 'the new kit once more'; $broken = Make-Package $new.FullName 'bbbbbbbbbbbb' -Broken; $at = Spread; $runs = (Rec).keeper.id; $w = [Diagnostics.Stopwatch]::StartNew(); $said = In-Terminal "winmakase update ""$broken"""; $code = $LASTEXITCODE; Add-Content "$Out\said.txt" "=== update to one that doesn't start, exit $code", $said; $other = @(Lead-Elsewhere)
  Check 'an update that doesn''t start gives way to the kit before by itself, and everything leads there' ($code -ne 0 -and $other.Count -eq 0) "exit $code after $([math]::Round($w.Elapsed.TotalSeconds, 1)) s; elsewhere: $($other -join ', '); $(@($said -split [char]10 | Where-Object { $_ -match 'didn.t|goes back|still in' }) -join ' ')"
  # Red here: one that can't run on this PC is found out only when the desktop is gone.
  Check 'the kit that ran was never stopped for it' ((Rec).keeper.id -eq $runs) "keeper $runs before, $((Rec).keeper.id) after"; Check-Up 'after an update that didn''t start'; Check-Kept $at 'after an update that didn''t start'; $tried = @(Get-ChildItem $place -Directory | Where-Object { $_.Name -match 'bbbbbbb' }); Check 'the broken one was tried, and stays for whoever looks why' ($tried.Count -eq 1) (@(Get-ChildItem $place).Name -join ' '); Give-Title 'on the new kit'; Check-Untold 'on the new kit'

  # Red here: the desktop is without us while the next kit still looks whether it can start.
  $good = Make-Package $new.FullName 'cccccccccccc'; $log = "$data\logs\session.log"; $from = (Get-Item $log).Length; $said = In-Terminal "winmakase update ""$good"""; $code = $LASTEXITCODE; Add-Content "$Out\said.txt" "=== update to a third, exit $code", $said; Be "winmakase-$kitVersion-ccccccc"
  $s = New-Object IO.FileStream $log, 'Open', 'Read', 'ReadWrite, Delete'; $s.Position = $from; $told = (New-Object IO.StreamReader $s).ReadToEnd(); $s.Dispose(); $ready = $told.IndexOf('stays until this one is ready'); $stop = $told.IndexOf('asks it to stop'); $took = if ($told -match 'from the other version to this one in ([\d.]+) s') { $Matches[1] }
  Check 'the kit that runs is asked to stop when the next one is ready, and not before' ($code -eq 0 -and $ready -ge 0 -and $stop -gt $ready -and $took) "exit $code; ready at $ready of the log's new part, asked at $stop; without either for $took s"
  # Red here: the first start of a version writes hundreds of small files, and nobody has a desktop meanwhile.
  $laid = Get-Item "$app\git\usr\share\zoneinfo\+VERSION" -ErrorAction SilentlyContinue; $asked = if ($told -match '(?m)^(\S+ \S+) .*asks it to stop') { [datetime]$Matches[1] }
  Check 'its Git has all its files before the one that runs is asked to stop' ($laid -and $asked -and $laid.LastWriteTime -lt $asked) "written $($laid.LastWriteTime.ToString('HH:mm:ss')), asked $(if ($asked) { $asked.ToString('HH:mm:ss') })"
  Check-Up 'after an update to a third'; Check-Kept $at 'after an update to a third'; End-It 'the third'; $said = In-Terminal 'winmakase back'; Check 'and back from the third' ($LASTEXITCODE -eq 0) "exit $LASTEXITCODE"; Be $next

  Be $old.BaseName; $r = Say-To 'setup'; Check 'and the kit before, to remove both' ($r.code -eq 0) "exit $($r.code)"
  # As when somebody installs an older one over it, which can't know the task. The newer one starts at the sign-in and has to see that it isn't the one any more.
  $t = Its-Task; if (-not $t -or "$($t.Actions[0].Execute)" -notlike "*$next*") { Note 'the kit before knows the task itself, so nothing has to give way' (At-SignIn) } else {
    Start-ScheduledTask -InputObject $t; $ms = Until 90 { (Phase) -eq 'running' -and (Named (Ours) 'winmakase-session') }
    Check 'the newer one gives way at the sign-in to the older one that is set up' ($ms -ge 0 -and @(Running-From "$place\$next").Count -eq 0 -and -not (Its-Task) -and (In-Run) -like "*$app*") "$ms ms; $(Ids (Ours)); task: $((Its-Task).TaskName); in Run: $(In-Run)"; End-It 'the older one, started at the sign-in'
  }
  $r = Say-To 'remove --everything'; Check 'removed, with everything' ($r.code -eq 0 -and -not (Test-Path $data)) "exit $($r.code); working there: $([Sits]::In($place) -join ', '); left: $(@(Get-ChildItem "$place\$next" -Recurse -Force -ErrorAction SilentlyContinue | Select-Object -First 6 | ForEach-Object FullName) -join ', ')"; Check 'the kit that the update unpacked is gone, and the one that somebody unpacked stays' ((@(Get-ChildItem $place).Name -join ' ') -eq $old.BaseName) (@(Get-ChildItem $place).Name -join ' ')
} finally { $script:app = $place; Rig-Fonts -Back; Clean-Up } # whichever of them runs when this ends
