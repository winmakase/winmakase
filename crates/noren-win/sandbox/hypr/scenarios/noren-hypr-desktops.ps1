# Windows' own desktops, left by accident: Win+Ctrl+D makes another one and goes there, Win+Ctrl+Left goes back. Windows hides every window that stays behind.
# Noren does not tile there. But there and back again nothing may be lost or changed: every window is still known, none is asked for anything, and what Noren
# has left on it says the same. And Super+W there closes the window that he sees there, and none of those he does not. In noren-hypr-desktops-1224-165008 all
# five were forgotten on the way, and back again they came in as new ones, one after another, on the workspace that was shown.
# What tells it is how Windows hides them. noren-probe-cloak has that for Windows alone, with the empty frame that a closed Store app leaves, hidden the same
# way: Noren never knew that one, so what is hidden and unknown has to stay unknown.
. C:\t\tiler\behind.ps1
. C:\t\hypr\tools.ps1; . $asNoren
. C:\t\tiler\apps.ps1
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Away {
  [DllImport("dwmapi")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int n); [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr GetPropW(IntPtr h, string s);
  // 0 when Windows shows it, 2 when the shell hides it, as on a desktop the user has left.
  public static int How(long h) { int v; DwmGetWindowAttribute((IntPtr)h, 14, out v, 4); return v; }
  public static long Left(long h) { return GetPropW((IntPtr)h, "noren-place").ToInt64(); }
}
'@
$env:WINMAKASE_PROFILE = '1'; $env:WINMAKASE_HYPR_TRACE = ''
function Known { @(Hyprctl clients | ForEach-Object { $_ }).Count }
function Ways { ($apps | ForEach-Object { [Away]::How($_.Handle) }) -join ' ' }
function Bits { ($apps | ForEach-Object { '{0:x}' -f [Away]::Left($_.Handle) }) -join ' ' }
function Desktops { $v = Get-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\VirtualDesktops -ErrorAction SilentlyContinue; if ($v.VirtualDesktopIDs) { $v.VirtualDesktopIDs.Count / 16 } else { 0 } }
# Which workspace is shown, and of each window what is told of it, where it is in truth and whether one can see it.
function All-Of-It {
  $told = @{}; Hyprctl clients | ForEach-Object { $_ } | ForEach-Object { $told[[Convert]::ToInt64($_.address, 16)] = "$($_.workspace.name)$(if ($_.floating) { ' floating' })" }
  "shown $(Workspace); " + (($all | ForEach-Object { "$($_.Name) on $(if ($told[$_.Handle]) { $told[$_.Handle] } else { 'no workspace' }) $(Spot $_)$(if (Covered $_.Handle) { ' hidden' })" }) -join '; ')
}
# Two on the first workspace, two on the second, one of them floating and the other with a dialog, and one on the third. The second is the one on screen.
$apps = @(foreach ($n in 1..5) { Open-App "a$n" "at=$(100 + 60 * $n),$(80 + 40 * $n),800,600" }); [Desk]::SetCursorPos((Width) - 2, (Height) - 2) | Out-Null
Start-Hypr | Out-Null; Until 10 { (Known) -eq 5 } | Out-Null; Start-Sleep 1
foreach ($n in 2, 3) { Sent $apps[$n] '2' }; Sent $apps[4] '3'; Start-Sleep 1; Hypr-Do 'hl.dsp.focus({ workspace = 2 })'; Until 5 { (Workspace) -eq 2 } | Out-Null; Start-Sleep 1
Hypr-Do "hl.dsp.window.float({ window = 'title:^noren-try a4$' })"; Start-Sleep -Milliseconds 500; Hypr-Do "hl.dsp.window.move({ x = 333, y = 222, window = 'title:^noren-try a4$' })"
$apps[2].Process.StandardInput.WriteLine('dialog'); $dialog = [long](Hear $apps[2] 'DIALOG').Split(' ')[1]; Hear $apps[2] 'DONE' | Out-Null; Until 5 { (Known) -eq 6 } | Out-Null; Start-Sleep 2
$all = $apps + [pscustomobject]@{ Name = 'dialog'; Handle = $dialog }
function Now { "$(All-Of-It); in front $((Foreground))" }
function Asked { @(Traces $apps) }; function Say-Asked($All) { ($All | ForEach-Object { "$($_.Name) $($_.Calls) calls, $($_.Moves) moves" }) -join ', ' }
function Watched { foreach ($a in $apps) { Tell $a 'trace on' } }
# To another desktop or back, until Windows has all five so, and a while for whoever hears of it.
function Go([string]$Keys, [string]$Want) { Press $Keys; $ms = Until 5 { (Ways) -eq $Want }; Start-Sleep 3; $ms }

$was = Now; $bits = Bits; Note 'the desktop' $was; Note 'what is on the windows' $bits; Shot 'before'
Check 'set-up: five windows on three workspaces, one floating, one with a dialog' ((Known) -eq 6 -and @([regex]::Matches($was, ' on 1 ')).Count -eq 2 -and $was -match '3 on 2 ' -and $was -match '4 on 2 floating' -and $was -match '5 on 3 ' -and $was -match 'dialog on 2 floating') $was
$n = Desktops; Watched; $ms = Go 'Win+Ctrl+D' '2 2 2 2 2'; $asked = Asked; Shot 'away'
Check 'set-up: Windows goes to a new desktop and hides all five' ($ms -ge 0) "$ms ms; desktops $n, then $(Desktops); hidden how: $(Ways), the dialog $([Away]::How($dialog))"
Check 'on the way there no window is asked for anything' ((Most $asked 'Calls') -eq 0) (Say-Asked $asked)
$there = All-Of-It; Check 'there all six are known, each on its workspace' ((Known) -eq 6 -and ($there -replace ' hidden') -eq ((($was -split '; in front ')[0]) -replace ' hidden')) "$(Known) known; $there"
Check 'and what is on them says the same' ((Bits) -eq $bits) "$bits, then $(Bits)"
Watched; $x = Open-App 'x' 'at=200,200,800,600'; $in = Until 8 { (Foreground) -eq 'noren-try x' -and (Known) -eq 7 }; Start-Sleep 1
Check 'set-up: one that is opened there is in front' ($in -ge 0) "$in ms; $(Known) known; in front $((Foreground)); at $(Spot $x)"
Press 'Caps+W'; $gone = Until 8 { $x.Process.HasExited -and (Known) -eq 6 }; Check 'Super+W there closes the one he sees' ($gone -ge 0) "$gone ms; $(Known) known"; Start-Sleep 1
Press 'Caps+W'; Start-Sleep 2; $open = @($apps | Where-Object { -not $_.Process.HasExited }).Count
Check 'and with none to be seen it closes none' ($open -eq 5 -and (Known) -eq 6) "$open of 5 run, $(Known) known; in front $((Foreground))"
$asked = Asked; Check 'all that asked none that stayed behind for anything' ((Most $asked 'Calls') -eq 0) (Say-Asked $asked)
Watched; $ms = Go 'Win+Ctrl+Left' '0 0 0 0 0'; $asked = Asked; $now = Now; Shot 'back'
Check 'set-up: back again, Windows shows them' ($ms -ge 0) "$ms ms; hidden how: $(Ways), the dialog $([Away]::How($dialog))"
Check 'back again every window is where it was' ($now -eq $was) $now
Check 'and none was seen anywhere else on the way' ((Most $asked 'Moves') -eq 0) (Say-Asked $asked)
Check 'and what is on them still says the same' ((Bits) -eq $bits) "$bits, then $(Bits)"
# As fast as Windows takes the keys, so that looks fall in between.
Watched; foreach ($i in 1..6) { Press 'Win+Ctrl+Right'; Start-Sleep -Milliseconds (30 * $i); Press 'Win+Ctrl+Left'; Start-Sleep -Milliseconds (40 * $i) }; $ms = Until 5 { (Ways) -eq '0 0 0 0 0' }; Start-Sleep 3; $asked = Asked; $now = Now
Check 'six times to and fro, and every window is where it was' ($ms -ge 0 -and $now -eq $was) $now
Check 'and none has moved' ((Most $asked 'Moves') -eq 0) (Say-Asked $asked)
Check 'and what is on them says the same after that' ((Bits) -eq $bits) "$bits, then $(Bits)"
Copy-Item C:\t\run\hypr\rig\hyprland.log $Out; Copy-Item C:\t\home\.local\state\winmakase\logs\hypr-*.log $Out; Hypr-Do 'hl.dsp.exit()'; Close-Apps $apps
