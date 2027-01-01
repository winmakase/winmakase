# Our session ends and starts while monitors are away, and they come back to one that has never seen them. Once all are away, as with a KVM at the other PC (lane3, 25 December, 23:10: a kit was put on then, and his 13 windows went into one
# workspace), and once all but the first, as with a laptop off its dock (lane1, monitors/1225-2355). Pretend monitors, and the test does to the windows what Windows did on lane1's real ones: onto the screen that is left, and home again 0.15 s after
# the monitors are back. The third time they come home late, after Noren's first look at the three monitors and before anything has its place, as on lane3 on 26 December at 05:06, where 5 of 13 windows ended on the main monitor. No clock makes
# them late: the stand-in waits for a program that ends when all are home (Hold.cs), and nothing is placed before the stand-in has admitted it. The last two times they come back in two steps, as on lane1 on 26 December at 07:10: for 0.8 s Windows had a wrong pair, and when it had all three it
# had lost where the windows were, put them all onto the main monitor and never home. Then only what the stand-in left on them says where they belong: once it sees the pair as well, and once only what comes of it. That the bars come back is session-switches'. What a PC needs that is in this state already was tried with 69b88b11fcde: end the session, winmakase-hypr --forget, and start when the monitors are back.
# Red means: a window was not on its monitor, its workspace and its place afterwards, a monitor showed another workspace, or the keyboard was elsewhere.
# Must have run: winmakase-session, winmakase-hypr, quickshell
# Takes long: a real install, and the session starts seven times
. C:\kit\rig\session-tools.ps1
. C:\t\install\session.ps1
. C:\t\install\monitors.ps1
. C:\t\step4\tiles.ps1
Add-Type 'using System; using System.Runtime.InteropServices; public static class Hand { [DllImport("user32")] static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int t, uint f); public static void Put(long h, int x, int y, int w, int t) { SetWindowPos(new IntPtr(h), IntPtr.Zero, x, y, w, t, 0x14); } }'
$hold = "$tileDir\hold.exe"; & C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe /nologo /target:winexe "/out:$hold" C:\t\step4\Hold.cs | Out-Host; if ($LASTEXITCODE) { throw 'NOT A RESULT: hold.exe is not built' }
$three = '2 DEL40A3 Panel_0001 0 0 640 1066', '1 GSM7714 Panel_00002+ 640 0 640 1066', '3 GSM5B09 Panel_03 1280 0 638 1066'; $kvm = , '1 TXD0001 HDMI 0 0 1918 1066'; $pair = '2 DEL40A3 Panel_0001 0 0 958 1066', '1 GSM7714 Panel_00002+ 960 0 958 1066'; $names = 'left', 'left2', 'middle', 'right', 'hidden'
function Hypr-Do([string]$What) { [Desk]::Request($hyprPipe, "dispatch $What") | Out-Null }
function Shows { @(Hyprctl 'monitors' | ForEach-Object { $_ } | Sort-Object x | ForEach-Object { "$($_.activeWorkspace.id) at $($_.x),$($_.y)" }) -join ' ; ' }
function Keys-On { $h = (Front).Handle; $n = @($tiles.Keys | Where-Object { $tiles[$_].Handle -eq $h })[0]; if ($n) { $n } else { Say-Front (Front) } }
function Rects { $r = @{}; foreach ($n in $names) { $r[$n] = [Desk]::Describe([IntPtr]$tiles[$n].Handle) }; $r }
function Noren-Says([string]$What, [int]$After) { @(Get-ChildItem "$data\home\.local\state\winmakase\logs\hypr-*.log" -ErrorAction SilentlyContinue | Sort-Object CreationTime | ForEach-Object { Lines $_.FullName } | Select-Object -Skip $After | Where-Object { $_ -match $What }) }
function Arrange([string]$Which) {
  foreach ($n in $names) {
    # A new workspace starts on the active monitor. Create the spare on its own monitor
    # so that bringing the monitors back does not also ask Omarchy to move it home.
    if ($n -eq 'hidden') { Hypr-Do "hl.dsp.focus({ monitor = '$($m[0].name)' })" }
    Hypr-Do "hl.dsp.window.move({ window = 'address:0x$('{0:x}' -f $tiles[$n].Handle)', workspace = '$($on[$n])', follow = false })"
    Must "set-up: '$n' is on workspace $($on[$n]) $Which" ((Until 10 { (Client-Of $tiles[$n].Handle).workspace.id -eq $on[$n] }) -ge 0) (State $n)
  }
  $spareWorkspace = @(Hyprctl 'workspaces' | ForEach-Object { $_ } | Where-Object { $_.id -eq $spare })[0]
  Must "set-up: workspace $spare is on the left monitor $Which" ($spareWorkspace.monitor -eq $m[0].name) "$($spareWorkspace.monitor), expected $($m[0].name)"
  foreach ($n in 'left', 'right', 'middle') { Hypr-Do "hl.dsp.focus({ window = 'address:0x$('{0:x}' -f $tiles[$n].Handle)' })"; Must "set-up: '$n' has the keyboard $Which" ((Until 5 { (Keys-On) -eq $n }) -ge 0) (Keys-On) }
  $script:was = At-Rest-State $names; $script:shown = Shows; $script:home3 = Rects; Note "before, $Which" "$was; showing $shown"
}
# The switch is on the other PC, for so long that the old session has done with it, and our session ends there and starts again.
function Away([string]$Which, [string[]]$Left) {
  $said = @(Noren-Says '.').Count; Set-Monitors $Left; $i = 0; foreach ($n in $names) { $i++; $r = $home3[$n]; [Hand]::Put($tiles[$n].Handle, 40 * $i, 40 * $i, $r.W, [math]::Min($r.H, 900)) }
  $ms = Until 25 { (Noren-Says 'noren-monitors .*count=[01] ' $said).Count }; $told = Noren-Says 'noren-(monitors|kept) ' $said; Must "set-up: the old session has seen them go, $Which" ($ms -ge 0) "after $ms ms"; $null = At-Rest-State $names; Note "the old session, $Which" "$(($told | ForEach-Object { Cut $_ 90 }) -join ' | '); $(State $names)"
  $null = Say-To 'stop'; Must "set-up: the session is over while they are away, $Which" ((Until 60 { (Phase) -eq 'stopped' }) -ge 0) (Phase); $said = @(Noren-Says '.').Count; Start-It "while they are away, $Which"; $null = At-Rest-State $names
  if (-not @(Noren-Says 'hypr start ' $said).Count) { Must 'the new session has timings' $false 'hypr timing log off or missing, expected profile = true in session.toml' }
  Note "the new session, $Which" "$((Noren-Says 'noren-(monitors|kept|ask name=Admit) ' $said | ForEach-Object { Cut $_ 110 }) -join ' | '); $(State $names)"
}
function Cut([string]$Line, [int]$Most) { $l = $Line -replace '^\S+T(\S+) \d+ hypr ', '$1 '; $l.Substring(0, [math]::Min($l.Length, $Most)) }
function Put-Home { foreach ($n in $names) { $r = $home3[$n]; [Hand]::Put($tiles[$n].Handle, $r.X, $r.Y, $r.W, $r.H) } }
function Home { Set-Monitors $three; Pause 150 'as long as Windows took on lane1'; Put-Home }
# Nobody admits a window while the stand-in waits for its program, and Noren places nothing before all are admitted. It looks meanwhile, and says so.
function Home-Late {
  $held = New-Object Threading.EventWaitHandle $false, 'ManualReset', 'winmakase-test-held'; $go = New-Object Threading.EventWaitHandle $false, 'ManualReset', 'winmakase-test-go'; $file = "$Out\hold.txt"; $said = @(Noren-Says '.').Count
  $ask = [PowerShell]::Create().AddScript('param($Pipe, $Text) [Desk]::Request($Pipe, $Text)').AddArgument($hyprPipe).AddArgument("eval io.popen([[$($hold -replace '\\', '/') $($file -replace '\\', '/')]])"); $asked = $ask.BeginInvoke()
  try {
    $stands = $held.WaitOne(10000); Must 'set-up: the stand-in is held' $stands $(if ($stands) { 'by hold.exe' } elseif ($asked.IsCompleted) { "it said: $($ask.EndInvoke($asked))" } else { 'nobody came' })
    Set-Monitors $three; $ms = Until 8 { @(Noren-Says 'noren-monitors .*count=3 ' $said).Count }; Must 'set-up: Noren has looked at the three monitors with every window on the first' ($ms -ge 0) "after $ms ms; $(State-Of-Windows)"
    Put-Home; $all = Get-Date; $now = Rects; $off = @($names | Where-Object { $r = $home3[$_]; $w = $now[$_]; "$($w.X) $($w.Y) $($w.W) $($w.H)" -ne "$($r.X) $($r.Y) $($r.W) $($r.H)" }); Must 'set-up: every window is home' (-not $off) $(if ($off) { "not: $($off -join ' ')" } else { $names.Count })
  } finally { $null = $go.Set() }
  $ms = Until 5 { Test-Path $file }; $null = Until 10 { @(Noren-Says 'noren-ask name=Admit ' $said).Count -ge $names.Count }; $first = @(Noren-Says 'noren-(ask name=Admit|place|moved) ' $said | ForEach-Object { [datetime]($_ -split ' ')[0] } | Sort-Object)[0]
  Must 'set-up: they were home before the first of them was admitted or placed' ($ms -ge 0 -and $first -and $first -gt $all) "home at $($all.ToString('HH:mm:ss.fff')), the first at $(if ($first) { $first.ToString('HH:mm:ss.fff') } else { 'no time' }), the stand-in $(if ($ms -ge 0) { 'was let go' } else { 'was not let go by the test' })"
  $null = Until 5 { $asked.IsCompleted }; $ask.Dispose(); $held.Dispose(); $go.Dispose()
}
function Home-In-Steps([bool]$Seen) {
  $said = @(Noren-Says '.').Count; Set-Monitors $pair; if ($Seen) { $ms = Until 8 { @(Noren-Says 'noren-monitors .*count=2 ' $said).Count }; Must 'set-up: Noren has seen the wrong pair' ($ms -ge 0) "after $ms ms; $(State-Of-Windows)" }
  Set-Monitors $three; $i = 0; foreach ($n in $names) { $i++; $r = $home3[$n]; [Hand]::Put($tiles[$n].Handle, 640 + 12 * $i, 12 * $i, $r.W, [math]::Min($r.H, 900)) }; $all = Get-Date; $now = Rects
  $off = @($names | Where-Object { $now[$_].X -lt 640 -or $now[$_].X -ge 1280 }); Must 'set-up: every window is on the main monitor' (-not $off) $(if ($off) { "not: $($off -join ' '); $(State-Of-Windows)" } else { $names.Count })
  if (-not $Seen) { $null = Until 10 { @(Noren-Says 'noren-place ' $said).Count }; $first = @(Noren-Says 'noren-(place|moved) ' $said | ForEach-Object { [datetime]($_ -split ' ')[0] } | Sort-Object)[0]; Must 'set-up: they were there before Noren placed the first' ($first -and $first -gt $all) "there at $($all.ToString('HH:mm:ss.fff')), the first at $(if ($first) { $first.ToString('HH:mm:ss.fff') } else { 'no time' })" }
}
function State-Of-Windows { $now = Rects; @($names | ForEach-Object { "$_ at $($now[$_].X),$($now[$_].Y)" }) -join '; ' }
try {
  # His config says of the KVM's own screen that it is none. The file is there once the session has started.
  Lay-Out; Use-Screens $three; Start-It 'with three'; Prove-Screens 3; $lua = "$data\home\.config\hypr\monitors.lua"; Must 'set-up: the user has a file for monitors' (Test-Path $lua) $lua; [IO.File]::AppendAllText($lua, "`nhl.monitor({ output = `"desc:HDMI`", disabled = true })`n")
  $m = @(Hyprctl 'monitors' | ForEach-Object { $_ } | Sort-Object x); $spare = @(1..9 | ForEach-Object { $m[0].activeWorkspace.id + $_ } | Where-Object { $_ -notin @($m | ForEach-Object { $_.activeWorkspace.id }) })[0]; $on = @{ left = $m[0].activeWorkspace.id; left2 = $m[0].activeWorkspace.id; middle = $m[1].activeWorkspace.id; right = $m[2].activeWorkspace.id; hidden = $spare }; $colours = '00B48246', '00008CFF', '00578B2E'; $i = 0
  foreach ($n in $names) { $null = Open-Tile $n $colours[$i++ % 3]; $null = Until 10 { Client-Of $tiles[$n].Handle } }
  Require-Timing hypr "$data\home\.local\state"

  # The two cases with some monitors present without the window's own still only record the keyboard.
  $reclaim = 'all were away with the hidden workspace on the middle monitor'
  foreach ($which in 'all were away', 'all but the first were away', 'all were away and the windows came home late', 'all were away and came back in two steps', 'all were away and came back in two steps that Noren saw', $reclaim) {
    $one = $which -like 'all but*'; Arrange "before $which"
    if ($which -eq $reclaim) {
      # Windows restores the hidden tile to the middle. Omarchy moves its workspace
      # home to the left. Keep the original expected layout and keyboard checks.
      Hypr-Do "hl.dsp.workspace.move({ workspace = '$spare', monitor = '$($m[1].name)' })"
      $moved = Until 5 { @(Hyprctl 'workspaces' | ForEach-Object { $_ } | Where-Object { $_.id -eq $spare -and $_.monitor -eq $m[1].name }).Count }
      $there = At-Rest-State $names; $home3 = Rects
      Must 'set-up: the hidden workspace is away from home and the middle window still has the keyboard' ($moved -ge 0 -and $home3.hidden.X -ge 640 -and $home3.hidden.X -lt 1280 -and (Shows) -eq $shown -and (Keys-On) -eq 'middle') $there
    }
    Away $which $(if ($one) { , $three[0] } else { $kvm }); $marks = Marks; $said = @(Noren-Says '.').Count; if ($which -like '*late') { Home-Late } elseif ($which -like '*steps*') { Home-In-Steps ($which -like '*saw') } else { Home }
    $ms = Until 20 { @(Bars).Count -eq 3 -and (State $names) -eq $was }; $now = At-Rest-State $names; Shot "back, $which"; Check "every window is on its monitor, its workspace and its place after $which" ($now -eq $was) "after $ms ms: $now, and it was $was"
    Check "each monitor shows the workspace that it showed after $which" ((Shows) -eq $shown) "$(Shows), and it was $shown"; if (-not $one -and $which -notlike '*saw') { Check "the same window has the keyboard after $which" ((Keys-On) -eq 'middle') (Keys-On) } else { Note "who has the keyboard after $which" (Keys-On) }; Check "and each monitor has its bar after $which" (@(Bars).Count -eq 3) @(Bars).Count
    Note "what Noren knew of their homes after $which" ((Noren-Says 'noren-(homes|monitors) ' $said | ForEach-Object { Cut $_ 170 }) -join ' | ')
    Note "placed on the way back after $which, the test itself once each" ((Moved $marks) -join ' | ')
    if ($which -eq $reclaim) {
      $owner = @(Hyprctl 'workspaces' | ForEach-Object { $_ } | Where-Object { $_.id -eq $spare })[0]
      Check 'Omarchy brought the hidden workspace home to the left' ($owner.monitor -eq $m[0].name) "$($owner.monitor), expected $($m[0].name)"
    }
  }
} finally {
  $null = Say-To 'stop' # which gives back what a session changes in Windows: the next scenario begins there, and light programs stayed dark (session-1226-011454)
  foreach ($n in @($tiles.Keys)) { Close-Tile $n }; Copy-Item "$data\home\.local\state\winmakase\logs" "$Out\profile" -Recurse -ErrorAction SilentlyContinue; Remove-Item C:\screens\screens.txt -Force -ErrorAction SilentlyContinue; Clean-Up
}
