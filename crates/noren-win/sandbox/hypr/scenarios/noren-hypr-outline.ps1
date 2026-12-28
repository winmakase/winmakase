# The line around a window, as Omarchy's theme has it and as Windows draws it: a pixel on the edge of a window, for the one in front and for the
# others, before and after a switch and a change of theme, and once Noren has ended in each way it can. Its corners are only noted: Windows rounds
# none in the Sandbox, whoever asks for it.
. C:\t\tiler\behind.ps1
. C:\t\hypr\tools.ps1; . $asNoren
. C:\t\tiler\apps.ps1
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Edge {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int Left, Top, Right, Bottom; }
  [DllImport("dwmapi")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out R v, int n);
  [DllImport("dwmapi")] static extern int DwmSetWindowAttribute(IntPtr h, int a, ref uint v, int n);
  public static R Frame(long h) { R r; DwmGetWindowAttribute(new IntPtr(h), 9, out r, 16); return r; }
  // What Windows gives a window of its own accord, for the line and for the corners.
  public static void Own(long h) { uint line = 0xFFFFFFFF, corners = 0; DwmSetWindowAttribute(new IntPtr(h), 34, ref line, 4); DwmSetWindowAttribute(new IntPtr(h), 33, ref corners, 4); }
}
'@
function Hex($Pixel) { '{0:x2}{1:x2}{2:x2}' -f $Pixel[0], $Pixel[1], $Pixel[2] }
# Three pixels across the top edge, half way along, from outside to inside, and the one in the very corner. Not at a side: the window in front throws its
# shadow over the edge of the one beside it, and that makes the line there a tenth darker.
function Across($App) { $f = [Edge]::Frame($App.Handle); $x = [int](($f.Left + $f.Right) / 2); @(-1..1 | ForEach-Object { Hex ([Desk]::Pixel($x, $f.Top + $_)) }) }
function Corner($App) { $f = [Edge]::Frame($App.Handle); Hex ([Desk]::Pixel($f.Left, $f.Top)) }
function Line($App) { (Across $App)[1] }
# The first colour of an option, as the stand-in has it from the theme.
function Wanted([string]$Which) { $o = Hyprctl "getoption general:col.$($Which)_border"; $all = "$($o.str)$($o.custom)"; if ($all -notmatch '([0-9a-fA-F]{6})') { throw "NOT A RESULT: no colour in '$all'" }; $Matches[1].ToLower() }
function Lines { ($apps | ForEach-Object { "$($_.Name) $(Line $_)" }) -join ', ' }
# This one has the active colour and that one the other, each exactly.
function Lit($Front, $Other) { (Line $Front) -eq $script:active -and (Line $Other) -eq $script:inactive }
function Colours { $script:active = Wanted 'active'; $script:inactive = Wanted 'inactive'; "active $active, inactive $inactive" }
function To([int]$Number) { Hypr-Do "hl.dsp.focus({ workspace = $Number })"; Until 5 { (Workspace) -eq $Number } | Out-Null }
function Front-Is($App) { [Desk]::GetForegroundWindow().ToInt64() -eq $App.Handle }

Plain-Wallpaper 'Black'; [Desk]::SetCursorPos((Width) - 2, (Height) - 2) | Out-Null
$apps = @(Open-App 'left' 'at=100,100,700,500 colour=303030'; Open-App 'right' 'at=900,100,700,500 colour=303030'); $left, $right = $apps
Start-Hypr; Until 10 { @(Hyprctl clients | ForEach-Object { $_ }).Count -eq 2 } | Out-Null; Start-Sleep 1; Note 'the theme' (Colours)
if ($active -eq $inactive) { throw 'NOT A RESULT: the theme has one colour for both' }
function Focus-On($App) { Hypr-Do "hl.dsp.focus({ window = 'title:^noren-try $($App.Name)$' })"; Until 5 { Front-Is $App } | Out-Null }
Focus-On $right; $ms = Until 3 { Lit $right $left }; Shot 'right'; Check 'the window in front has the active colour, and the other one the other' ($ms -ge 0) "$(Lines); across the edge of the one in front: $((Across $right) -join ' ')"
Focus-On $left; $ms = Until 3 { Lit $left $right }; Check 'and they change with the focus' ($ms -ge 0) "$(Lines), $ms ms after it"
Note 'in the very corner of each' (($apps | ForEach-Object { Corner $_ }) -join ' ')

