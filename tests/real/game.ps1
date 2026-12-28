<#
.SYNOPSIS
A game is played on one monitor of a real PC, and our session comes and goes beside it. In a kit's gate it is the line "port: game from lane1-desk".
.DESCRIPTION
Whoever looks after that PC starts it there, in Windows PowerShell on that desktop, without an administrator's rights, when nobody sits at it. The kit has to be installed there. This installs nothing and sets nothing.
The game is a stand-in, tests/port/guest/Game.cs. It goes small when it loses the front and when the space for windows on its own monitor changes, and writes down what happens to it.
It ends our session if one runs, by the kit's own command. It opens one window of its own on another monitor and the game on the middle one, and goes there and back once with Alt+Tab. Then the session comes, goes and comes
again beside the game, with Alt+Tab once more and a chord of ours in between, and the game ends. At last the session ends, and is started again if it ran before. A second window of its own lies under the game all the while.
It alone catches what a second real monitor does to a game and to what lies under it: in every lane the monitors are parts of one screen, whose space for windows they have in common.
The first real key, click or movement of the mouse ends it, and that is NO RESULT and no red. Of somebody's own windows it keeps how many are not where they were, and nothing else.
.EXAMPLE
powershell.exe -ExecutionPolicy Bypass -File tests/real/game.ps1 -Zip <the kit> -Out <LAB>/out/real/<the first 16 of its SHA-256>/game/1225-0830 -Place lane1-desk -By 'the laptop tab'
#>
param([Parameter(Mandatory)][string]$Zip, [Parameter(Mandatory)][string]$Out, [Parameter(Mandatory)][string]$Place, [Parameter(Mandatory)][string]$By, [string]$Local = $env:LOCALAPPDATA) # where it is installed. Another place only to try this in a Sandbox
$ErrorActionPreference = 'Stop'; . "$PSScriptRoot/result.ps1"; . "$PSScriptRoot/ground.ps1"; . "$PSScriptRoot/left.ps1"; if (Test-Path "$Out/result.json") { throw "$Out has a result already: every run gets a new folder" }
$began = [Diagnostics.Stopwatch]::StartNew(); $none = ''; $game = $null; $mouse = $null; $own = $false; $ran = $null; $temp = "$env:TEMP\winmakase-game-$PID"; $told = "$temp\told.txt"
Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing @'
using System; using System.Drawing; using System.Runtime.InteropServices; using System.Threading; using System.Windows.Forms;
// The window that Alt+Tab goes to, on a thread of its own.
public static class Mine {
  [DllImport("user32")] static extern bool ShowWindow(IntPtr h, int how);
  static Form f, under; public static long Under;
  // The one under the game has a size of its own that nobody changes, as a game's launcher has.
  public static void Open(int x, int y, Rectangle on) {
    var ready = new ManualResetEvent(false);
    var t = new Thread(delegate() {
      under = new Form { Text = "A test of Winmakase, under the game", FormBorderStyle = FormBorderStyle.FixedSingle, MaximizeBox = false, Size = new Size(640, 400), StartPosition = FormStartPosition.Manual, Location = new Point(on.X + on.Width / 3, on.Y + on.Height / 3) }; Under = under.Handle.ToInt64();
      f = new Form { Text = "A test of Winmakase", Size = new Size(640, 400), StartPosition = FormStartPosition.Manual, Location = new Point(x, y), BackColor = Color.SteelBlue };
      f.MouseDown += delegate { f.TopMost = false; };
      f.Shown += delegate { ShowWindow(under.Handle, 4); ShowWindow(f.Handle, 1); f.TopMost = true; ready.Set(); }; Application.Run(f); }); // Windows hides the first window of a program that was started hidden. The second time it is shown.
    t.IsBackground = true; t.SetApartmentState(ApartmentState.STA); t.Start(); ready.WaitOne(10000);
  }
  public static void Close() { if (f != null && !f.IsDisposed) f.Invoke(new Action(f.Close)); }
}
'@

