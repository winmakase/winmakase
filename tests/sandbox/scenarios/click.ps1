# One click on the bar went missing in run q4, just after an app was started from the launcher and with its
# "Launching" popup up. Clicks the bar in that and other states, and says which window was in the way.
# A wallpaper is on here, as it would be on a real desk: without it a bar that has sunk below the shell's own
# full-screen background still shows through.
# And the other way round: a layer of the shell that is see-through lies over his own window, that of a notification beside its card, and has to let every click through: however fresh the pointer is, by a
# hand, by a finger, and while the shell stands still. With the shell of 44cb6ee such clicks were lost. Since then Windows itself is given the shape of what can be clicked.
# Must have run: quickshell, winmakase-hypr, qs
Add-Type @'
using System; using System.Diagnostics; using System.Runtime.InteropServices; using System.Threading;
public static class Through {
  [DllImport("user32")] static extern bool GetWindowRect(IntPtr h, int[] r);
  [DllImport("user32", EntryPoint = "GetWindowLongPtrW")] static extern IntPtr Style(IntPtr h, int i); [DllImport("user32")] static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int t, uint f);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowExW(IntPtr p, IntPtr after, string c, string t); [DllImport("user32")] static extern IntPtr SendMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32")] static extern bool SetCursorPos(int x, int y); [DllImport("user32")] static extern void mouse_event(uint f, int x, int y, uint d, UIntPtr e);
  public static void Put(long window, int x, int y) { SetWindowPos(new IntPtr(window), IntPtr.Zero, x, y, 0, 0, 0x15); }
  // The first box to tick in a dialog.
  public static long Box(long window) { var b = IntPtr.Zero; while ((b = FindWindowExW(new IntPtr(window), b, "Button", null)) != IntPtr.Zero) { long k = Style(b, -16).ToInt64() & 15; if (k == 2 || k == 3) return (long)b; } return 0; }
  public static int Ticked(long box) { return (int)SendMessageW(new IntPtr(box), 0xF0, IntPtr.Zero, IntPtr.Zero); }
  public static int[] Spot(long box) { var r = new int[4]; GetWindowRect(new IntPtr(box), r); return new[] { r[0] + 8, (r[1] + r[3]) / 2 }; }
  static void Down() { mouse_event(2, 0, 0, 0, UIntPtr.Zero); mouse_event(4, 0, 0, 0, UIntPtr.Zero); }
  // The pointer jumps there and clicks after so many ms.
  public static void Jump(long box, int wait) { var p = Spot(box); SetCursorPos(p[0], p[1]); if (wait > 0) Thread.Sleep(wait); Down(); }
  // The way a hand does it: down to the box in steps of 8 ms, and a click with the last one.
  public static void Hand(long box) { var p = Spot(box); for (int i = 25; i >= 0; i--) { SetCursorPos(p[0], p[1] - 8 * i); if (i > 0) Thread.Sleep(8); } Down(); }
  [StructLayout(LayoutKind.Sequential)] struct Touch { public uint type, id, frame, flags; public IntPtr device, target; public int x, y, hx, hy, rx, ry, rhx, rhy; public uint time, history; public int data; public uint keys; public ulong count; public int change, pad; public uint touchFlags, mask; public int l, t, r, b, rl, rt, rr, rb; public uint orientation, pressure; }
  [DllImport("user32", SetLastError = true)] static extern bool InitializeTouchInjection(uint n, uint mode); [DllImport("user32", SetLastError = true)] static extern bool InjectTouchInput(uint n, ref Touch t);
  static bool ready;
  // A finger, down and up again after 60 ms. Gives 0, or the error of Windows.
  public static int Finger(long box) {
    if (!ready) { if (!InitializeTouchInjection(1, 3)) return Marshal.GetLastWin32Error(); ready = true; }
    var p = Spot(box); var t = new Touch { type = 2, flags = 0x10006, x = p[0], y = p[1], mask = 7, l = p[0] - 2, t = p[1] - 2, r = p[0] + 2, b = p[1] + 2, orientation = 90, pressure = 32000 };
    if (!InjectTouchInput(1, ref t)) return Marshal.GetLastWin32Error(); Thread.Sleep(60); t.flags = 0x40000; return InjectTouchInput(1, ref t) ? 0 : Marshal.GetLastWin32Error();
  }
  [DllImport("ntdll")] static extern int NtSuspendProcess(IntPtr h); [DllImport("ntdll")] static extern int NtResumeProcess(IntPtr h); [DllImport("kernel32")] static extern IntPtr OpenProcess(uint a, bool i, int id); [DllImport("kernel32")] static extern bool CloseHandle(IntPtr h);
  // The shell stands still for up to two seconds, as one that is busy, and the click comes meanwhile. True when the tick came while it stood still.
  public static bool WhileHeld(long box, int id) {
    var h = OpenProcess(0x800, false, id); if (NtSuspendProcess(h) != 0) { CloseHandle(h); throw new Exception("NOT A RESULT: the shell could not be held"); }
    try { int old = Ticked(box); Jump(box, 50); var w = Stopwatch.StartNew(); while (w.ElapsedMilliseconds < 2000) { if (Ticked(box) != old) return true; Thread.Sleep(20); } return false; } finally { NtResumeProcess(h); CloseHandle(h); }
  }
}
'@
Plain-Wallpaper 'SeaGreen'
$at = 1

