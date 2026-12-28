# The checks of the stand-in's hypr-seam, copied, as that one starts a miniature window manager of its own: Noren moves the focus from
# a thread of its own, after the stand-in has gone on. Is a letter right after a chord in the new window or the one before it?
. C:\t\tiler\behind.ps1
. C:\t\tiler\letters.ps1
. C:\t\hypr\tools.ps1; . $asNoren
$env:WINMAKASE_PROFILE = '1'; Start-Hypr
foreach ($w in @('one', 'SteelBlue'), @('two', 'DarkOrange'), @('three', 'SeaGreen')) { Open-Demo $w[0] $w[1] }
Press 'Caps+Shift+2'; $ms = Until 3 { (Workspace) -eq 2 }; Check 'a window goes to workspace 2 and we with it' ($ms -ge 0) "$ms ms"
Type-Behind 'workspace' @('Caps+1', 'Caps+2') 100 'Super+1 or 2'
Press 'Caps+1'; Start-Sleep -Milliseconds 500
Type-Behind 'direction' @('Caps+Left', 'Caps+Right') 100 'Super+Left or Right'
# No chord: a script asks, after somebody typed. Windows may refuse then, and the spare key has to get through the hook.
$came = 0; foreach ($i in 1..30) {
  $p = Place $(if ($i % 2) { 'one' } else { 'three' }); if ($p) { Press 'a' }
  $n = if ($i % 2) { 2 } else { 1 }; [Desk]::Request($hyprPipe, "dispatch hl.dsp.focus({ workspace = $n })") | Out-Null
  $want = [Convert]::ToInt64((Hyprctl activewindow).address, 16); if ((Until 1 { [long][Desk]::GetForegroundWindow() -eq $want }) -ge 0) { $came++ }
}
Check 'a script moves the focus, with no chord to thank for it' ($came -eq 30) "$came of 30"
Press 'Ctrl+Space+Esc'; $ms = Until 5 { -not (Get-Process winmakase-hypr -ErrorAction SilentlyContinue) }; Check 'the panic chord ends it' ($ms -ge 0) "$ms ms"
$logs = @(Get-ChildItem C:\t\home\.local\state\winmakase\logs\hypr-*.log); $logs | Copy-Item -Destination $Out
$lines = @($logs | Get-Content | Where-Object { $_ -match 'noren-focus' }); $late = @($lines | Where-Object { $_ -match 'expired' })
Check 'no request for the focus ran out' ($lines.Count -gt 200 -and $late.Count -eq 0) "$($lines.Count) requests, $($late.Count) ran out: $(($late | Select-Object -First 3) -join ' | ')"
Close-Demos