# ---- The game ----
# Somebody's own programs have no name here.
function Nameless([string]$Line) { $l = [regex]::Replace($Line, '(?<=(LOST the front to|in front:) )(?!(game|powershell|explorer|quickshell|winmakase\S*) \[|nobody).*$', 'another'); [regex]::Replace($l, 'class=(?!game\b|powershell\b)\S+', 'class=another') }
function Told([int]$Since = 0) { if (-not (Test-Path $told)) { return @() }; $r = New-Object IO.StreamReader (New-Object IO.FileStream $told, 'Open', 'Read', 'ReadWrite, Delete'); try { @($r.ReadToEnd() -split '\r?\n' | Where-Object { $_ } | Select-Object -Skip $Since | ForEach-Object { Nameless $_ }) } finally { $r.Dispose() } }
function Of([string]$What, [int]$Since) { @(Told $Since | Where-Object { $_ -match $What }) }
function In-Front { $w = [Desk]::Describe([Desk]::GetForegroundWindow()); if ($w.Process -eq $PID) { 'mine' } elseif ($w.Process -eq $game.Id) { 'the game' } elseif ($w.Class -in 'Progman', 'WorkerW', 'Shell_TrayWnd', '') { 'nobody' } else { 'another' } }
function Playing { $w = [Desk]::Describe([Desk]::GetForegroundWindow()); $w.Process -eq $game.Id -and (Near $w.X $on.X) -and (Near $w.Y $on.Y) -and (Near $w.W $on.Width) -and (Near $w.H $on.Height) }
function Under { $w = [Desk]::Describe([IntPtr][Mine]::Under); "$($w.W)x$($w.H) at $($w.X),$($w.Y)" }
# Away from it and back again, as a person does. Nothing is pressed while a window of somebody's is in front.
function There-And-Back {
  $mark = (Told).Count; $f = In-Front; if ($f -ne 'the game') { return [pscustomobject]@{ Good = $false; Said = "not tried, as the game was not in front, but $f" } }
  Untouched; [Desk]::Chord(@(0xA4, 0x09)); $away = Until 5 { (In-Front) -notin 'the game', 'nobody' }; $null = Until 3 { (Of ' WENT SMALL' $mark).Count }; $null = Until 1 { $false }; $to = In-Front; if ($to -eq 'another') { throw 'STOPPED: Alt+Tab went to a window that is not ours, so it was not pressed again' }
  [Desk]::Chord(@(0xA4, 0x09)); $back = Until 5 { Playing }; [pscustomobject]@{ Good = $away -ge 0 -and $back -ge 0 -and (Of ' LOST ' $mark).Count -eq 1; Said = "away after $away ms to $to, back after $back ms: $((Told $mark) -join ' | ')" }
}
function Judge([string]$When, [int]$Since) {
  $bad = Of ' (LOST|WENT SMALL|WAS PUT|MINDS|THE MOUSE)' $Since; Check "the game keeps the front, its size, its place and the mouse as we $When" ($bad.Count -eq 0 -and (Playing)) $(if ($bad.Count) { (Told $Since) -join ' | ' } else { "in front: $(In-Front)" })
  $space = Of ' ON ITS OWN MONITOR ' $Since; Check "and the space for windows on its monitor stays the same as we $When" ($space.Count -eq 0) ($space -join ' | ')
}
# Our session comes while the game is played. What of ours is seen on its monitor until 10 s after: on lane1 the last came 6 s after the start.
function Come([string]$When) {
  $mark = (Told).Count; $was = @(Noren).Count; $seen = [ordered]@{}; $at = @{ up = -1 }; $clock = [Diagnostics.Stopwatch]::StartNew(); Kit 'start'
  $null = Until 100 { foreach ($o in Ours-On $on) { if (-not $seen[$o]) { $seen[$o] = $clock.ElapsedMilliseconds } }; if ($at.up -lt 0 -and (Phase) -eq 'running') { $at.up = $clock.ElapsedMilliseconds }; $at.up -ge 0 -and $clock.ElapsedMilliseconds -gt $at.up + 10000 }
  Check "the session is up as we $When" ($at.up -ge 0) "after $($at.up) ms, $(Phase)"; if ($at.up -lt 0) { throw 'it ends here' }
  Judge $When $mark; Check "nothing of ours is on its monitor as we $When" ($seen.Count -eq 0) (($seen.Keys | ForEach-Object { "$_ after $($seen[$_]) ms" }) -join ' | ')
  foreach ($m in $beside) { Check "the monitor at $($m.X),$($m.Y) has its bar and its wallpaper as we $When" (Bar-And-Wallpaper $m) ((Ours-On $m) -join ' | ') }
  $new = @(Noren | Select-Object -Skip $was); $left = @($new -match 'what=left-to-program .*class=game '); $asks = @($new -match ' noren-(focus|front .*class=game) ')
  if (-not $new) { Check 'this start has timings' $false 'hypr timing log off or missing. Set profile = true in session.toml and restart Winmakase.'; throw 'it ends here' }
  Check "the window manager leaves the game its monitor once, and asks for the keyboard for nobody, as we $When" ($left.Count -eq 1 -and $asks.Count -eq 0) ((@($left) + $asks | ForEach-Object { Nameless $_ }) -join ' | ')
}
try {
  # ---- The ground ----
  $app = Installed
  $bar = (& "$app\winmakase.exe" taskbar | Out-String).Trim(); $tab = if (Test-Path "$data\config.toml") { [regex]::Match([IO.File]::ReadAllText("$data\config.toml"), '(?m)^\s*alt_tab\s*=\s*"([^"]*)"').Groups[1].Value }
  if ($bar -ne 'leave' -or $tab -ne 'windows') { throw "STOPPED: the try for a game wants 'winmakase taskbar leave' and [keys] alt_tab = ""windows"", and there it is '$bar' and '$tab'" }
  if (-not [Somebody]::Watch()) { throw "STOPPED: it can't see whether somebody touches the PC" }; $null = Until 2 { $false }
  $null = New-Item -ItemType Directory -Force $temp; & C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe /nologo /target:winexe "/out:$temp\game.exe" (Resolve-Path (File-Of 'Game.cs' 'port/guest')).Path | Out-Host; if ($LASTEXITCODE) { throw 'the game is not built' }
  $ran = (Phase) -eq 'running'; if ((End-Session) -lt 0) { Check 'the session that ran ends' $false (Phase); throw 'it ends here' }; $null = Until 2 { $false }
  $left = @(Let-Go); $all = @([Behind]::Monitors() | ForEach-Object { $_[0] }); $on = $all[[int][math]::Floor($all.Count / 2)]; $beside = @($all | Where-Object { $_ -ne $on }); $desk = Desk-Now @($PID)
  Check 'the PC has more than one monitor' ($beside.Count -ge 1) "$($desk.Monitors). The game is on the one at $($on.X),$($on.Y)$(if ($left.Count) { ". The keys $($left -join ' and ') were down from a session before, and have been let go" })"

  # ---- Without us ----
  # The game keeps the mouse on its monitor, so it is there before.
  $mouse = [Windows.Forms.Cursor]::Position; $null = [Desk]::SetCursorPos([int]($on.X + $on.Width / 2), [int]($on.Y + $on.Height / 2)); $null = Until 0.5 { $false }
  $m = if ($beside.Count) { $beside[0] } else { $on }; [Mine]::Open($m.X + 200, $m.Y + 200, $on); $own = $true; $under = Under
  # Windows lets a program to the front that is started from the one in front. So its own window is clicked first, as somebody does who starts a game.
  $null = [Desk]::SetCursorPos($m.X + 500, $m.Y + 500); $null = Until 0.4 { $false }; $at = [Desk]::At($m.X + 500, $m.Y + 500); if ($at.Process -ne $PID) { throw "STOPPED: its own window is not what a click there would reach, but one of $($at.Class)" }
  [Desk]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [Desk]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); if ((Until 3 { [Desk]::Describe([Desk]::GetForegroundWindow()).Process -eq $PID }) -lt 0) { throw "STOPPED: its own window does not come to the front by a click, but $(In-Front)" }
  $null = [Desk]::SetCursorPos([int]($on.X + $on.Width / 2), [int]($on.Y + $on.Height / 2)); $game = Start-Process "$temp\game.exe" "$told $($on.X) $($on.Y) $($on.Width) $($on.Height) own" -PassThru
  if ((Until 5 { Playing }) -lt 0) { throw "STOPPED: the game does not come to the front by itself, but $(In-Front)" }
  $t = There-And-Back; if (-not $t.Good) { throw "STOPPED: without us Alt+Tab does not go away from the game and back: $($t.Said)" }

  # ---- Beside us ----
  Come 'come'; $t = There-And-Back; Check 'Alt+Tab goes away from the game and comes back to it' $t.Good $t.Said
  # Win+Ctrl+Right, Omarchy's "Move grouped window focus right": without a group of windows it does nothing.
  $was = @(Noren).Count; Untouched; [Desk]::Chord(@(0x5B, 0xA2, 0x27)); $ms = Until 5 { @(Noren | Select-Object -Skip $was) -match ' hypr chord name=' }; $null = Until 0.5 { $false }; $held = @([Desk]::Held())
  Check 'a chord of ours is heard beside the game, and leaves no key down' ($ms -ge 0 -and $held.Count -eq 0 -and (Playing)) "heard after $ms ms, in front: $(In-Front), down: $($held -join ' ')"
  $mark = (Told).Count; $ms = End-Session; $null = Until 2 { $false }; Check 'the session ends beside the game' ($ms -ge 0) "$ms ms, $(Phase)"; Judge 'go' $mark
  Come 'come again'; Stop-Process -Id $game.Id -Force; $ms = Until 20 { Bar-And-Wallpaper $on }; Check 'when the game ends, its monitor has our bar and our wallpaper' ($ms -ge 0) "after $ms ms: $((Ours-On $on) -join ' | ')"
  $null = Until 2 { $false }; Check 'and a window that lay under it has not moved' ((Under) -eq $under) "$(Under), was $under"

  # ---- As it was ----
  $ms = End-Session; $null = Until 1 { $false }; $at = Under; Check 'nor has it when our session has ended' ($ms -ge 0 -and $at -eq $under) "$at, was $under"
  [Mine]::Close(); $own = $false; $null = Until 3 { $false }; $behind = @(Left-Behind $desk (Desk-Now @($PID, $game.Id))); Check 'nothing is left behind: no key, no program of ours, no other space for windows, nothing on the windows of others' ($behind.Count -eq 0) ($behind -join ' | ')
} catch {
  if ("$_" -match '^STOPPED') { $none = "$_" } elseif ("$_" -ne 'it ends here') { $none = "the script itself stopped: $_, line $($_.InvocationInfo.ScriptLineNumber)" }
} finally {
  if ($game -and -not $game.HasExited) { Stop-Process -Id $game.Id -Force -ErrorAction SilentlyContinue }; if ($own) { try { [Mine]::Close() } catch { } }; if ($mouse -and -not [Somebody]::Did) { $null = [Desk]::SetCursorPos($mouse.X, $mouse.Y) }
  if ($null -ne $ran) { $end = End-Session; if ($ran) { Kit 'start' }; "our session: $(if ($end -lt 0) { 'DID NOT END; ' })$(if ($ran) { 'started again, as it ran before' } else { 'ended, as it did not run before' })" | Out-Host }
  $null = New-Item -ItemType Directory -Force $Out; [IO.File]::WriteAllLines("$Out/game.txt", [string[]]@(Told))
}
$code = Write-Real $Out $Zip $Place $checks '' $none ([int]$began.Elapsed.TotalSeconds) $PSCommandPath $By; "$(@('green', 'RED', '', "NOT A RESULT: $none")[$code]), $Out"; exit $code
