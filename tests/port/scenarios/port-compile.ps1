# A new version's files are compiled ahead of its first start, while the one before it still runs: "quickshell compile". Qt keeps what it compiled by the path, and each version of ours lies in a folder of its own.
# Red on 24dc1158, which has no such command, and on a build that compiled under another name of the folder: 100 files anew all the same.
# It alone catches a first start that compiles Omarchy's panels while the user is already at work: the shell stood still for 1.2 s then.
# Not in the gate, as nobody has said yet that it should be.
# Must have run: quickshell, winmakase-hypr
. C:\t\port\Signals.ps1
$exe = 'C:\t\qs\bin\quickshell.exe'
function Lines { @(Get-ChildItem C:\t\home\.local\state\winmakase\logs\shell-*.log -ErrorAction SilentlyContinue | Sort-Object CreationTime | Get-Content) }
function Caches { @(Get-ChildItem C:\t, $env:LOCALAPPDATA -Recurse -Directory -Filter qmlcache -ErrorAction SilentlyContinue) }
function Kept { @(Caches | ForEach-Object { Get-ChildItem $_.FullName -File }).Count }
function Empty { Caches | ForEach-Object { Get-ChildItem $_.FullName -File | Remove-Item -Force }; Must 'set-up: nothing compiled is left' ((Kept) -eq 0) (Kept) }
# Starts the shell, waits until all of it is there, and says how many files it compiled and how long it stood still at most.
function Try-Start([string]$As) {
  $was = @(Lines).Count; $null = Start-Shell; $null = Until 90 { [bool](@(Lines | Select-Object -Skip $was) -match ' load step=settled') }; $l = @(Lines | Select-Object -Skip $was)
  $settled = "$($l | Where-Object { $_ -match ' load step=settled' } | Select-Object -Last 1)"; $files = if ($settled -match ' compiled=(\d+)') { [int]$Matches[1] } else { -1 }
  $still = @($l | ForEach-Object { if ($_ -match ' stall .*?longest-ms=(\d+)') { [int]$Matches[1] } } | Sort-Object -Descending)
  $first = "$($l | Where-Object { $_ -match ' first-frame ' } | Select-Object -First 1)" -replace '^.* up=(\d+).*$', '$1'
  if (-not $settled -or -not $first) { Must "the shell records its load stages $As" $false 'shell timing log off or incomplete, expected WINMAKASE_PROFILE=1' | Out-Host }
  Note $As "compiled $files, stood still at most $($still | Select-Object -First 3) ms, first frame after $first ms; $($settled -replace '^.* shell ', '')"; [pscustomobject]@{ Files = $files; Still = [int]"$($still | Select-Object -First 1)" }
}
function Quit { & $exe kill -p /t/omarchy/shell --any-display 2>&1 | Out-Null; Must 'set-up: the shell has ended' ($script:shell.WaitForExit(15000)) }
$null = Try-Start 'the first of this PC' | Out-Host; Quit; Empty
$script:tried = $null; Try-Start 'the first of a version' | ForEach-Object { if ($_ -is [string]) { $_ } else { $script:tried = $_ } }; $cold = $tried
Must 'set-up: the first start of a version compiles' ($cold.Files -gt 50) $cold.Files

# As at an update: while the shell runs. Here it is even the same one.
$before = @(Shell-Windows).Count; $lines = @(Lines | Where-Object { $_ -match ' shell start ' }).Count; Caches | ForEach-Object { Get-ChildItem $_.FullName -File | Remove-Item -Force -ErrorAction SilentlyContinue }; $left = Kept
$t = [Diagnostics.Stopwatch]::StartNew(); $said = & $exe --no-color compile -p /t/omarchy/shell 2>&1 | Out-String; $code = $LASTEXITCODE; $ms = $t.ElapsedMilliseconds; Note 'compile' "$ms ms, number $code, $left files before and $(Kept) after: $($said.Trim())"
Check 'it compiles Omarchy''s files and ends well' ($code -eq 0 -and (Kept) - $left -gt 50) "number $code, $((Kept) - $left) files in $ms ms"
Check 'the shell that runs notices nothing' ((Shell-Alive) -and (Ipc shell ping) -match 'ok|pong' -and @(Shell-Windows).Count -eq $before -and @(Lines | Where-Object { $_ -match ' shell start ' }).Count -eq $lines) "windows $before, then $(@(Shell-Windows).Count)"
Quit; $script:tried = $null; Try-Start 'after it was compiled ahead' | ForEach-Object { if ($_ -is [string]) { $_ } else { $script:tried = $_ } }; $warm = $tried
Check 'then the first start compiles nothing' ($warm.Files -eq 0) "$($warm.Files), and $($cold.Files) without it"
Check 'and the shell stands still for less than half as long' ($warm.Still * 2 -lt $cold.Still) "$($warm.Still) ms, and $($cold.Still) ms without it"

New-Item -ItemType Directory -Force C:\t\run\broken | Out-Null; [IO.File]::WriteAllText('C:\t\run\broken\shell.qml', "import Quickshell`nShellRoot { NoSuchThing {} }"); $said = & $exe --no-color compile -p C:/t/run/broken 2>&1 | Out-String; $code = $LASTEXITCODE
Check 'a config that can''t load is found out' ($code -eq 1 -and $said -match 'NoSuchThing') "number ${code}: $($said.Trim())"
Check 'the shell is alive' (Shell-Alive) ''
