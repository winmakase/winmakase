# The line around a real terminal, as somebody sees it who goes to and fro between it and another window. Windows Terminal writes a colour of its own each time it
# comes to the front or goes from it, a moment after Windows has told everybody, and so after ours. What counts is what is on the screen half a second later: that
# is long after both, and nobody waits for it but this script.
. C:\t\tiler\behind.ps1
. C:\t\hypr\tools.ps1; . $asNoren
. C:\t\tiler\apps.ps1
if (!(Test-Path C:\box\winmakase-test-machine.txt)) { throw 'NOT A RESULT: guest only' }
foreach ($binary in $hypr, (Get-Command hyprctl.exe).Source, 'C:\t\cmds\winmakase-omarchy.exe') {
  Note (Split-Path $binary -Leaf) (Get-FileHash $binary).Hash
}
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Edge {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int Left, Top, Right, Bottom; }
  [DllImport("dwmapi")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out R v, int n);
  public static R Frame(long h) { R r; DwmGetWindowAttribute(new IntPtr(h), 9, out r, 16); return r; }
  // 1 is square and 2 is round.
  [DllImport("dwmapi")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int n); [DllImport("dwmapi")] static extern int DwmSetWindowAttribute(IntPtr h, int a, ref int v, int n);
  public static int Corners(long h) { int v; return DwmGetWindowAttribute(new IntPtr(h), 33, out v, 4) == 0 ? v : -1; }
  public static void Round(long h) { int v = 2; DwmSetWindowAttribute(new IntPtr(h), 33, ref v, 4); }
  [DllImport("user32")] static extern bool GetLayeredWindowAttributes(IntPtr h, out uint key, out byte alpha, out uint flags);
  public static int Alpha(long h) {
    uint k, flags; byte a;
    return GetLayeredWindowAttributes(new IntPtr(h), out k, out a, out flags) && (flags & 2) != 0 ? a : 255;
  }
}
'@
# On the top edge, half way along. At a side the shadow of the window in front lies over the edge of the one beside it.
function Line([long]$Handle) { $f = [Edge]::Frame($Handle); $p = [Desk]::Pixel([int](($f.Left + $f.Right) / 2), $f.Top); '{0:x2}{1:x2}{2:x2}' -f $p[0], $p[1], $p[2] }
# The first colour of an option, without how solid it is.
function Wanted([string]$Which) { $o = Hyprctl "getoption general:col.$($Which)_border"; $all = "$($o.gradient)"; if ($all -notmatch '(?:[0-9a-fA-F]{2})?([0-9a-fA-F]{6})\b') { throw "NOT A RESULT: no colour in '$all'" }; $Matches[1].ToLower() }
function Focus-Word([long]$Handle) { 'hl.dsp.focus({ window = "address:0x' + $Handle.ToString('x') + '" })' }
function Front { [Desk]::GetForegroundWindow().ToInt64() }
# This test measures the native DWM line, which shares Terminal's opacity.
# noren-hypr-frame checks the independent gradient under the default setting.
$env:WINMAKASE_HOME = 'C:\t\run\native-line'
New-Item -ItemType Directory -Force $env:WINMAKASE_HOME | Out-Null
'[windows]', 'frame = false' | Set-Content "$env:WINMAKASE_HOME\config.toml" -Encoding ASCII
Plain-Wallpaper 'Black'; [Desk]::SetCursorPos((Width) - 2, (Height) - 2) | Out-Null
$app = Open-App 'left' 'at=100,100,700,500 colour=303030'; $env:WINMAKASE_PROFILE = '1'; Start-Hypr
if (-not (Get-Command wt.exe -ErrorAction SilentlyContinue)) { throw 'NOT A RESULT: there is no Windows Terminal here' }
Start-Process wt.exe -ArgumentList '-w', 'new', 'cmd', '/k', 'title terminal'
$there = Until 30 { $script:terminal = @(Hyprctl clients | ForEach-Object { $_ } | Where-Object { $_.class -eq 'WindowsTerminal' })[0]; $terminal }
if ($there -lt 0) { throw "NOT A RESULT: no window of Windows Terminal within 30 s, but $(@(Hyprctl clients | ForEach-Object { $_.class }) -join ', ')" }
$handles = @{ terminal = [Convert]::ToInt64($terminal.address, 16); left = $app.Handle }; Start-Sleep 2
$active = Wanted 'active'; $inactive = Wanted 'inactive'; Note 'the theme' "active $active, inactive $inactive"; if ($active -eq $inactive) { throw 'NOT A RESULT: the theme has one colour for both' }
Must 'native line has no composition surfaces visible' (@([Desk]::Visible() | Where-Object Class -eq 'noren-rings').Count -eq 0)
# Goes there and writes down each colour that its line has in half a second, and when, and then what both have.
function Go([string]$To, [string]$From) {
  $h = $handles[$To]; Hypr-Do (Focus-Word $h); $came = Until 3 { (Front) -eq $h }; if ($came -lt 0) { throw "NOT A RESULT: '$To' did not come to the front" }
  $w = [Diagnostics.Stopwatch]::StartNew(); $seen = @(); $last = ''; while ($w.ElapsedMilliseconds -lt 500) { $now = Line $h; if ($now -ne $last) { $seen += "$now at $($w.ElapsedMilliseconds)"; $last = $now }; Start-Sleep -Milliseconds 5 }
  [pscustomobject]@{ To = $To; Own = Line $h; Other = Line $handles[$From]; Seen = $seen -join ', ' }
}
Go 'left' 'terminal' | Out-Null
# How long the stand-in, and Noren in it, works in ten seconds: with nothing happening, with one change of the front at their beginning, and in the ten after. The line is written once more and
# that is all, so whoever goes on looking for work shows here.
function Spent { @(Get-Process winmakase-hypr)[0].TotalProcessorTime.TotalMilliseconds }
function Ten([scriptblock]$First) { $was = Spent; & $First | Out-Null; Start-Sleep 10; [int]((Spent) - $was) }
Start-Sleep 2; $still = Ten { }; $turn = Ten { Hypr-Do (Focus-Word $handles.terminal) }; $after = Ten { }
Check 'after a change of the front nobody goes on working' ((Front) -eq $handles.terminal -and $turn -lt 500 -and $after -lt 500) "$still ms of a processor in ten still seconds, $turn ms in ten with one change, $after ms in the ten after"
# The default Terminal now blends its entire window, including the DWM border.
# Check the exact alpha in both states. Each rendered channel of the theme colour
# must be possible over a background in 0..255. Then keep the exact pixel test
# for all 21 focus changes by making just this terminal opaque.
foreach ($to in 'terminal', 'left') {
  $on = $to -eq 'terminal'
  $other = if ($on) { 'left' } else { 'terminal' }
  $null = Go $to $other
  $t = $handles.terminal
  $wanted = if ($on) { $active } else { $inactive }
  $alpha = if ($on) { 251 } else { 245 }
  $drawn = Line $t; $a = [Edge]::Alpha($t)
  $fits = $true
  foreach ($i in 0,2,4) {
    $part = [Convert]::ToInt32($wanted.Substring($i, 2), 16) * $alpha / 255
    $seen = [Convert]::ToInt32($drawn.Substring($i, 2), 16)
    if ($seen -lt [Math]::Floor($part) -or $seen -gt [Math]::Ceiling($part + 255 - $alpha)) { $fits = $false }
  }
  Check "default terminal border with $to in front" ($a -eq $alpha -and $fits) "theme $wanted, alpha $a, screen $drawn"
}
Hypr-Do "hl.dsp.window.set_prop({ window = 'address:$($terminal.address)', prop = 'opaque', value = 'true' })"
Must 'the terminal is solid for the exact pixel comparison' ((Until 5 { [Edge]::Alpha($handles.terminal) -eq 255 }) -ge 0)
$times = 10; Go 'left' 'terminal' | Out-Null
$all = @(foreach ($i in 1..$times) { Go 'terminal' 'left'; Go 'left' 'terminal' }); Shot 'left in front'; $all += Go 'terminal' 'left'; Shot 'terminal in front'
$all | ForEach-Object { "to $($_.To): $($_.Own), the other one $($_.Other); $($_.Seen)" } | Set-Content "$Out\lines.txt"
foreach ($to in 'terminal', 'left') {
  $turns = @($all | Where-Object { $_.To -eq $to }); $own = @($turns | Where-Object { $_.Own -eq $active }).Count; $other = @($turns | Where-Object { $_.Other -eq $inactive }).Count
  $what = if ($to -eq 'terminal') { 'going to the terminal its line has the active colour each time, and the other window the other' } else { 'going from the terminal its line has the inactive colour each time, and the other window the active one' }
  Check $what ($own -eq $turns.Count -and $other -eq $turns.Count) "$own and $other of $($turns.Count); the last: $($turns[-1].Seen)"
}