# ---- Another workspace and back ----
To 2; $far = Open-App 'far' 'at=300,200,700,500 colour=303030'; Until 5 { Front-Is $far } | Out-Null; $ms = Until 3 { (Line $far) -eq $active }; Check 'a new window on another workspace has it' ($ms -ge 0) "$(Line $far) after $ms ms"
To 1; $ms = Until 3 { Lit $left $right }; Check 'and so has the one that was in front here, when we come back' ($ms -ge 0) "$(Lines), $ms ms after it"
To 9; To 1; $ms = Until 3 { Lit $left $right }; Check 'also from an empty one' ($ms -ge 0) (Lines)

# ---- A window without a frame, and one that floats ----
$bare = Open-App 'bare' 'at=500,300,400,300 colour=303030 bare'; Until 5 { Front-Is $bare } | Out-Null; Start-Sleep 1; Note 'a window without a frame, in front' "across its top edge: $((Across $bare) -join ' '), in its corner $(Corner $bare); it is $(if ((Client 'noren-try bare').floating) { 'floating' } else { 'tiled' })"; Shot 'bare'; Close-Apps @($bare); Start-Sleep 1
Focus-On $right; Hypr-Do 'hl.dsp.window.float({ action = "toggle" })'; Start-Sleep 1; Check 'one that floats has the colour' ((Line $right) -eq $active) "$(Line $right), in the corner $(Corner $right)"; Shot 'floating'; Hypr-Do 'hl.dsp.window.float({ action = "toggle" })'; Start-Sleep 1

# ---- What the user changes ----
# The first one finds a home that never had a theme, so its file is new to the stand-in.
foreach ($theme in 'tokyo-night', 'nord') { $old = $active; & C:\t\cmds\omarchy-theme-set.exe $theme | Out-Null; $ms = Until 20 { (Colours) -and $active -ne $old }; $then = Until 5 { Lit $right $left }; Check "the theme $theme changes them on the windows that are open" ($ms -ge 0 -and $then -ge 0) "was $old; $(Colours), $ms ms after it; $(Lines)"; Shot $theme }
foreach ($corners in 'rounded', 'sharp') { Hypr-Do "hl.dsp.exec_cmd('omarchy-hyprland-corners $corners')"; Start-Sleep 4; Colours | Out-Null; Check "with $corners corners the line is as it was" (Lit $right $left) (Lines); Note "$corners corners, in the very corner of each" (($apps | ForEach-Object { Corner $_ }) -join ' '); Shot $corners }

# ---- The ways out ----
# Whether Windows draws each edge as it does of its own accord: nothing changes when we ask for just that.
function Own-Again { Start-Sleep 1; $before = @($apps | ForEach-Object { Line $_; Corner $_ }) -join ' '; foreach ($a in $apps) { [Edge]::Own($a.Handle) }; Start-Sleep 1; $after = @($apps | ForEach-Object { Line $_; Corner $_ }) -join ' '; [pscustomobject]@{ Ok = $before -eq $after -and $before -notmatch "$active|$inactive"; Text = "line and corner of each: $before; when asked for: $after" } }
function Again { Start-Hypr | Out-Null; Until 10 { @(Hyprctl clients | ForEach-Object { $_ }).Count -eq 3 } | Out-Null; Focus-On $right; Colours | Out-Null; Until 5 { Lit $right $left } }
Hypr-Do 'hl.dsp.exit()'; Until 8 { -not (Get-Process winmakase-hypr -ErrorAction SilentlyContinue) } | Out-Null; $o = Own-Again; Shot 'stopped'; Check 'when it is stopped the edges are Windows'' own again' $o.Ok $o.Text
$ms = Again; Check 'and started again it has them as before' ($ms -ge 0) (Lines)
[Hyp]::Key(0xA2, $true); [Hyp]::Key(0x20, $true); [Hyp]::Key(0x1B, $true); [Hyp]::Key(0x1B, $false); [Hyp]::Key(0x20, $false); [Hyp]::Key(0xA2, $false); Until 8 { -not (Get-Process winmakase-hypr -ErrorAction SilentlyContinue) } | Out-Null
$o = Own-Again; Check 'and so are they after the panic chord' $o.Ok $o.Text
function Kill-It { $id = (Get-Process winmakase-hypr).Id; Stop-Process -Id $id -Force; Until 5 { -not (Get-Process -Id $id -ErrorAction SilentlyContinue) } | Out-Null; "process $id was meant to end" }
$ms = Again; $said = Kill-It; Start-Sleep 1; Note 'killed outright it leaves them' "$said; $(Lines)"
$ms = Again; Check 'and the next one sets them as they are to be' ($ms -ge 0) (Lines)
$said = Kill-It; $told = (& $hypr --give-back 2>&1 | Out-String).Trim() -replace '\s*\r?\n\s*', ' / '; $o = Own-Again; Check '--give-back puts them back after a kill' $o.Ok "$said; it says: $told; $($o.Text)"
Close-Apps ($apps + $far)
