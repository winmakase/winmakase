#Requires -Version 7
# Where a scenario may run. A mistake here can move the windows of somebody who works at that PC, so it is a refusal with a test and no habit.  pwsh -File tests/sandbox/host/lanes-test.ps1
$ErrorActionPreference = 'Stop'; . "$PSScriptRoot/lanes.ps1"; $bad = 0; $n = 0; $quiet = "# About the bar.`n$('Start-Hypr')"
function Case([string]$What, [string]$Place, [string]$Text, [string]$Helpers, [string]$Refused) {
  $script:n++; $said = "$(Not-On $Place 'x' $Text $Helpers)"; if ($Refused ? $said -notmatch $Refused : $said) { $script:bad++; "RED   $What, on $($Place): '$said', and it should be '$Refused'" }
}
foreach ($p in The-Lanes) { Case 'one that says nothing runs in every Sandbox and on our machine' $p $quiet '' '' }
foreach ($p in 'lane1-desk', 'lane2-desk', 'sandbox', 'a lane that nobody has told us of') {
  Case 'one that says nothing never runs on a desktop' $p $quiet '' 'does not say that it may run on a desktop'
  Case 'nor one that names the other two' $p "# May run on: sandbox, machine`n" '' 'does not say'
  Case 'one that names it may' $p "# May run on: sandbox, desktop`n" '' ''
  Case 'and still never gives Noren the word' $p "# May run on: desktop`nStart-Process winmakase-hypr.exe --desk" '' '--desk'
}
foreach ($p in 'lane2', 'vm', 'lane1-desk') {
  Case 'the word in the scenario' $p "Start-Process x -ArgumentList '--super', 'win', '--desk'" '' '--desk'
  Case 'the word in a file that it brings along' $p "# May run on: sandbox, machine, desktop`n. behind.ps1" "`$backend = @('--desk')" '--desk'
  Case 'a comment about it is no use of it' $p "# May run on: sandbox, machine, desktop`n# without --desk Noren says no" '' ''
}
Case 'one for a desktop only is not for the machine' 'vm' "# May run on: desktop`n" '' 'may run on a machine'
foreach ($p in The-Lanes) { Case 'one that needs a card runs nowhere without one' $p "# Needs: a real graphics card`n# May run on: sandbox, machine, desktop`n" '' 'draws without one' }
Case 'and on a desktop it does' 'lane1-desk' "# Needs: a real graphics card`n# May run on: desktop`n" '' ''
foreach ($t in '# It locks Windows', "Ask-Host 'connect'", '[Meter]::Now()') { foreach ($p in 'lane1', 'vm', 'vm5') { Case 'one that needs a window of its own, a lock or a sound' $p $t '' 'needs lane2' }; Case 'and there it runs' 'lane2' $t '' '' }
foreach ($c in @('one that is about Noren, and there is none', "# Must have run: quickshell, winmakase-hypr`n", $false, $true), @('and there is one', "# Must have run: quickshell, winmakase-hypr`n", $true, $false), @('one that is not', "# Must have run: quickshell`nHypr-Exe # winmakase-hypr`n", $false, $false)) { $n++; if ((Lacks-Noren $c[1] $c[2]) -ne $c[3]) { $bad++; "RED   $($c[0]): it should $($c[3] ? 'be' : 'not be') refused" } }
foreach ($c in @('the same tests and programs', 'a|kit-1', $false, @{ kind = 'a|kit-1'; names = @('x') }, $true), @('another kit', 'a|kit-1', $false, @{ kind = 'a|kit-2'; names = @('x') }, $false), @('tests from another folder', 'a|kit-1', $false, @{ kind = 'b|kit-1'; names = @('x') }, $false),
    @('one that wants a Windows of its own', 'a|kit-1', $false, @{ kind = 'a|kit-1'; names = @('x'); alone = $true }, $false), @('nor does such a turn take anybody in', 'a|kit-1', $true, @{ kind = 'a|kit-1'; names = @('x') }, $false),
    @('one of which nothing is left', 'a|kit-1', $false, @{ kind = 'a|kit-1'; names = @() }, $false), @('one from before this rule, which says nothing', 'a|kit-1', $false, $null, $false)) {
  $n++; if ((Goes-Along $c[1] $c[2] $c[3]) -ne $c[4]) { $bad++; "RED   going along in a turn: $($c[0])" }
}
# What there is today: no scenario and no helper of anybody's says the word, and none is for a desktop.
foreach ($f in Get-ChildItem "$PSScriptRoot/../../*/scenarios/*.ps1", "$PSScriptRoot/../../*/guest/*.ps1") { $n++; $not = Not-On 'a desktop' $f.BaseName ([IO.File]::ReadAllText($f)) ''; if (-not $not) { $bad++; "RED   $($f.Name) could run on a desktop" } elseif ($not -match '--desk,') { $bad++; "RED   $($f.Name) says --desk" } }
if ($bad) { "$bad not so"; exit 1 }; "where a scenario may run: $n cases as they should be"
