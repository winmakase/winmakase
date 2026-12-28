# Explorer crashes while our shell runs, and Windows starts it again. Our shell is started again after that, as an update does it. Then the monitors go to the other computer and come back, as at a KVM switch, and each bar must have its room each time.
# Red on 1d6c2d69: our tray window stood there while the new Explorer started. Once that window was gone, the Explorer gave no bar its room after a return, as long as its taskbar hid (born-three-1227-124426, 4 of 4; lane1, 11 of 11, 27 December).
# Other programs ask for the taskbar all the while, and Explorer crashes twelve times, or until our window stays once. On d92a3d9b it stayed when one of them asked between the end of Explorer's window and the word of it: 2 of 5 crashes on lane1 (27 December, 13:30 and 14:00), 5 of 12 here (port-born-1227-142643), and no bar had its room after a return (-143036). One program that asks is not enough to see it: 1 of 24 (crash-look-1227-140632, -142302).
# It alone catches anything of ours that spoils an Explorer that starts beside it, and a tray that is not ours again afterwards.
# With one screen it does not show (born-parts-1227-121220), so it needs the three monitors of tests/monitors.
# Must have run: quickshell, winmakase-hypr
. C:\t\port\Signals.ps1
. C:\t\monitors\Monitors.ps1
Add-Type -Path C:\t\port\Crowd.cs
Add-Type -Namespace Port -Name Bar -MemberDefinition '[StructLayout(LayoutKind.Sequential)] public struct D { public int size; public IntPtr h; public uint msg, edge; public int l, t, r, b; public IntPtr p; } [DllImport("shell32")] static extern UIntPtr SHAppBarMessage(uint m, ref D d); public static long Ask(uint m, int p) { var d = new D(); d.size = Marshal.SizeOf(d); d.p = new IntPtr(p); return (long)SHAppBarMessage(m, ref d).ToUInt64(); } [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowW(string c, string n); [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr w, out int p); public static int Owner() { int p; GetWindowThreadProcessId(FindWindowW("Shell_TrayWnd", null), out p); return p; } [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowExW(IntPtr p, IntPtr a, string c, string n); [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr GetPropW(IntPtr w, string n); public static bool Ready(int but) { int p; IntPtr w = IntPtr.Zero; while ((w = FindWindowExW(IntPtr.Zero, w, "Shell_TrayWnd", null)) != IntPtr.Zero) { GetWindowThreadProcessId(w, out p); if (p != but && GetPropW(w, "TaskbandHWND") != IntPtr.Zero) return true; } return false; }'
# The taskbar's setting (1: it hides), and what is taken at the top and at the bottom of each monitor.
function Now { "$([Port.Bar]::Ask(4, 0))|$(([Mon]::Rooms() -split ' ; ' | ForEach-Object { $p = $_ -split ' '; "$($p[2])/$($p[4])" }) -join ' ')" }
$whole = '1|26/0 26/0 26/0'
Monitors-Make; Monitors-Desk 1920 1080; $desk = [Mon]::Now()
Start-Hypr | Out-Host; Must 'set-up: the window manager knows the three' ((Until 20 { @(Hyprctl 'monitors' | ForEach-Object { $_ }).Count -eq 3 }) -ge 0) ''
$of = 'C:\t\run\born'; New-Item -ItemType Directory -Force $of | Out-Null; [IO.File]::WriteAllText("$of\shell.qml", 'import Quickshell
import Quickshell.Services.SystemTray
ShellRoot {
	property int icons: SystemTray.items.values.length
	Variants { model: Quickshell.screens; PanelWindow { required property var modelData; screen: modelData; anchors { top: true; left: true; right: true } implicitHeight: 26; exclusiveZone: 26; color: "black" } }
}
')
# As the session does it: the taskbar is told to hide, and then the shell starts.
function Start-Ours {
  $null = [Port.Bar]::Ask(10, 1); $script:shell = Start-Process C:\t\qs\bin\quickshell.exe -ArgumentList '--no-color -n -p C:/t/run/born' -PassThru -NoNewWindow -RedirectStandardOutput "$Out\born.txt" -RedirectStandardError "$Out\born.err.txt"; $null = [Desk]::Keep($shell)
  Must 'set-up: the tray is ours, the taskbar hides, and each bar has its room' ((Until 20 { [Port.Bar]::Owner() -eq $shell.Id -and (Now) -eq $whole }) -ge 0) (Now) | Out-Host
}
Start-Ours
function Returns([string]$As) {
  $said = @(); $good = $true
  foreach ($n in 1..2) {
    $null = Monitors-Set 4; Must "set-up: one is left, $As" ((Until 30 { [Mon]::Now() -notmatch 'RIG100[12]' }) -ge 0) ([Mon]::Now()) | Out-Host; [Desk]::OwnChange(); Pause 7000 'somebody is at the other computer'
    $null = Monitors-Set 7; Must "set-up: the three are back, $As" ((Until 30 { [Mon]::Now() -eq $desk }) -ge 0) ([Mon]::Now()) | Out-Host; [Desk]::OwnChange(); $ms = Until 10 { (Now) -eq $whole }; $said += "return $($n): $(Now) after $ms ms"; if ($ms -lt 0) { $good = $false }
  }
  Check "each bar has its room after the monitors were away, $As" $good ($said -join ' ; ') | Out-Host
}
# Our own tray window answers to its name too, so the new Explorer is asked for its own.
$stood = @(); foreach ($n in 1..12) {
  [Crowd]::Come($shell.Id); try { End-All explorer; Explorer-Back; $ready = Until 30 { [Port.Bar]::Ready($shell.Id) } } finally { $crowd = [Crowd]::Go() }
  Must "set-up: a new Explorer has its taskbar, and programs asked all the while, $n" ($ready -ge 0 -and $crowd -match '^asked \d{3,} ') $crowd; if ([Crowd]::Stood()) { $stood += "crash $($n): $crowd" }
  $ms = Until 20 { [Port.Bar]::Owner() -eq $shell.Id }; Must "set-up: the tray is ours again, $n" ($ms -ge 0) "after $ms ms, the first tray window is of $([Port.Bar]::Owner()), our shell is $($shell.Id); $([Crowd]::Stands($shell.Id))"; Pause 2000 'Explorer is through with its start'
  # That Explorer is the one to look at after a return.
  if ($stood) { break }
}
Check 'our tray window goes with each Explorer that crashes, before the next one has its own' ($stood.Count -eq 0) "after $n crashes; $($stood -join ' ; ')"
# With the same shell all is well after a return, also with an Explorer that is spoiled (port-born-1227-130516): that one goes on asking a window of ours, and it has to be gone first.
End-Shell; Start-Ours
Returns 'with an Explorer that crashed beside our shell, and a shell that was started again after that'
$null = [Port.Bar]::Ask(10, 0); Check 'the shell is alive' (Shell-Alive) ''
# The next scenario on this machine looks at one screen, and Omarchy opens its menus where the last program was.
$null = Monitors-Set 0; Must 'set-up: the machine has its own screen again' ((Until 30 { [Mon]::Now() -notmatch 'RIG' }) -ge 0) ([Mon]::Now()); [Desk]::OwnChange()