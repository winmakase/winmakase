<#
.SYNOPSIS
Real keys and a real click on the desktop of a real PC, where the kit is installed and running. In a kit's gate it is the line "rig: keys from lane1-desk".
.DESCRIPTION
Whoever looks after that PC starts it there, in Windows PowerShell on that desktop, without an administrator's rights, when nobody sits at it.
It opens one window of its own, takes it to an empty workspace, clicks on it once and types into it, goes ten times between two empty workspaces, opens Omarchy's menu and the apps and closes them
again with Escape, picks nothing in them, closes its window and goes back to the workspace that was shown.
Before every key it looks: the window in front has to be its own or our shell's menu, and our window manager has to answer, or the Windows key would do what Windows does with it. The first real key,
click or movement of the mouse ends it, and that is NO RESULT and no red. Of somebody's own windows it keeps nothing: no title, no picture, not even their number.
.EXAMPLE
powershell.exe -ExecutionPolicy Bypass -File tests/real/keys.ps1 -Zip <the kit> -Out <LAB>/out/real/<the first 16 of its SHA-256>/keys/1225-0830 -Place lane1-desk -By 'the laptop tab'
#>
param([Parameter(Mandatory)][string]$Zip, [Parameter(Mandatory)][string]$Out, [Parameter(Mandatory)][string]$Place, [Parameter(Mandatory)][string]$By,
  [string]$Data = "$env:LOCALAPPDATA\Winmakase", [string]$Signature = 'winmakase') # where the session keeps its things. Another place only to try this in a Sandbox