# ChatGPT's window rounds its corners after ours are square (somebody's own desk, 26 December), and once was all that we said so.
$square = [Edge]::Corners($handles.left); [Edge]::Round($handles.left); $round = [Edge]::Corners($handles.left); Go 'left' 'terminal' | Out-Null; $then = [Edge]::Corners($handles.left)
Check 'a window that has rounded its corners itself has them square again when somebody goes there' ($square -eq 1 -and $round -eq 2 -and $then -eq 1) "$square, by itself $round, then $then"

# Super+W on a terminal with two tabs: it asks in its own window whether to close them all. What is typed right behind it is for that question and not for the window
# beside it, which had the keyboard at once (somebody's own desk, 26 December), and its answer is heard. Only then the other one has the keyboard.
Open-Demo 'beside' 'SteelBlue'; $beside = (Place 'beside').Handle; $t = $handles.terminal
Hypr-Do (Focus-Word $t); Until 3 { (Front) -eq $t } | Out-Null
Start-Process wt.exe -ArgumentList '-w', '0', 'nt', 'cmd', '/k', 'title second'; $ms = Until 15 { [Desk]::Describe([IntPtr]$t).Title -match 'second' }; Must 'set-up: the terminal has a second tab' ($ms -ge 0) "'$([Desk]::Describe([IntPtr]$t).Title)' after $ms ms"
Start-Sleep 1; foreach ($to in $beside, $t) { Hypr-Do (Focus-Word $to); $ms = Until 3 { (Front) -eq $to }; if ($ms -lt 0) { throw "NOT A RESULT: $(Active) is in front and not $to" } }
Press 'Super+W'; foreach ($k in 'A', 'B', 'C') { Press $k }; Start-Sleep 1; Shot 'question'
$there = [bool](Client 'beside') -and @(Hyprctl clients | ForEach-Object { $_ } | Where-Object { $_.class -eq 'WindowsTerminal' }).Count -eq 1; $went = Typed-In $beside
Check 'a terminal that asks before it closes keeps the keyboard, and what is typed at once goes nowhere else' ($there -and (Front) -eq $t -and $went -eq '') "$(Active) is in front; the window beside it has '$went'"
Press 'Enter'; $ms = Until 5 { @(Hyprctl clients | ForEach-Object { $_ } | Where-Object { $_.class -eq 'WindowsTerminal' }).Count -eq 0 }; $then = Until 3 { (Front) -eq $beside }; Press 'X'; $now = Typed-In $beside
Check 'it hears its answer, and then the window beside it has the keyboard' ($ms -ge 0 -and $then -ge 0 -and $now -eq "$($went)x") "closed after $ms ms, in front after $then ms more, typed there: '$now'"
