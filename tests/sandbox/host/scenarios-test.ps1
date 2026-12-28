#Requires -Version 7
# Which of several files a scenario is, what it stands on, and which commit's tests may judge a kit, on a pretend lab and a pretend repository.  pwsh -File tests/sandbox/host/scenarios-test.ps1
$ErrorActionPreference = 'Stop'; . "$PSScriptRoot/scenarios.ps1"; . "$PSScriptRoot/commit.ps1"; $t = "$([IO.Path]::GetTempPath())scenarios-$PID"; $bad = 0; $n = 0; $here = "$t/repo/tests/sandbox"; $lab = "$t/lab"
function Lay([string]$File, [string]$Text = $File) { $null = [IO.Directory]::CreateDirectory((Split-Path "$t/$File")); [IO.File]::WriteAllText("$t/$File", $Text) }
function So([string]$What, $Is, $Want) { $script:n++; if ("$Is" -cne "$Want") { $script:bad++; "RED   $($What): '$Is', and it should be '$Want'" } }
foreach ($f in 'sandbox/scenarios/bar.ps1', 'install/scenarios/session.ps1', 'port/scenarios/tray.ps1', 'port/scenarios/same.ps1', 'cmds/scenarios/same.ps1') { Lay "repo/tests/$f" }
foreach ($f in 'install/scenarios/session.ps1', 'cmds/scenarios/card.ps1', 'cmds/scenarios/clash.ps1', 'port/scenarios/clash.ps1', 'port/scenarios/tray.ps1') { Lay "lab/artifacts/$f" }
function Is([string]$Name, [bool]$Trunk, [string]$Want) { $s = The-Scenarios $here $lab $Trunk $Name; So "$Name$($Trunk ? ' for a gate' : '')" $(if ($s.twice) { 'refused' } elseif ($s.files) { @($s.files | ForEach-Object { [IO.Path]::GetRelativePath($t, $_.FullName).Replace('\', '/') }) -join ' ' } else { 'none' }) $Want }
try {
  Is 'bar' $false 'repo/tests/sandbox/scenarios/bar.ps1'; Is 'bar' $true 'repo/tests/sandbox/scenarios/bar.ps1'; Is 'nothing' $false 'none'; Is 'session' $false 'lab/artifacts/install/scenarios/session.ps1'; Is 'session' $true 'repo/tests/install/scenarios/session.ps1'
  Is 'tray' $false 'lab/artifacts/port/scenarios/tray.ps1'; Is 'tray' $true 'repo/tests/port/scenarios/tray.ps1'; Is 'card' $false 'lab/artifacts/cmds/scenarios/card.ps1'; Is 'card' $true 'none'; Is 'clash' $false 'refused'; Is 'clash' $true 'none'; Is 'same' $true 'refused'
  $all = The-Scenarios $here $lab $true; So 'all of them for a gate' "$((@($all.files.BaseName) | Sort-Object) -join ' '), refused $(@($all.twice).Name)" 'bar session tray, refused same'
  # An error that nobody handled.
  $e = { param($What, $Id) "$What`r`nAt C:\kit\scenarios\x.ps1:7 char:3`r`n+   Copy-Item a b`r`n+   ~~~~`r`n    + CategoryInfo          : ObjectNotFound: (a:String) [Copy-Item], X`r`n    + FullyQualifiedErrorId : $Id`r`n `r`n" }; $begin = "signed in`r`nscenario x, kit 12`r`n"
  So 'a green after an error' ((Unhandled "$begin$(& $e 'Copy-Item : Cannot find path a' 'PathNotFound,X')PASS y") -join '; ') 'Copy-Item : Cannot find path a (x.ps1:7)'; So 'what a program says' (Unhandled "$begin$(& $e 'x.exe : could not read' 'NativeCommandError')") ''; So 'one of the rig before the scenario' (Unhandled "$(& $e 'a : b' 'Q')$begin") ''; So 'none' (Unhandled "$($begin)PASS y") ''
  # What one stands on.
  Lay 'repo/tests/port/scenarios/tray.ps1' ". C:\t\port\look.ps1`n# C:\t\port\only-said.ps1`n. C:\t\install\session.ps1`n& C:\t\port\big.exe; & C:\t\cmds\omarchy.exe; & C:\t\port\gone.ps1"; Lay 'repo/tests/port/guest/look.ps1' '. "$PSScriptRoot\eye.cs"'; Lay 'repo/tests/port/guest/eye.cs'; Lay 'repo/tests/port/guest/not-named.ps1'; Lay 'repo/tests/install/guest/session.ps1'
  Lay 'lab/artifacts/port/guest/big.exe' 'big'; Lay 'repo/tests/port/given.txt' "# what it is`nbig.exe $((Get-FileHash "$t/lab/artifacts/port/guest/big.exe").Hash.ToLower())`n"
  $s = Stands-On $here $lab "$t/repo/tests/port/scenarios/tray.ps1"; So 'the files it stands on' (@($s.files | ForEach-Object { Split-Path $_ -Leaf } | Sort-Object) -join ' ') 'eye.cs look.ps1 session.ps1 tray.ps1'; So 'what is not there' ($s.lacks -join ' ') 'port/gone.ps1'
  $g = @(Own-Guests $here | Where-Object { $_.name -eq 'port' })[0]; So 'what is given, by its sum' (@(Given $here $lab $g).file -join ' ') 'big.exe'; Lay 'lab/artifacts/port/guest/big.exe' 'another'; So 'another file of that name' $(try { $null = Given $here $lab $g; 'taken' } catch { 'refused' }) 'refused'
  # Which commit's tests may judge.
  $repo = "$t/repo"; function Commit([string]$Say) { git -C $repo add -A 2>$null; git -C $repo -c user.name=x -c user.email=x@x -c commit.gpgsign=false commit -q -m $Say; git -C $repo rev-parse HEAD }; git -C $repo init -q -b main; Lay 'repo/crates/a.rs'; $kit = Commit 'the kit'
  Lay 'repo/tests/port/scenarios/tray.ps1' 'mended'; $mended = Commit 'a scenario'; Lay 'repo/crates/a.rs' 'other'; $more = Commit 'and the product'; git -C $repo checkout -q -b aside $kit; Lay 'repo/tests/x.txt'; $aside = Commit 'aside'
  So 'the same, asked from a folder of it' ((Why-Not-Judge "$repo/tests/port" $kit $more) -replace '^\w+ differs.*, in ') '1 files: crates/a.rs'
  So 'its own' (Why-Not-Judge $repo $kit $kit) ''; So 'a later one that changes tests' (Why-Not-Judge $repo $kit $mended) ''; So 'a later one that changes more' ((Why-Not-Judge $repo $kit $more) -replace '^\w+ differs.*, in ') '1 files: crates/a.rs'; So 'one from another line' ((Why-Not-Judge $repo $mended $aside) -replace '\b[0-9a-f]{12}\b', 'x') 'x does not descend from the kit''s x'; So 'an older one' ((Why-Not-Judge $repo $mended $kit) -replace '\b[0-9a-f]{12}\b', 'x') 'x does not descend from the kit''s x'
  $laid = Lay-Tests "$repo/tests" $mended $lab; So 'its tests are laid out by themselves' "$([IO.File]::ReadAllText("$laid/tests/port/scenarios/tray.ps1")) $(Test-Path "$laid/crates")" 'mended False'
  # What a run says it ran, and whether that was changed while it waited.
  Lay 'lab/artifacts/port/guest/big.exe' 'big'; $it = "$laid/tests/port/scenarios/tray.ps1"; $was = Origin "$laid/tests/sandbox" $lab $it $repo; So 'a laid folder is its commit''s' (Origin-Says $was) "of commit $($mended.Substring(0, 12))"
  [IO.File]::WriteAllText($it, 'an old form'); $now = Origin "$laid/tests/sandbox" $lab $it $repo; So 'another file in it is not' (Origin-Says $now) "of NO commit: tests/port/scenarios/tray.ps1 is not as in $($mended.Substring(0, 12))"; So 'and it is seen as another' ($was.sum -ne $now.sum) $true
  So 'a clean worktree is its commit''s' (Origin-Says (Origin $here $lab "$t/repo/tests/port/scenarios/tray.ps1")) "of commit $($aside.Substring(0, 12))"; $was = Origin $here $lab "$t/repo/tests/port/scenarios/tray.ps1"; [IO.File]::AppendAllText("$t/repo/tests/port/guest/eye.cs", 'x')
  $now = Origin $here $lab "$t/repo/tests/port/scenarios/tray.ps1"; So 'a helper that was touched' (@($now.loose) -join ' ') 'tests/port/guest/eye.cs'; So 'and that is another run' ($was.sum -ne $now.sum) $true; So 'a builder''s own copy' ((Origin-Says (Origin $here $lab "$t/lab/artifacts/cmds/scenarios/card.ps1")) -replace ' is not as in.*') 'of NO commit: ../lab/artifacts/cmds/scenarios/card.ps1'
  Lay 'lab/artifacts/rig/sets/kit-1/artifacts/ZIP.txt' "AB winmakase-1.zip`n"; Lay 'lab/artifacts/rig/sets/port-1-kit/artifacts/x'; So 'a kit' (Set-Kind $lab 'kit-1' '') 'the kit winmakase-1.zip, with its Noren'; So 'a set that looks like one' (Set-Kind $lab 'port-1-kit' '') 'the set port-1-kit, which is no kit, WITHOUT Noren'
  # Who is asked by no line, here in the pretend repository and then in ours.
  Lay 'repo/tests/gate.txt' "# a list`nsays nothing about: x`nport: tray -Loaded`ninstall: session on vm`n"; So 'one that no line asks' ((In-No-Line $here) -join ' ') 'bar'; Lay 'repo/tests/sandbox/scenarios/bar.ps1' "# Not in the gate, as it tries the rig`nx"; So 'one that says why not' ((In-No-Line $here) -join ' ') ''
  So 'every scenario of ours is in a line, or says in its head why not' ((In-No-Line "$PSScriptRoot/..") -join ' ') ''
  # A rig goes out only with a green restart of its own.
  function Ran([string]$At, [string]$Commit, [bool]$Pass, $Loose = @()) { Lay "lab/out/restart-$At/result.json" (@{ pass = $Pass; ran = @{ from = @{ commit = $Commit; loose = @($Loose) } } } | ConvertTo-Json -Depth 5) }
  Lay 'repo/tests/sandbox/run.ps1' 'changed'; $rig2 = Commit 'the rig'; Ran '1225-100000' $kit $true; Lay 'lab/out/restart-user-1225-110000/result.json' '{"pass":true}'
  So 'green, and only another part changed since' (Green-Since $repo $mended $lab 'restart') 'restart-1225-100000'; So 'the rig changed since' "$(Green-Since $repo $rig2 $lab 'restart')" ''; Ran '1225-120000' $rig2 $false; So 'a red one' "$(Green-Since $repo $rig2 $lab 'restart')" ''; Ran '1225-130000' $rig2 $true 'tests/sandbox/run.ps1'; So 'one whose files were of no commit' "$(Green-Since $repo $rig2 $lab 'restart')" ''; Ran '1225-140000' $rig2 $true; So 'its own green one' (Green-Since $repo $rig2 $lab 'restart') 'restart-1225-140000'
  # Nothing of ours opens a program with the right to read its memory. On 25 December the walk did it to every program on lane1's desktop, a game's client among them. For what runs on the PCs themselves, agent.ps1, desk.ps1 and tests/real,
  # this is the only check there is: what Windows tells of openings (guest/rig.ps1) is told in the lanes' own machines. Three words of PowerShell do it, in 5.1 and in 7, and so does whoever asks Windows for a right that has it in it, by the number or by its name.
  # [Desk]::PathOf asks without, and [Environment]::ProcessPath says one's own. A small .path is some record's own, as a rule, and counts only beside a Get-Process.
  # And Stop-Process without -Force, which looks first whose the program is, by its Handle.
  function Opens-Memory([string]$Text, [bool]$Script) {
    if ($Script) { $all = [Management.Automation.Language.Parser]::ParseInput($Text, [ref]$null, [ref]$null); $all.FindAll({ param($n) $n -is [Management.Automation.Language.CommandAst] -and $n.GetCommandName() -in 'Stop-Process', 'spps', 'kill' -and -not @($n.CommandElements | Where-Object { $_ -is [Management.Automation.Language.CommandParameterAst] -and $_.ParameterName -like 'f*' }).Count }, $true) | ForEach-Object { "$($_.GetCommandName()) without -Force" }; $all.FindAll({ param($n) $n -is [Management.Automation.Language.MemberExpressionAst] -and -not $n.Static -and ("$($n.Member)" -cin 'Path', 'MainModule', 'Modules' -or ("$($n.Member)" -in 'Path', 'MainModule', 'Modules' -and $n.Extent.StartScriptPosition.Line -match '\bGet-Process\b')) -and "$($n.Expression)" -notmatch 'Resolve-Path|Get-Location|Get-Command|SessionState' }, $true) | ForEach-Object { "$_" } }
    $code = $Text -replace '(?m)^\s*(#|//).*$'; [regex]::Matches($code, '\.(MainModule|Modules)\b|\b(ReadProcessMemory|NtReadVirtualMemory|NtQueryInformationProcess|MiniDumpWriteDump|PROCESS_ALL_ACCESS|PROCESS_VM_READ)\b') | ForEach-Object Value
    # To read 0x10, to change 0x8 and 0x20, and the four that hold them. What is no number can't be judged here, so it counts.
    foreach ($m in [regex]::Matches($code, '\bOpenProcess\s*\(\s*(?!uint\b)([^,]+),')) { $r = $m.Groups[1].Value.Trim(); $n = try { [long]$r } catch { -1 }; if ($n -lt 0 -or ($n -band 0x92000038L)) { "OpenProcess $r" } }
  }
  So 'the three words are known where they stand' (@(Opens-Memory 'Get-Process | ? { $_.Path }; $p[0].Path; "$($p.MainModule.FileName)"' $true).Count) 4; So 'also when they are small' (@(Opens-Memory 'Get-Process | % { $_.path }' $true).Count) 1; So 'and what is no process is not one of them' (@(Opens-Memory '(Resolve-Path $x).Path; [IO.Path]::GetTempPath(); [Desk]::PathOf($_.Id); (Get-Location).Path' $true).Count) 0
  So 'and one that ends a program without -Force' (@(Opens-Memory 'Stop-Process -Id 1; Stop-Process -Name a -Force; $x | Stop-Process -ErrorAction Stop; "Stop-Process -Id 1"' $true) -join '; ') 'Stop-Process without -Force; Stop-Process without -Force'
  $root = (Resolve-Path "$PSScriptRoot/../../..").ProviderPath; $all = @(Get-ChildItem "$root/tests", "$root/installer" -Recurse -File -Include *.ps1, *.psm1, *.cs, *.rs | Where-Object { $_.FullName -ne $PSCommandPath })
  So 'and the numbers, by what is in them' (@(Opens-Memory 'OpenProcess(uint a, bool i, int id); OpenProcess(0x1000, false, 1); OpenProcess(0x100001, false, 1); OpenProcess(0x1010, false, 1); OpenProcess(0x1FFFFF, false, 1); OpenProcess(all, false, 1); ReadProcessMemory(p)' $false) -join '; ') 'ReadProcessMemory; OpenProcess 0x1010; OpenProcess 0x1FFFFF; OpenProcess all'
  # By name, with what it may say and why: the rig asks its own programs for their rank, which is no memory, and the test of the file line plants the word.
  $may = @{ 'tests/sandbox/guest/rig.ps1' = 'NtQueryInformationProcess'; 'tests/sandbox/host/kit-files-test.ps1' = 'ReadProcessMemory' }
  So 'nobody opens a program with the right to read its memory' (@(foreach ($f in $all) { $at = [IO.Path]::GetRelativePath($root, $f.FullName).Replace('\', '/'); $w = @(Opens-Memory ([IO.File]::ReadAllText($f.FullName)) ($f.Extension -like '.ps*') | Where-Object { $_ -ne $may[$at] } | Select-Object -Unique); if ($w) { "$at ($($w -join ', '))" } }) -join ' ') ''
  So 'the first run of a second has its name' (Own-Folder "$t/runs" 'x' '2026-12-27 00:58:40') 'x-1227-005840'; So 'and one that begins on another lane in that second has a folder of its own' (Own-Folder "$t/runs" 'x' '2026-12-27 00:58:40') 'x-1227-005841'; So 'which is there' (@([IO.Directory]::GetDirectories("$t/runs")).Count) 2
  $hostFile = "$PSScriptRoot/scenarios.ps1"
  $runs = "$t/parallel"
  $barrier = [Threading.Barrier]::new(4)
  try {
    $won = @(1..4 | ForEach-Object -ThrottleLimit 4 -Parallel {
      . $using:hostFile
      $start = $using:barrier
      foreach ($round in 1..5) {
        if (-not $start.SignalAndWait(10000)) { throw 'the lanes did not reach the same start' }
        Own-Folder $using:runs "round-$round" '2026-12-27 00:58:40'
      }
    })
    So 'four lanes at once keep all five sets of traces' @($won | Sort-Object -Unique).Count 20
  } finally { $barrier.Dispose() }
} finally { foreach ($f in [IO.Directory]::GetFiles($t, '*', 'AllDirectories')) { [IO.File]::SetAttributes($f, 'Normal'); [IO.File]::Delete($f) }; foreach ($d in [IO.Directory]::GetDirectories($t, '*', 'AllDirectories') | Sort-Object Length -Descending) { [IO.Directory]::Delete($d) }; [IO.Directory]::Delete($t) }
if ($bad) { "$bad not so"; exit 1 }; "which file a scenario is, and which commit judges: $n cases as they should be"