$ErrorActionPreference = 'Stop'; . "$PSScriptRoot/result.ps1"; if (Test-Path "$Out/result.json") { throw "$Out has a result already: every run gets a new folder" }
$began = [Diagnostics.Stopwatch]::StartNew(); $checks = New-Object Collections.ArrayList; $none = ''; $at = 0; $was = 0; $own = $false
Add-Type -Path $(if (Test-Path "$PSScriptRoot/Desk.cs") { "$PSScriptRoot/Desk.cs" } else { "$PSScriptRoot/../sandbox/guest/Desk.cs" })
Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing -Path "$PSScriptRoot/Somebody.cs", "$PSScriptRoot/Mine.cs"
function Check([string]$Name, $Pass, $Value = '') { [void]$checks.Add([ordered]@{ name = $Name; pass = [bool]$Pass; value = "$Value" }); "$(if ($Pass) { 'PASS' } else { 'FAIL' }) $($Name): $Value" | Out-Host }
function Untouched { if ([Somebody]::Did) { throw "STOPPED: somebody $([Somebody]::Did)" }; if ([Desk]::InputDesktop() -ne 'Default') { throw 'STOPPED: the PC is locked or has no screen' } }
function Until([double]$Seconds, [scriptblock]$Do) { $w = [Diagnostics.Stopwatch]::StartNew(); while ($w.Elapsed.TotalSeconds -lt $Seconds) { if (& $Do) { return [int]$w.ElapsedMilliseconds }; Untouched; Start-Sleep -Milliseconds 5 }; -1 }
function Shown { try { [int]([Desk]::Request($pipe, 'j/activeworkspace') | ConvertFrom-Json).id } catch { 0 } }
# Whose the window in front is. Of somebody else's nothing is said but that it is not ours.
function In-Front { $w = [Desk]::Describe([Desk]::GetForegroundWindow()); if ($w.Process -eq $PID) { 'mine' } elseif ($w.Process -in $shell -and $w.H -gt 60) { 'the menu' } elseif ($w.Process -in $shell -or $w.Process -eq $p[0].Id -or $w.Class -in 'Progman', 'WorkerW', 'Shell_TrayWnd', '') { 'nobody' } else { 'another' } }
function Key-Of([int]$Space) { 0x30 + $Space % 10 }
# On an empty workspace nobody's window is in front, and there only the way back is pressed.
function Press([int[]]$Codes, [scriptblock]$Then, [string[]]$Fine = @('mine', 'the menu')) {
  Untouched; $f = In-Front; if ($f -notin $Fine) { throw "STOPPED: $(if ($f -eq 'another') { 'a window that is not ours' } else { 'nothing' }) was in front, so nothing was pressed" }; if ((Shown) -lt 1) { throw 'STOPPED: our window manager did not answer, so nothing was pressed' }
  [Desk]::Chord($Codes); Until 5 $Then
}
function Click-Mine([int]$X, [int]$Y) {
  $moved = [Desk]::SetCursorPos($X, $Y); Start-Sleep -Milliseconds 400; Untouched
  # Windows clicks at the cursor, which can have left the point we asked about.
  $point = [System.Windows.Forms.Cursor]::Position
  $where = "requested $X,$Y, cursor $($point.X),$($point.Y)"
  if (-not $moved -or $point.X -ne $X -or $point.Y -ne $Y) { throw "STOPPED: $where, nothing clicked" }
  $w = [Desk]::At($point.X, $point.Y)
  if ($w.Process -eq $PID -and $w.Handle -eq [Mine]::Handle) {
    [Desk]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [Desk]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
    "its own window ($where)"
  } elseif ($w.Process -in $shell) { "our shell, so nothing was clicked ($where)" }
  else { "another, so nothing was clicked ($where)" }
}
function Menu([string]$Name, [int[]]$Codes) {
  $ms = Press $Codes { (In-Front) -eq 'the menu' }; Check "$Name opens by its keys" ($ms -ge 0) "$ms ms"; if ($ms -lt 0) { return }; Start-Sleep -Milliseconds 500
  $ms = Press 0x1B { (In-Front) -eq 'mine' }; Check "Escape closes $Name, and the window before is in front again" ($ms -ge 0) "$ms ms"
}
$shiftKey = 0xA0; $alt = 0xA4; $space = 0x20
try {
  # ---- The ground ----
  Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem; $z = [IO.Compression.ZipFile]::OpenRead((Resolve-Path $Zip).Path)
  try { $e = @($z.Entries | Where-Object { $_.FullName.Replace('\', '/') -match '(^|/)hypr/winmakase-hypr\.exe$' })[0]; $sum = if ($e) { $s = $e.Open(); $h = [Security.Cryptography.SHA256]::Create(); try { [BitConverter]::ToString($h.ComputeHash($s)).Replace('-', '') } finally { $s.Dispose(); $h.Dispose() } } } finally { $z.Dispose() }
  $p = @(Get-Process winmakase-hypr -ErrorAction SilentlyContinue); $runs = if ($p.Count -eq 1 -and ($exe = [Desk]::PathOf($p[0].Id))) { (Get-FileHash $exe).Hash }
  if (-not $sum) { throw 'STOPPED: there is no hypr/winmakase-hypr.exe in this zip' }; if ($runs -ne $sum) { throw "STOPPED: the winmakase-hypr.exe that runs on $Place is not this zip's: $(if ($runs) { $runs } else { 'none' }) there, $sum here" }
  $pipe = '\\.\pipe' + $Data.Substring(2) + "\run\hypr\$Signature\.socket.sock"; $shell = @(Get-Process quickshell -ErrorAction SilentlyContinue | ForEach-Object Id); if (-not $shell) { throw 'STOPPED: the bar and menu do not run' }
  # With no monitor there, as when a KVM has them at another PC, the shell hides its bar and menu on purpose and no key brings them. That was three reds that said nothing (lane1, 27 December, 15:18).
  $screens = $null; $current = $false
  Get-ChildItem "$Data\home\.local\state\winmakase\logs\shell-*.log" -ErrorAction SilentlyContinue | Sort-Object CreationTime | Get-Content | ForEach-Object {
    if ($_ -match ' shell start .* pid=(\d+)\b') { $current = $shell -contains [int]$Matches[1]; $screens = $null }
    elseif ($current -and $_ -match ' shell screens ') { $screens = $_ }
  }
  if (-not $screens) { Check 'the running shell recorded its screens' $false 'timing log off or missing. Set profile = true in session.toml and restart Winmakase.'; throw 'it ends here' }
  if ($screens -match ' away=1\b') { throw "STOPPED: the monitors are away, by the shell's own log: $screens" }
  $super = 0x5B # the Windows key, and no other
  # Each monitor has ten workspaces of its own, as in Omarchy (monitor-workspaces.lua). Super+9 on the one that has 21 to 30 goes to 29, so all is counted from the ten that is shown.
  $was = Shown; $ten = 10 * [int][math]::Floor(($was - 1) / 10)
  $used = @([Desk]::Request($pipe, 'j/workspaces') | ConvertFrom-Json | ForEach-Object { $_ } | ForEach-Object { [int]$_.id }); $free = @(9..1 | ForEach-Object { $ten + $_ } | Where-Object { $_ -notin $used -and $_ -ne $was })
  if ($was -lt 1 -or $free.Count -lt 2) { throw 'STOPPED: there are no two empty workspaces on this monitor' }; $a, $b = $free[0, 1]
  if (-not [Somebody]::Watch()) { throw "STOPPED: it can't see whether somebody touches the PC" }; Start-Sleep 2; Untouched
  "shown is workspace $was; $a and $b are empty and used for this" | Out-Host; $caps = [Desk]::Light(0x14)

  # ---- The keys ----
  [Mine]::Open(); $own = $true; $at = $was; $ms = Until 5 { (In-Front) -eq 'mine' }; $how = 'by itself'
  if ($ms -lt 0) { $w = [Desk]::Describe([IntPtr][Mine]::Handle); $how = "after a click, on $(Click-Mine ($w.X + $w.W / 2) ($w.Y + $w.H / 2))"; $ms = Until 3 { (In-Front) -eq 'mine' } }
  Check 'its own window opens and is in front' ($ms -ge 0) "$how, $ms ms"
  $ms = Press $super, $shiftKey, (Key-Of $a) { (Shown) -eq $a -and (In-Front) -eq 'mine' }; $at = Shown; Check 'Super+Shift and a number takes the window along to an empty workspace' ($ms -ge 0) "$ms ms"; if ($ms -lt 0) { throw 'it ends here' }
  # Our dock's window lies over the lower part of the screen, also where it shows nothing. A click there belongs to the window beneath.
  Start-Sleep -Milliseconds 700; $w = [Desk]::Describe([IntPtr][Mine]::Handle); $n = [Mine]::Clicks; $on = Click-Mine ($w.X + 40) ($w.Y + $w.H - 60); $null = Until 2 { [Mine]::Clicks -gt $n }
  Check 'a click in the lower part of its window arrives there' ([Mine]::Clicks -eq $n + 1) "$([Mine]::Clicks - $n) click(s). Its window is $($w.W)x$($w.H) at $($w.X),$($w.Y); under the pointer: $on"
  $times = @(foreach ($i in 1..5) { Press $super, (Key-Of $b) { (Shown) -eq $b }; $at = Shown; Press $super, (Key-Of $a) { (Shown) -eq $a -and (In-Front) -eq 'mine' } 'nobody', 'mine'; $at = Shown })
  $good = @($times | Where-Object { $_ -ge 0 }); Check 'Super and a number, ten times between two empty workspaces' ($good.Count -eq 10) "$($good.Count) of $($times.Count) came: $($times -join ' ') ms"
  Untouched; if ((In-Front) -ne 'mine') { throw 'STOPPED: its window is not in front, so nothing was typed' }; [Desk]::Type('Winmakase 2'); $ms = Until 3 { [Mine]::Text() -ceq 'Winmakase 2' }; Check 'what is typed arrives, capitals and all' ($ms -ge 0) "$ms ms, '$([Mine]::Text())'"
  Menu 'the menu' ($super, $space); Menu 'the list of apps' ($super, $alt, $space)
  $again = @(foreach ($i in 1..3) { Press $super, $alt, $space { (In-Front) -eq 'the menu' }; Start-Sleep -Milliseconds 300; Press 0x1B { (In-Front) -eq 'mine' }; Start-Sleep -Milliseconds 300 }); Check 'the list of apps opens again and closes, three times' (@($again | Where-Object { $_ -ge 0 }).Count -eq 6) "opened and closed, by turns: $($again -join ' ') ms"
  $ms = Press $super, (Key-Of $was) { (Shown) -eq $was }; $at = Shown; Check 'the workspace that was shown is shown again' ($ms -ge 0) "$ms ms"
  # Also 0x97 and 0x98, which the window manager presses and no keyboard has: until 25 December they were left out here by name, and stayed down in every kit from the first chord on.
  $null = Until 2 { -not @([Desk]::Held()).Count }; $held = @([Desk]::Held() | ForEach-Object { '0x{0:X2}' -f $_ }); Check 'no key stays down, and Caps Lock is as it was' (-not $held -and [Desk]::Light(0x14) -eq $caps) "held: $($held -join ' '); Caps Lock $([Desk]::Light(0x14)), was $caps"
} catch {
  if ("$_" -match '^STOPPED') { $none = "$_$(if ($at -and $at -ne $was) { ". The workspace that was shown is $was, and $at is shown now" })" } elseif ("$_" -ne 'it ends here') { $none = "the script itself stopped: $_, line $($_.InvocationInfo.ScriptLineNumber)" }
  # After a red key the window manager is asked for what was shown, as a key can't be trusted with it.
  elseif ($was -gt 0 -and -not [Somebody]::Did) { $null = [Desk]::Request($pipe, "dispatch hl.dsp.focus({ workspace = $was })") }
} finally { if ($own) { try { [Mine]::Close() } catch { } } }
$code = Write-Real $Out $Zip $Place $checks '' $none ([int]$began.Elapsed.TotalSeconds) $PSCommandPath $By; "$(@('green', 'RED', '', "NOT A RESULT: $none")[$code]), $Out"; exit $code
