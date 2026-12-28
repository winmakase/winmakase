#Requires -Version 7
# The gate's own bookkeeping, on results that are stored and not run: what counts for which line, what a red and a run without a result do to it, and what the one line on top says.
# It starts nothing and takes two seconds:  pwsh -File tests/sandbox/host/gate-test.ps1
$ErrorActionPreference = 'Stop'; $lab = "$([IO.Path]::GetTempPath())gate-test-$PID"; $id = 'kit-test-0101-0000'; $dir = "$lab/out/gates/$id"; $null = New-Item -ItemType Directory -Force $dir; $bad = 0; $at = Get-Date; $n = 0
$sums = @{ zip = 'AAAAAAAAAAAAAAA1'; shell = 'AAAAAAAAAAAAAAA2'; commands = 'AAAAAAAAAAAAAAA3'; noren = 'AAAAAAAAAAAAAAA4' }
function Line([string]$Name, [int]$Times = 1, [hashtable]$More = @{}) { $l = [ordered]@{ owner = 'test'; name = $Name; loaded = $false; person = $false; on = @(); times = $Times; why = ''; weak = @(); means = $null; can = @('vm'); alone = $false }; foreach ($k in $More.Keys) { $l[$k] = $More[$k] }; $l }
# A result as run.ps1 writes it, with what matters here.
function Run-Was([string]$Name, [string]$How, [hashtable]$More = @{}) {
  $script:n++; $d = "$lab/out/$Name-0101-$('{0:000000}' -f $n)"; $null = New-Item -ItemType Directory -Force $d; $h = @{ place = 'vm'; seconds = $More.seconds ?? 60; gate = $More.gate ?? $id; loaded = $false; person = $false }
  $r = @{ pass = $How -eq 'green' ? $true : $How -eq 'red' ? $false : $null; notResult = $How -like 'none*' ? ($How -replace '^none ') : $null; checks = @(@{ name = 'the bar is there'; pass = $How -ne 'red'; value = '0 px' }); ground = @{ readers = @(if ($Name -eq 'one-green') { 'winmakase-hypr.exe opened charmap.exe with 0x410, 2 times' }); openings = 9; programs = @("C:\t\noren\winmakase-hypr.exe $($sums.noren) x1 as in the kit, elevated") }
    host = $h; ran = @{ scenario = $More.scenario ?? 'S1'; builds = @{ qs = $More.shell ?? "$($sums.shell)FFFF"; cmds = "$($sums.commands)FFFF" } } }
  $r.notes = @(@{ name = 'in front when the scenario began'; value = "explorer [Progman], after $($More.after ?? 'its sign-in')" })
  [IO.File]::WriteAllText("$d/result.json", (ConvertTo-Json $r -Depth 6))
}
$e = @(); $want = [ordered]@{}
function Case([string]$Name, [string]$Verdict, [int]$Green, $Line, [scriptblock]$Runs) { $script:e += $Line; $script:want["$Name$($Line.loaded ? ' loaded' : '')$($Line.person ? ' person' : '')"] = @($Verdict, $Green); & $Runs }
Case 'one-green' 'GREEN' 1 (Line 'one-green') { Run-Was 'one-green' 'green' }
Case 'three-of-three' 'GREEN' 3 (Line 'three-of-three' 3 @{ long = 'three cold starts' }) { 1..3 | ForEach-Object { Run-Was 'three-of-three' 'green' } }
Case 'two-of-three' 'open' 2 (Line 'two-of-three' 3) { 1..2 | ForEach-Object { Run-Was 'two-of-three' 'green' } }
Case 'red-among-green' 'RED' 2 (Line 'red-among-green' 3) { Run-Was 'red-among-green' 'green'; Run-Was 'red-among-green' 'red' @{ after = 'one-that-left-a-window' }; Run-Was 'red-among-green' 'green' }
Case 'red-with-words' 'RED' 0 (Line 'red-with-words' 1 @{ means = 'the bar is deaf after a cold start' }) { Run-Was 'red-with-words' 'red' }
Case 'aside-then-green' 'GREEN' 1 (Line 'aside-then-green') { Run-Was 'aside-then-green' 'none set-up: the keeper brings the shell back'; Run-Was 'aside-then-green' 'green' }
Case 'aside-once' 'open' 0 (Line 'aside-once') { Run-Was 'aside-once' 'none ground: another file ran' }
Case 'aside-three-times' 'NO RESULT' 0 (Line 'aside-three-times') { 1..3 | ForEach-Object { Run-Was 'aside-three-times' 'none ground: another file ran' } }
# The ground was not as it needs, each time in another way: that says nothing. The same way each time is what the kit does there, or what the test does, and somebody has to read it.
Case 'one-set-up-each-time' 'RED' 0 (Line 'one-set-up-each-time' 1 @{ means = 'the bar is not there' }) { 1..3 | ForEach-Object { Run-Was 'one-set-up-each-time' "none set-up: no window of Windows' own over the desktop: SearchHost, $_ s" } }
Case 'another-set-up-each-time' 'NO RESULT' 0 (Line 'another-set-up-each-time') { foreach ($s in 'the bar is there', 'Notepad opens', 'the bar is there') { Run-Was 'another-set-up-each-time' "none set-up: $($s): 0" } }
Case 'another-build' 'open' 0 (Line 'another-build') { Run-Was 'another-build' 'green' @{ shell = 'BBBBBBBBBBBBBBB2FFFF' } }
Case 'another-gate' 'open' 0 (Line 'another-gate') { Run-Was 'another-gate' 'green'; $f = "$lab/out/another-gate-0101-$('{0:000000}' -f $n)/result.json"; [IO.File]::WriteAllText($f, [IO.File]::ReadAllText($f).Replace($id, 'kit-other')) }
Case 'both-ways' 'GREEN' 1 (Line 'both-ways') { Run-Was 'both-ways' 'green' }
Case 'both-ways' 'open' 0 (Line 'both-ways' 1 @{ loaded = $true }) { }
Case 'both-ways' 'open' 0 (Line 'both-ways' 1 @{ person = $true }) { }
Case 'scenario-changed' 'CHANGED' 2 (Line 'scenario-changed' 2) { Run-Was 'scenario-changed' 'green'; Run-Was 'scenario-changed' 'green' @{ scenario = 'S2' } }
Case 'not-for-it' 'NOT FOR THIS SHELL' 0 (Line 'not-for-it' 0) { }
1..2 | ForEach-Object { Run-Was 'port-beside' 'green' @{ gate = ''; seconds = 300 } } # somebody else's, put first in the line, while this gate went on
Case 'an-hour' 'GREEN' 1 (Line 'an-hour' 1 @{ long = 'a night passes in it' }) { Run-Was 'an-hour' 'green' @{ seconds = 3600 } }
Case 'longer' 'open' 0 (Line 'longer') { Run-Was 'longer-name' 'green' }
Case 'no program of the kit opens another to read its memory' 'RED' 0 (Line 'no program of the kit opens another to read its memory' 1 @{ readers = $true; can = @() }) { }
Case 'no program has A' 'RED' 0 (Line 'no program has A' 1 @{ file = 'C:/kit'; can = @(); has = @('x/reads.exe has A'); means = 'x/reads.exe has A' }) { }
Case 'no program has B' 'GREEN' 1 (Line 'no program has B' 1 @{ file = 'C:/kit'; can = @(); has = @() }) { }
# A result from a real PC's own desktop, as tests/real/result.ps1 writes it.
. "$PSScriptRoot/../../real/result.ps1"; $zip = "$lab/kit.zip"; [IO.File]::WriteAllText($zip, 'a kit'); $sums.zip = (Get-FileHash $zip).Hash.Substring(0, 16)
function Real-Was([string]$Name, [bool]$Green, [string]$Place = 'lane1-desk', [string]$Card = 'a card', [string]$None = '') { $script:n++; $null = Write-Real "$lab/out/real/$($sums.zip)/$Name/$n" $zip $Place @(@{ name = 'the clock goes on'; pass = $Green; value = '10:01' }) $Card $None 5 'x.ps1' 'the laptop tab' }
$real = @{ can = @(); from = 'lane1-desk'; card = $true }
Case 'real-green' 'GREEN' 1 (Line 'real-green' 1 $real) { Real-Was 'real-green' $true }
Case 'real-not-yet' 'NO RESULT' 0 (Line 'real-not-yet' 1 $real) { }
Case 'real-red-stays' 'RED' 1 (Line 'real-red-stays' 1 $real) { Real-Was 'real-red-stays' $false; Real-Was 'real-red-stays' $true }
Case 'real-no-card' 'NO RESULT' 0 (Line 'real-no-card' 1 $real) { Real-Was 'real-no-card' $true 'lane1-desk' '' }
Case 'real-elsewhere' 'NO RESULT' 0 (Line 'real-elsewhere' 1 $real) { Real-Was 'real-elsewhere' $true 'lane2-desk' }
$any = @{ can = @(); from = 'any-desk'; card = $false }
Case 'real-any' 'GREEN' 1 (Line 'real-any' 1 $any) { Real-Was 'real-any' $true 'lane2-desk'; Add-Content "$lab/out/real/$($sums.zip)/real-any/$n/run.txt" 'NOTE the scanner: definitions 1.2' }
Case 'real-any-red' 'RED' 1 (Line 'real-any-red' 1 $any) { Real-Was 'real-any-red' $true 'lane2-desk'; Real-Was 'real-any-red' $false 'lane1-desk' }
Case 'real-any-lane' 'NO RESULT' 0 (Line 'real-any-lane' 1 $any) { Real-Was 'real-any-lane' $true 'lane2' }
Case 'real-cloud-off' 'NO RESULT' 0 (Line 'real-cloud-off' 1 $real) { Real-Was 'real-cloud-off' $true 'lane1-desk' 'a card' 'the cloud is off' }
Case 'real-other-zip' 'NO RESULT' 0 (Line 'real-other-zip' 1 $real) { Real-Was 'real-other-zip' $true; $f = "$lab/out/real/$($sums.zip)/real-other-zip/$n/result.json"; [IO.File]::WriteAllText($f, [IO.File]::ReadAllText($f).Replace($sums.zip, 'BBBBBBBBBBBBBBBB')) }
Run-Was 'port-behind' 'green' @{ gate = '' } # and one when it had run its last
[IO.File]::WriteAllText("$dir/gate.json", (ConvertTo-Json @{ id = $id; started = $at.ToString('o'); kit = 'x/winmakase-test.zip'; kitSet = 'kit-test'; only = ''; silent = @('the tiler'); sums = @{ kit = $sums }; entries = $e } -Depth 6))
$said = & ([Environment]::ProcessPath) -NoProfile -File "$PSScriptRoot/../gate.ps1" -Resume $id -Lanes none -Lab $lab | Out-String; $code = $LASTEXITCODE
$t = Get-Content "$dir/table.json" -Raw | ConvertFrom-Json
foreach ($r in $t.rows) { $k = "$($r.scenario)$($r.loaded ? ' loaded' : '')$($r.person ? ' person' : '')"; $w = $want[$k]; if ($r.verdict -ne $w[0] -or $r.green -ne $w[1]) { $bad++; "RED   $($k): $($r.verdict) with $($r.green) green, and it should be $($w[0]) with $($w[1])" } }
# The same over its possible states, by the gate's own function: none that opened, one in which Windows told nothing, and no run at all.
$text = [IO.File]::ReadAllText("$PSScriptRoot/../gate.ps1"); $f = [regex]::Match($text, '(?ms)^function Judge-Readers.*?^}'); . ([scriptblock]::Create($f.Value)); function A-Run($Readers, $Barred) { [pscustomobject]@{ verdict = 'GREEN'; runs = @([pscustomobject]@{ dir = $Barred ? 'x/barred-1' : 'x/a-1'; opened = [pscustomobject]@{ readers = $Readers; barred = [bool]$Barred } }) } }
foreach ($c in @('green', @((A-Run @()), (A-Run @()))), @('no result', @((A-Run @()), (A-Run $null))), @('red', @((A-Run $null), (A-Run @('a opened b')))), @('no result', @())) { $is = (Judge-Readers $c[1]).state; if ($is -ne $c[0]) { $bad++; "RED   who opened whom is '$is', and it should be '$($c[0])'" } }
# What it is told of first: any program of ours that opened another, and Git's own among themselves by that name and last. Git's own among themselves pass and are named; each other kind is red, Git's programs opening another program and another program opening Git's among them.
$git = "git's programs opened git's programs with 0x2000000, 1 times"
foreach ($c in @(@($git), "^only Git's own programs one another, 1 times: git's programs opened", 'green'), @(@("git's programs opened cmd.exe with 0x2000000, 1 times"), "^git's programs opened cmd\.exe", 'red'), @(@('winmakase.exe opened git''s programs with 0x101010, 2 times'), '^winmakase\.exe opened git', 'red'), @(@($git, 'jq.exe opened conhost.exe with 0x10, 1 times'), "^jq\.exe opened conhost\.exe .* \| and Git's own programs one another", 'red')) {
  $j = Judge-Readers @((A-Run @()), (A-Run $c[0])); if ($j.state -ne $c[2] -or ($j.said -join ' | ') -notmatch $c[1]) { $bad++; "RED   who opened whom, '$($c[0] -join ' and ')': $($j.state) and it should be $($c[2]), $($j.said -join ' | ')" }
}
# Git's own among themselves beside a run in which Windows told nothing: still no result, never green.
$j = Judge-Readers @((A-Run $null), (A-Run @($git))); if ($j.state -ne 'no result') { $bad++; "RED   Git's own beside one that could not see: $($j.state), and it should be 'no result'" }
$j = Judge-Readers @((A-Run $null), (A-Run @('winmakase.exe opened x.exe with 0x10, 1 times'))); if ($j.state -ne 'red' -or $j.said[-1] -ne 'not seen in a-1') { $bad++; "RED   a red one beside one that could not see: $($j.state), $($j.said -join ' | ')" }
# A run whose own account may not read Windows' list: named, and the others are judged. With nothing else to go by, or beside one that could have read it and has nothing, still no result.
foreach ($c in @('green', @((A-Run $null $true), (A-Run @())), "^not seen in barred-1, as that run's own account may not read Windows' list$"), @('no result', @(, (A-Run $null $true)), 'barred-1'), @('no result', @((A-Run $null $true), (A-Run $null)), 'not seen in a-1 \| not seen in barred-1, as'), @('red', @((A-Run $null $true), (A-Run @('a opened b'))), '^a opened b')) {
  $j = Judge-Readers $c[1]; if ($j.state -ne $c[0] -or ($j.said -join ' | ') -notmatch $c[2]) { $bad++; "RED   who opened whom beside an account that may not look: $($j.state) and it should be $($c[0]), $($j.said -join ' | ')" }
}
$words = @('^RED: ', 'x/reads.exe has A, 1 of 1', 'red-among-green: not so, "the bar is there", 1 of 3, in a Windows that one-that-left-a-window had used', 'one-set-up-each-time: not so, "its set-up failed the same way each time, no window of Windows'' own over the desktop", 3 of 3', 'the bar is deaf after a cold start, 1 of 1', 'It says nothing about the tiler', 'Green only when run again: aside-then-green, as set-up: the keeper brings the shell back')
foreach ($w in $words) { if ($t.line -notmatch $(if ($w -like '^*') { $w } else { [regex]::Escape($w) })) { $bad++; "RED   the line on top lacks '$w': $($t.line)" } }
$n2 = [regex]::Matches([IO.File]::ReadAllText("$dir/table.html"), 'green, \d+ minutes old, started by the laptop tab').Count; if ($n2 -ne 4) { $bad++; "RED   the table says of $n2 green results from a real desktop how old they are and who started them, and there are 4" }
$x = @($t.rows | Where-Object scenario -eq 'red-among-green')[0]; $h = [IO.File]::ReadAllText("$dir/table.html"); if (($x.after -join '|') -cne '|one-that-left-a-window|' -or $h -notmatch '<div>1 of its runs had a Windows that another line had used before\.' -or $h -notmatch 'vm<div class=why>after one-that-left-a-window</div>') { $bad++; "RED   the table does not say after whom a line ran in the same Windows: $($x.after -join '|')" }
$x = @($t.rows | Where-Object scenario -eq 'real-any')[0]; if ("$($x.lanes)" -ne 'lane2-desk' -or [IO.File]::ReadAllText("$dir/table.html") -notmatch 'On its ground: the scanner: definitions 1\.2') { $bad++; "RED   a result from any desktop does not name its PC and its ground: $($x.lanes)" }
# What it costs, at the table's foot. By hand: 6480 s in the lines that a lane runs, with 300 for each of the six that have no time yet, and 3 new Windows of 25 s, one for each 45 minutes, are 109 minutes.
$foot = [regex]::Match([Net.WebUtility]::HtmlDecode([IO.File]::ReadAllText("$dir/table.html")), '(?s)<p><b>(On one lane.*?)</b>.*?</table>'); $rowsOf = @([regex]::Matches($foot.Value, '<tr><td>([^<]+)') | ForEach-Object { $_.Groups[1].Value })
if ($foot.Groups[1].Value -cne "On one lane the whole list takes 109 minutes, which is 19 more than it may. Longer than 120 s, and no reason in their heads: test's two-of-three 3 x 60 = 180 s, test's red-among-green 3 x 60 = 180 s." -or $rowsOf.Count -ne 10 -or $rowsOf[0] -ne 'an-hour' -or $foot.Value -notmatch '3600 s</td><td>a night passes in it' -or $foot.Value -notmatch 'longer</td><td>test</td><td class=n>has no time yet') { $bad++; "RED   what it costs: $($foot.Value)" }
$w = [regex]::Match([IO.File]::ReadAllText("$dir/table.html"), '<div>(On \w+ its lines waited[^<]*)</div>').Groups[1].Value; if ($w -cne 'On vm its lines waited for others, 11 min: another-gate; port-beside, 2 times.') { $bad++; "RED   what its lines waited for: '$w'" }
if (@($t.rows).Count -ne $e.Count) { $bad++; "RED   $(@($t.rows).Count) rows for $($e.Count) lines" }; if ($code -ne 1) { $bad++; "RED   it ended with $code and not with 1: $said" }
# A scenario is mended after the kit: with -Resume -Tests its line alone runs again, and says so. In a repository of its own that has these tests, two scenarios of the port's and a kit.
$repo = "$lab/repo"; $null = New-Item -ItemType Directory -Force "$repo/tests/port", "$repo/installer/v2"; robocopy "$PSScriptRoot/.." "$repo/tests/sandbox".Replace('/', '\') /E /XF given.txt /NFL /NDL /NJH /NJS /NP | Out-Null; [IO.File]::WriteAllText("$repo/installer/v2/a.txt", 'a')
function Is-Now([string]$File, [string]$Text) { $null = [IO.Directory]::CreateDirectory((Split-Path "$repo/$File")); [IO.File]::WriteAllText("$repo/$File", $Text); git -C $repo add -A 2>$null; git -C $repo -c user.name=x -c user.email=x@x -c commit.gpgsign=false commit -q -m $File; git -C $repo rev-parse HEAD }
git -C $repo init -q -b main; $null = [IO.Directory]::CreateDirectory("$repo/.git/info"); [IO.File]::WriteAllText("$repo/.git/info/exclude", "lab/`n"); $null = Is-Now 'tests/port/scenarios/port-a.ps1' '. C:\t\port\eye.ps1'; $null = Is-Now 'tests/port/guest/eye.ps1' 'was'; $null = Is-Now 'tests/port/scenarios/port-b.ps1' 'Shot x'; $of = Is-Now 'tests/gate.txt' "port: port-a`nport: port-b"
$to = Is-Now 'tests/port/guest/eye.ps1' 'is'; $null = Is-Now 'tests/port/real/port-c.ps1' 'x'; $list = Is-Now 'tests/gate.txt' "port: port-b`nport: port-c from any-desk: with the cloud on"; $out = Is-Now 'crates/a.rs' 'other'; $id = 'kit-mended-0101-0000'; $dir = "$repo/lab/out/gates/$id"; $null = New-Item -ItemType Directory -Force $dir; $e2 = @(Line 'port-a'; Line 'port-b')
[IO.File]::WriteAllText("$dir/gate.json", (ConvertTo-Json @{ id = $id; started = $at.ToString('o'); kit = 'x/winmakase-test.zip'; kitSet = 'kit-test'; commits = @{ kit = $of; tests = $of; changed = @() }; only = ''; silent = @(); sums = @{ kit = $sums }; entries = $e2 } -Depth 6))
$l = $lab; $lab = "$repo/lab"; Run-Was 'port-a' 'red'; Run-Was 'port-b' 'green'; $lab = $l; function Resume-With([string]$Tests) { & ([Environment]::ProcessPath) -NoProfile -File "$PSScriptRoot/../gate.ps1" -Resume $id -Tests $Tests -Lanes none -Lab "$repo/lab" | Out-String }
$no = Resume-With $out; if ($LASTEXITCODE -ne 3 -or $no -notmatch 'differs from the kit''s \w+ outside tests/ too, in 1 files: crates/a\.rs') { $bad++; "RED   tests of a commit that changes the product too: $no" }
$null = Resume-With $of; $a = (Get-Content "$dir/table.json" -Raw | ConvertFrom-Json).rows; $so = Resume-With $to; $t2 = Get-Content "$dir/table.json" -Raw | ConvertFrom-Json; $b = $t2.rows; $is = "$($a.verdict) | $($b.verdict) | $($b[0].mended) $($b[1].mended) | $($t2.commits.tests) of $($t2.commits.kit)"
if ($is -cne "RED GREEN | open GREEN | $($to.Substring(0, 12))  | $to of $of" -or [IO.File]::ReadAllText("$dir/table.html") -notmatch "scenario mended at $($to.Substring(0, 12))") { $bad++; "RED   a mended scenario: $is; it said: $so" }
# The list changes too: one line goes, one is new and takes what a real desktop has said, and what ran for the one that stays still counts.
$l = $lab; $lab = "$repo/lab"; Real-Was 'port-c' $true 'lane2-desk'; $lab = $l; $so = Resume-With $list; $t3 = Get-Content "$dir/table.json" -Raw | ConvertFrom-Json
$is = "$(@($t3.rows | ForEach-Object { "$($_.scenario) $($_.verdict)" }) -join ', ')"; if ($is -cne 'port-b GREEN, port-c GREEN' -or $t3.line -notmatch 'nothing about \d+ scenarios of its commit, named below, nor about port-a, which this gate asked until its list changed' -or [IO.File]::ReadAllText("$dir/table.html") -notmatch '(?s)started by hand on any real desktop, with the cloud on.*in no line of the list[^<]*</summary>[^<]*\bport-a\b') { $bad++; "RED   a list that changed: $is; $($t3.line); it said: $so" }
if ($t3.kind -cne 'the whole gate' -or $t3.line -notmatch '^GREEN, the whole gate\. ' -or [IO.File]::ReadAllText("$dir/table.html") -notmatch '<h1>Gate kit-mended-0101-0000, the whole gate</h1>') { $bad++; "RED   a whole gate does not say so in its head: $($t3.kind), $($t3.line)" }
# A gate by what changed says so in its head and names what it did not ask. A line of another part comes in when its own test changes.
git -C $repo checkout -q -B short $list; $list2 = Is-Now 'tests/gate.txt' "port: port-a about shell`nport: port-b about noren"; $eye = Is-Now 'tests/port/guest/eye.ps1' 'is another'; $id = 'kit-short-0101-0000'; $dir = "$repo/lab/out/gates/$id"; $null = New-Item -ItemType Directory -Force $dir
$s = @{ gate = 'kit-before-0101-0000'; kit = 'winmakase-before.zip'; judge = $list2; parts = @('noren'); files = @{ noren = 'crates/a.rs' }; stood = @(foreach ($p in 'port-a', 'port-b') { @{ scenario = $p; verdict = 'GREEN'; loaded = $false; person = $false } }) }
[IO.File]::WriteAllText("$dir/gate.json", (ConvertTo-Json @{ id = $id; started = $at.ToString('o'); kit = 'x/winmakase-test.zip'; kitSet = 'kit-test'; commits = @{ kit = $of; tests = $of; changed = @() }; since = $s; only = ''; silent = @(); sums = @{ kit = $sums }; entries = @(Line 'port-b') } -Depth 6))
$l = $lab; $lab = "$repo/lab"; Run-Was 'port-b' 'green'; $lab = $l; $so = Resume-With $list2; $t4 = Get-Content "$dir/table.json" -Raw | ConvertFrom-Json; $h = [Net.WebUtility]::HtmlDecode([IO.File]::ReadAllText("$dir/table.html"))
$is = "$(@($t4.rows | ForEach-Object { "$($_.scenario) $($_.verdict)" }) -join ', ') | $($t4.spared -join ', ') | $($t4.kind)"; if ($is -cne 'port-b GREEN | port-a | by what changed since winmakase-before.zip: noren' -or $t4.line -notmatch '^GREEN, by what changed since winmakase-before\.zip: noren\. It says nothing about .*1 line that was green in kit-before-0101-0000 and is about nothing that changed' -or $h -notmatch '<h1>Gate kit-short-0101-0000, by what changed since winmakase-before\.zip: noren</h1>' -or $h -notmatch 'asked: noren' -or $h -notmatch '<b>noren</b>: crates/a\.rs') { $bad++; "RED   a gate by what changed: $is; $($t4.line); it said: $so" }
$so = Resume-With $eye; $t5 = Get-Content "$dir/table.json" -Raw | ConvertFrom-Json; $is = "$(@($t5.rows | ForEach-Object { "$($_.scenario) $($_.verdict)" }) -join ', ') | $($t5.spared -join ', ')"; if ($is -cne 'port-a open, port-b GREEN | ') { $bad++; "RED   a line of another part whose own test changed: $is; it said: $so" }
foreach ($f in [IO.Directory]::GetFiles($lab, '*', 'AllDirectories')) { [IO.File]::SetAttributes($f, 'Normal'); [IO.File]::Delete($f) }; foreach ($d in [IO.Directory]::GetDirectories($lab, '*', 'AllDirectories') | Sort-Object Length -Descending) { [IO.Directory]::Delete($d) }; [IO.Directory]::Delete($lab)
if ($bad) { "$bad not so"; exit 1 }; "the gate's bookkeeping: $($e.Count) lines and $($words.Count) sentences as they should be"
