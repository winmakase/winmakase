# How the shell ends: at once, with what its config saves at its end on the disk, the programs it ran gone and the one it starts with its last breath started.
# Red on 24dc1158: the windows of three monitors stayed 160 to 210 ms on lane2, and 3.8 s at an update on lane3 under load.
# It alone catches a shell that takes its windows down one by one while everybody looks (1.6 s on three monitors), and one that ends so fast that the last notifications are lost.
# Dogfood 13 checks the instrumented shell's quit path on a fresh run.
# Must have run: quickshell, winmakase-hypr
. C:\t\port\Signals.ps1
$exe = 'C:\t\qs\bin\quickshell.exe'; $dir = 'C:\t\run\quit'; New-Item -ItemType Directory -Force $dir | Out-Null
[IO.File]::WriteAllText("$dir\shell.qml", @'
import QtQuick
import Quickshell
import Quickshell.Io
ShellRoot {
  readonly property string way: Quickshell.env("QUIT_WAY")
  PersistentProperties { reloadableId: "quit"; onLoaded: if (way === "early") Qt.exit(7) }
  FileView { id: saved; path: "C:/t/run/quit/saved-" + way + ".txt"; atomicWrites: true; printErrors: false }
  Process { command: ["ping", "-n", "90", "127.0.0.1"]; running: way !== "early"; onStarted: console.log("CHILD|" + processId + "|") }
  Component.onDestruction: {
    console.warn("the last word of " + way)
    Quickshell.execDetached(["cmd", "/c", "echo ran> C:\\t\\run\\quit\\ran-" + way + ".txt"])
    saved.setText("saved at the end of " + way)
  }
}
'@)
function Read-Open([string]$File) { $s = [IO.File]::Open($File, 'Open', 'Read', 'ReadWrite, Delete'); try { (New-Object IO.StreamReader $s).ReadToEnd() } finally { $s.Dispose() } }
$r = @{}
foreach ($way in 'asked', 'early', 'killed') {
  $env:QUIT_WAY = $way; $p = Start-Process $exe -ArgumentList '--no-color -n -p C:/t/run/quit' -PassThru -NoNewWindow -RedirectStandardOutput "$Out\quit-$way.txt" -RedirectStandardError "$Out\quit-$way.err.txt"; $null = [Desk]::Keep($p); $child = 0
  if ($way -ne 'early') { $null = Until 20 { (Read-Open "$Out\quit-$way.txt") -match 'CHILD\|(\d+)\|' }; if ((Read-Open "$Out\quit-$way.txt") -match 'CHILD\|(\d+)\|') { $child = [int]$Matches[1] }; Must "set-up: the program that the config runs is there, $way" ($child -and (Get-Process -Id $child -ErrorAction SilentlyContinue)) $child }
  if ($way -eq 'asked') { & $exe --no-color kill -p C:/t/run/quit --any-display 2>&1 | Out-Null }
  if ($way -eq 'killed') { Stop-Process -Id $p.Id -Force }
  $ended = $p.WaitForExit(15000); $saved = "$dir\saved-$way.txt"; $has = if (Test-Path $saved) { [IO.File]::ReadAllText($saved) }
  $log = @(Get-ChildItem C:\t\run\quickshell\by-id -Recurse -File -Filter log.log -ErrorAction SilentlyContinue | Where-Object { (Read-Open $_.FullName).Contains("the last word of $way") }).Count
  $ran = Until $(if ($way -eq 'killed') { 1 } else { 8 }) { Test-Path "$dir\ran-$way.txt" }
  $r[$way] = [pscustomobject]@{ Ended = $ended; Code = $(if ($ended) { $p.ExitCode }); Saved = "$has"; Log = $log; Ran = $ran; Child = [bool]($child -and (Get-Process -Id $child -ErrorAction SilentlyContinue)) }
  Note $way "$($r[$way])"; if (-not $ended) { Stop-Process -Id $p.Id -Force }
}
$env:QUIT_WAY = ''; $a = $r['asked']; $e = $r['early']; $k = $r['killed']
Must 'set-up: a shell that is killed saves nothing, so these rows can see it' ($k.Ended -and -not $k.Saved -and -not $k.Log -and $k.Ran -lt 0) "$k"
Check 'asked to quit it ends well, with what the config saves at its end on the disk' ($a.Ended -and $a.Code -eq 0 -and $a.Saved -eq 'saved at the end of asked') "$a"
Check 'its last word is in its log' ($a.Log -eq 1) "in $($a.Log) logs"
Check 'the program it started with its last breath ran' ($a.Ran -ge 0) "after $($a.Ran) ms"
Check 'the program it ran has gone with it' (-not $a.Child) ''
Check 'a config that quits while it loads ends too, with its own number' ($e.Ended -and $e.Code -eq 7 -and $e.Saved -eq 'saved at the end of early') "$e"

# Omarchy's own, on three monitors, after some of it was open.
$three = '2 DEL40A3 Panel_0001 0 0 640 1066', '1 GSM7714 Panel_00002+ 640 0 640 1066', '3 GSM5B09 Panel_03 1280 0 638 1066'; Put-Screens $(Hypr-Exe), $exe $three
$quits = @(); $seen = @(); $bad = @(); $rooms = @()
foreach ($n in 1..3) {
  $null = Start-Shell; if ($n -eq 1) { Check-Screens 3 'at the start' }
  foreach ($q in 'omarchy.clock', 'omarchy.audio', 'omarchy.menu') { Ipc shell summon $q '{}' | Out-Null; Pause 1000 'it opens'; Ipc shell hide $q | Out-Null; Pause 400 'it goes' }
  $had = @(Shell-Windows).Count; $room = Strip; & $exe kill -p /t/omarchy/shell --any-display 2>&1 | Out-Null; $t = [Diagnostics.Stopwatch]::StartNew()
  while (@(Shell-Windows).Count -and $t.ElapsedMilliseconds -lt 15000) { Start-Sleep -Milliseconds 2 }; $seen += [int]$t.ElapsedMilliseconds
  $null = $script:shell.WaitForExit(15000); $quits += [int]$t.ElapsedMilliseconds; $code = $script:shell.ExitCode
  $null = Until 1 { (Strip) -eq 0 }; $rooms += "$room then $(Strip)"
  $after = ((Read-Open "$Out\shell.txt") + (Read-Open "$Out\shell.err.txt")) -split "Exiting due to IPC request\." | Select-Object -Last 1
  $said = @($after -split "\r?\n" | Where-Object { $_ -match 'TypeError|ReferenceError|FATAL|CRITICAL' }); $bad += $said
  Note "quit $n" "$had windows, none after $($seen[-1]) ms, the program gone after $($quits[-1]) ms, number $code; said after it was asked: $(@($after -split "\r?\n" | Where-Object { $_.Trim() } | Select-Object -First 6) -join ' | ')"
}
function Mid($A) { @($A | Sort-Object)[1] }
Check 'Omarchy''s windows are gone within a tenth of a second of the word, all of them' ((Mid $seen) -lt 100) "$($seen -join ', ') ms"
Check 'and so is the program' ((Mid $quits) -lt 150) "$($quits -join ', ') ms"
Check 'the bar''s room is Windows'' again' (-not @($rooms | Where-Object { $_ -notmatch '^[1-9]\d* then 0$' }).Count) ($rooms -join ', ')
Check 'Omarchy says of no error at its end' (-not $bad.Count) "$($bad | Select-Object -First 4)"