function Try-Click([string]$Case) {
  $to = $at % 3 + 2; if ($to -eq $at) { $to = $to % 4 + 1 }; $x = 23 + 21 * $to
  [Desk]::SetCursorPos($x, 13) | Out-Null; Pause 400 'a hand rests before it clicks'
  $under = Describe ([Desk]::At($x, 13)); $place = Bar-Place
  if ($place -notlike '*nothing') { Shot "covered - $Case" }
  [Desk]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [Desk]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
  $ms = Until 8 { (Hyprctl activeworkspace).id -eq $to }
  "$(if ($ms -ge 0) { "arrived in $ms ms" } else { 'LOST' }): $Case, workspace $at to $to, under the pointer $under, $place" | Out-Host
  $script:at = (Hyprctl activeworkspace).id; [Desk]::SetCursorPos(600, 500) | Out-Null; Pause 300 'and moves away'
  $ms -ge 0
}
function Clicks([string]$Case, [int]$Times) { $hit = 0; foreach ($i in 1..$Times) { if (Try-Click $Case) { $hit++ } }; Shot $Case; Check "clicks with $Case" ($hit -eq $Times) "$hit of $Times arrived. $(Bar-Place)" }
# Each step waits for the thing it needs. When that does not come the bar has a fault of its own, and the clicks after it would say something else.
function Open-Launcher { $ms = Once { Ipc omarchy.dock apps } $shellOpened; Must 'the launcher opens' ($ms -ge 0 -and (Until 5 { $f = Front; $f -and $f.Process -eq $shell.Id }) -ge 0) "$ms ms, in front $(Say-Front (Front))" }
function Popup([string]$State) { $ms = Until 15 { (Ipc osd state) -match $State }; Must "the popup is $State" ($ms -ge 0) "$((Ipc osd state).Trim()) after $ms ms" }
function Card([bool]$There) { $ms = Until 15 { (Dark ((Width) - 25) 45) -eq $There }; Must "the card is $(if ($There) { 'there' } else { 'gone' })" ($ms -ge 0) "$ms ms" }
# His window is a dialog with a box to tick, and what counts is whether the tick came. The pointer comes from elsewhere each time.
function Ticks([int]$Times, [scriptblock]$Do) { $n = 0; foreach ($i in 1..$Times) { [Desk]::SetCursorPos(300, 700) | Out-Null; Pause 150 'the shell sees that the pointer is gone'; $old = [Through]::Ticked($box); & $Do | Out-Null; if ((Until 0.6 { [Through]::Ticked($box) -ne $old }) -ge 0) { $n++ } }; $n }
function App([bool]$There) { $ms = Until 20 { $p = @(Get-Process charmap -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 }); [bool]$p -eq $There }; Must "the app's window is $(if ($There) { 'there' } else { 'gone' })" ($ms -ge 0) "$ms ms" }

