# A workspace chord out of Start, notifications and the hidden taskbar. Snap stays shut. And the editor after Win+N.
# Red means: the panel keeps the keyboard after our chord or a new window takes it from a search nobody left.
# Start is part of it: open it with Ctrl+Esc, then read back what went into search.
# Must have run: winmakase-hypr
# May run on: machine
# Not in the gate, as it needs the Windows 11 editor and notification centre.
. C:\t\tiler\behind.ps1
. C:\t\hypr\tools.ps1; . $asNoren
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class Panels {
  [StructLayout(LayoutKind.Sequential)] struct Info { public int size, flags; public IntPtr active, focus, capture, menu, move, caret; public int l, t, r, b; }
  [DllImport("user32")] static extern bool GetGUIThreadInfo(uint thread, ref Info i);
  public static bool Editing() {
    var i = new Info(); i.size = Marshal.SizeOf(typeof(Info));
    return GetGUIThreadInfo(0, ref i) && i.caret != IntPtr.Zero;
  }
  [DllImport("user32")] public static extern bool ShowWindow(IntPtr h, int how);
  [DllImport("user32")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32")] static extern bool GetWindowBand(IntPtr h, out int band);
  public static int Band(IntPtr h) { int band; return GetWindowBand(h, out band) ? band : -1; }
}
'@
function Front-Name { $f = Front; if ($f) { (Get-Process -Id $f.Process -ErrorAction SilentlyContinue).ProcessName } }
function Open-Panel($Key, $Band) {
  Press $Key
  $ms = Until 6 { [Panels]::Band([Desk]::GetForegroundWindow()) -eq $Band -and ($Key -ne 'Win+B' -or [Desk]::GetForegroundWindow() -eq $tray) }
  $f = Front
  Check "$Key gives Windows the keyboard" ($ms -ge 0) "$(Front-Name) $($f.Class) band=$([Panels]::Band([Desk]::GetForegroundWindow())) after $ms ms" | Out-Host
  $ms -ge 0
}
function Hear($Key, $Band, $Letter) {
  Press 'Super+1'
  Bring-Up 'before'
  if ($Key -eq 'Win+Z') {
    $before = [Desk]::GetForegroundWindow()
    Press $Key
    $moved = Until 2 { [Desk]::GetForegroundWindow() -ne $before }
    Check 'Win+Z leaves the keyboard in the window' ($moved -lt 0) "moved after $moved ms"
  } elseif (-not (Open-Panel $Key $Band)) { Press 'Esc'; return }
  Switch-And-Type $Key $Letter
}
function Switch-And-Type($Key, $Letter) {
  $was = [Hyp]::Text($there)
  $oldText = [Hyp]::Text($previousDemo)
  Press 'Super+6'
  $ms = Until 3 { [long][Desk]::GetForegroundWindow() -eq $there }
  Press $Letter
  $heard = Until 2 { [Hyp]::Text($there) -ceq ($was + $Letter) }
  if ($heard -lt 0) {
    Note "miss after $Key" "previous demo received the letter=$([Hyp]::Text($previousDemo) -ceq ($oldText + $Letter)), target still in front=$([long][Desk]::GetForegroundWindow() -eq $there)"
  }
  Check "Super+6 after $Key puts the next letter in the other window" ($ms -ge 0 -and $heard -ge 0) "front after $ms ms, letter after $heard ms, now $(Front-Name)"
  if ($ms -lt 0) { Press 'Esc' }
}
$tray = [Desk]::FindWindowW('Shell_TrayWnd', [NullString]::Value)
$up = [Panels]::IsWindowVisible($tray)
try {
  $env:WINMAKASE_PROFILE = '1'
  Start-Hypr
  Open-Demo 'before' 'SteelBlue'
  $previousDemo = (Place 'before').Handle
  Press 'Super+6'
  $null = Until 4 { (Hyprctl activeworkspace).id -eq 6 }
  Open-Demo 'there' 'Orange'
  $there = (Place 'there').Handle
  Hear 'Ctrl+Esc' 6 'q'
  Hear 'Win+N' 4 'w'
  [void][Panels]::ShowWindow($tray,0)
  Must 'set-up: the taskbar is hidden' (-not [Panels]::IsWindowVisible($tray))
  Hear 'Win+B' 1 'e'
  Hear 'Win+Z' $null 'r'
  Press 'Super+1'
  Bring-Up 'before'
  # As in the notes round, use the editor itself. Only change the launch command in the test.
  $null = [Desk]::Request($hyprPipe, "eval hl.bind('SUPER+SHIFT+N', hl.dsp.exec_cmd('notepad.exe'))")
  if (Open-Panel 'Win+N' 4) {
    Press 'Super+Shift+N'
    $came = Until 15 { [Desk]::Visible() | Where-Object Class -eq 'Notepad' }
    $ms = Until 8 { (Front-Name) -eq 'Notepad' -and [Panels]::Editing() }
    foreach ($k in 'q','w','x') { Press $k }
    Press 'Ctrl+A'; Press 'Ctrl+C'
    $got = Until 3 { (Get-Clipboard -Raw -ErrorAction SilentlyContinue) -clike '*qwx*' }
    Note 'editor' "read length=$(([string](Get-Clipboard -Raw)).Length), caret=$([Panels]::Editing())"
    Check 'Super+Shift+N after Win+N opens an editor that hears the whole word' ($came -ge 0 -and $ms -ge 0 -and $got -ge 0) "open=$came front=$ms read=$got"
    if ($ms -lt 0) { Press 'Esc' }
    Get-Process Notepad -ErrorAction SilentlyContinue | Stop-Process -Force
  }
  Bring-Up 'before'
  if (Open-Panel 'Ctrl+Esc' 6) {
    Press 'q'; Press 'w'; Press 'Ctrl+A'; Press 'Ctrl+C'
    $first = Until 4 { (Get-Clipboard -Raw -ErrorAction SilentlyContinue) -ceq 'qw' }
    Note 'search' "first=$first read length=$(([string](Get-Clipboard -Raw)).Length), band=$([Panels]::Band([Desk]::GetForegroundWindow()))"
    Press 'Right'
    Start-Process C:\t\demo.exe -ArgumentList 'unasked', 'SeaGreen'
    $came = Until 8 { Place 'unasked' }
    Press 'x'; Press 'y'; Press 'Ctrl+A'; Press 'Ctrl+C'
    $got = Until 3 { (Get-Clipboard -Raw -ErrorAction SilentlyContinue) -ceq 'qwxy' }
    Check 'a window arriving unasked leaves the whole search in Start' ($first -ge 0 -and $came -ge 0 -and $got -ge 0 -and (Front-Name) -eq 'SearchHost') "open=$came read=$got, front=$(Front-Name) length=$(([string](Get-Clipboard -Raw)).Length)"
    Shot 'search-after' | Out-Null
    Switch-And-Type 'typing in search' 't'
  }
  # A letter can arrive just before Windows takes the workspace back. Check
  # the events up to the next chord, including a switch back after the letter.
  $onSix = $false
  $visits = 0
  $returns = @()
  foreach ($line in Get-Content C:\t\run\hypr\rig\hyprland.log -ErrorAction Stop) {
    if ($line -match ' key SUPER\+1 took ') { $onSix = $false }
    if ($line -match ' event workspace>>6$') { $onSix = $true; $visits++ }
    if ($onSix -and $line -match ' event workspace>>1$') { $returns += $visits }
  }
  Check 'workspace 6 stays until the next Super+1' ($visits -eq 6 -and !$returns.Count) "visits=$visits, early returns on visits $($returns -join ',')"
} finally {
  if ($up) { [void][Panels]::ShowWindow($tray,8) }
  Copy-Item C:\t\home\.local\state\winmakase\logs\hypr-*.log $Out -Force -ErrorAction SilentlyContinue
  Get-Process demo -ErrorAction SilentlyContinue | Stop-Process -Force
  Hypr-Do 'hl.dsp.exit()'
}