Start-Shell | Out-Null; Steady-Strip | Out-Null
Clicks 'nothing opened yet' 3
Ipc osd show '{\"message\":\"Launching\",\"duration\":60000}'; Popup 'open'
Clicks 'the popup up' 3
Ipc osd close; Popup 'closed'
Clicks 'the popup closed' 3
Ipc notifications notify 'Hello' 'A-card' critical; Card $true
Clicks 'a notification up' 3
Start-Process charmap.exe; App $true; $his = [long](Get-Process charmap)[0].MainWindowHandle; $box = [Through]::Box($his); Must 'set-up: a dialog of his with a box to tick' ($his -and $box) "window $his, box $box"
[Through]::Put($his, (Width) - 570, (Height) - 480); $free = Ticks 1 { [Through]::Jump($box, 80) }; Must 'set-up: a click ticks it where nothing of the shell lies' ($free -eq 1) "the box at $([Through]::Spot($box) -join ',')"
[Through]::Put($his, (Width) - 570, (Height) - 830); $wrong = 0; $got = [ordered]@{ 'at once' = Ticks 5 { [Through]::Jump($box, 0) }; 'a hand' = Ticks 5 { [Through]::Hand($box) }; 'a finger' = Ticks 5 { $e = [Through]::Finger($box); if ($e) { $script:wrong = $e } } }
$held = 0; foreach ($i in 1..3) { [Desk]::SetCursorPos(300, 700) | Out-Null; Pause 300 'the shell sees that the pointer is gone'; if ([Through]::WhileHeld($box, $shell.Id)) { $held++ } }; Shot 'beside a card'
Check 'every click beside a card reaches his window' (-not @($got.Values | Where-Object { $_ -ne 5 }) -and $held -eq 3) "$(@($got.Keys | ForEach-Object { "$_ $($got[$_])" }) -join ', ') of 5; while the shell stands still $held of 3; the box at $([Through]::Spot($box) -join ',')$(if ($wrong) { "; the finger: error $wrong" })"
Must 'the card was up all the time, and takes clicks itself' ((Dark ((Width) - 25) 45) -and [Desk]::At((Width) - 200, 60).Process -eq $shell.Id) (Describe ([Desk]::At((Width) - 200, 60)))
Stop-Process -Name charmap -Force; App $false
Ipc notifications dismissAll; Card $false
Open-Launcher; "launcher open: $(Bar-Place)"; Must 'Escape puts it away' ((Once { Keys '{ESC}' } 'shell memory why=hidden') -ge 0)
Clicks 'the launcher closed again' 3
Start-Process charmap.exe; App $true
Clicks 'an app started beside the shell' 3
Stop-Process -Name charmap -Force; App $false
# What q4 did.
Open-Launcher; Keys 'character'; Pause 300 'somebody who types fast and knows what he wants'; Keys '{ENTER}'; App $true
Clicks 'an app just started from the launcher' 2
Popup 'closed'
Clicks 'the same app, popup gone' 3
# The hidden dock lets clicks through as well, and one that did so for good would be no dock. It comes when the pointer is on its edge, which is where its layer ends.
$dock = Shell-Windows | Where-Object { $_.Y -gt (Height) / 2 -and $_.W -gt (Width) / 2 } | Select-Object -First 1; Must 'the dock has a layer' ([bool]$dock) (Describe $dock); $mid = [int]((Width) / 2); $end = $dock.Y + $dock.H
[Desk]::SetCursorPos($mid, $end - 1) | Out-Null; $ms = Until 5 { [Desk]::At($mid, $end - 40).Process -eq $shell.Id }; Check 'the dock that somebody calls takes clicks' ($ms -ge 0) "$ms ms, $(Describe ([Desk]::At($mid, $end - 40)))"; Shot 'dock-called'; [Desk]::SetCursorPos(300, 700) | Out-Null
# Twenty-three clicks at moments of our choosing, and what the shell itself says about all the others.
Check-Never-Deaf
