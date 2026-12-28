# Opens and closes the lane's Windows Sandbox on the desktop of whoever is signed in at this PC, as nobody over SSH can (host/machine-sandbox.ps1). It is started there
# once, by hand, and ends when he signs out. It ends only the Sandbox that it opened itself, and opens none while somebody is at the PC: no key and no mouse for some
# minutes, mains power, and no Sandbox of his own. A mouse that lies on a desk and reports once now and then is nobody. It takes five words through a pipe and gives each an answer; no other process can be the pipe's end while it runs.
#   state   is one up, how large, why none may open now        open, close        sized   answers when the screen in there has its size        end   closes it and ends itself
# What runs in there may ask for three things, by a file window.txt in the folder both share: "disconnect", "connect" and "resize 1500 900", for the lane's own window.
param([int]$QuietMinutes = 10)
$ErrorActionPreference = 'Stop'; $top = Split-Path $PSScriptRoot; $wsb = "$top/lane.wsb"; $box = "$top/share/box"; $null = [IO.Directory]::CreateDirectory($box); $utf8 = New-Object Text.UTF8Encoding $false
try { $pipe = New-Object IO.Pipes.NamedPipeServerStream 'winmakase-lane-desk', 'InOut', 1, 'Byte', 'Asynchronous' } catch { "one runs already: $_"; exit 1 }
Add-Type @'
using System; using System.Collections.Generic; using System.Diagnostics; using System.IO; using System.Runtime.InteropServices; using System.Threading;
// Whether an input was somebody. lane1's mouse reports by itself, once, twice in six seconds, then not for minutes, and the pointer stays where it is (26 December, 00:36 and 01:35): ten quiet minutes never came.
// Each input counts from its first moment. It is taken back a second later only if it was one report of a mouse, alone, without a button or the wheel, and the pointer stands where it stood. So a key counts,
// as no mouse reports it, and so does a hand in a game that holds the pointer still, as its reports come in crowds. Times are Windows' own, in ms since its start.
public class Hands {
  uint seen, at, before; int changes, reports, x, y; bool open, button; volatile uint stray, somebody; volatile bool any;
  public Hands(uint tick, int x, int y) { seen = tick; this.x = x; this.y = y; }
  public uint Last(uint tick) { return any && tick == stray ? somebody : tick; }
  // What was seen since the last look: the pointer, taken before the time of the last input was, the mice's reports and whether one had a button. True says that somebody is there.
  public bool Look(uint now, uint tick, int px, int py, int more, bool pressed) {
    reports += more; button |= pressed; if (tick != seen) { if (!open) { open = true; before = Last(seen); } seen = tick; at = now; changes++; }
    if (!open) { x = px; y = py; return false; }
    if (reports > 1 || changes > 1 || button || px != x || py != y) return true; if (unchecked(now - at) < 1000) return false; if (reports != 1) return true;
    somebody = before; stray = seen; any = true; open = false; changes = reports = 0; return false;
  }
}
public static class Here {
  [StructLayout(LayoutKind.Sequential)] struct Last { public uint Size, Time; }
  [StructLayout(LayoutKind.Sequential)] struct Power { public byte Line, Flag, Percent, Saver; public int Life, Full; }
  [DllImport("user32")] static extern bool GetLastInputInfo(ref Last l);
  [DllImport("kernel32")] static extern bool GetSystemPowerStatus(out Power p);
  [DllImport("kernel32")] static extern uint SetThreadExecutionState(uint f);
  [DllImport("user32")] static extern bool SetProcessDPIAware();
  static Here() { SetProcessDPIAware(); }
  [DllImport("user32")] static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int t, uint f);
  // Rings when Windows tells of a file in a folder, or of a program's end.
  public static readonly AutoResetEvent Bell = new AutoResetEvent(false); static readonly List<object> kept = new List<object>();
  public static void Watch(string folder, string files) { var w = new FileSystemWatcher(folder, files); w.Created += delegate { Bell.Set(); }; w.Changed += delegate { Bell.Set(); }; w.Renamed += delegate { Bell.Set(); }; w.Error += delegate { Bell.Set(); }; w.EnableRaisingEvents = true; kept.Add(w); }
  public static void EndOf(Process p) { try { p.Exited += delegate { Bell.Set(); }; p.EnableRaisingEvents = true; } catch { Bell.Set(); } kept.Add(p); }
  static uint Tick() { var l = new Last { Size = 8 }; GetLastInputInfo(ref l); return l.Time; }
  static volatile Hands hands; public static double Quiet() { var h = hands; var t = Tick(); return unchecked((uint)Environment.TickCount - (h == null ? t : h.Last(t))) / 1000.0; }
  [StructLayout(LayoutKind.Sequential)] struct Point { public int X, Y; }
  [StructLayout(LayoutKind.Sequential)] struct Msg { public IntPtr Window; public uint What; public IntPtr W, L; public uint Time; public Point At; }
  [StructLayout(LayoutKind.Sequential)] struct Wish { public ushort Page, Usage; public uint Flags; public IntPtr Window; }
  [DllImport("user32")] static extern bool GetCursorPos(out Point p);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr CreateWindowExW(uint more, string kind, string title, uint style, int x, int y, int w, int h, IntPtr parent, IntPtr menu, IntPtr module, IntPtr data);
  [DllImport("user32")] static extern bool RegisterRawInputDevices(Wish[] wishes, uint count, uint size);
  [DllImport("user32")] static extern uint GetRawInputData(IntPtr input, uint what, byte[] into, ref uint size, uint head);
  [DllImport("user32")] static extern uint MsgWaitForMultipleObjects(uint n, IntPtr[] handles, bool all, uint ms, uint mask);
  [DllImport("user32")] static extern bool PeekMessageW(out Msg m, IntPtr window, uint from, uint to, uint remove);
  [DllImport("user32")] static extern IntPtr DispatchMessageW(ref Msg m);
  static void Mice(IntPtr w, bool on) { RegisterRawInputDevices(new[] { new Wish { Page = 1, Usage = 2, Flags = on ? 0x100u : 1u, Window = on ? w : IntPtr.Zero } }, 1, (uint)Marshal.SizeOf(typeof(Wish))); }
  // Hears the mice, never a key, and only while nobody is there: as soon as somebody is, it looks once a second whether he has gone. When this can't run, each input counts, as before.
  public static void Listen() { var t = new Thread(() => { try {
    var w = CreateWindowExW(0, "STATIC", null, 0, 0, 0, 0, 0, (IntPtr)(-3), IntPtr.Zero, IntPtr.Zero, IntPtr.Zero); var raw = new byte[256]; if (w == IntPtr.Zero) return;
    while (true) {
      while (unchecked((uint)Environment.TickCount - Tick()) < 5000) Thread.Sleep(1000);
      Point p; Msg m; Mice(w, true); while (PeekMessageW(out m, IntPtr.Zero, 0, 0, 1)) DispatchMessageW(ref m); GetCursorPos(out p); var now = new Hands(Tick(), p.X, p.Y); hands = now;
      while (true) {
        MsgWaitForMultipleObjects(0, null, false, 40, 0x04FF); int reports = 0; bool button = false; GetCursorPos(out p);
        while (PeekMessageW(out m, IntPtr.Zero, 0, 0, 1)) { uint n = 256; if (m.What == 0xFF && GetRawInputData(m.L, 0x10000003, raw, ref n, 24) != uint.MaxValue && BitConverter.ToUInt32(raw, 0) == 0) { reports++; button |= BitConverter.ToUInt16(raw, 28) != 0; } DispatchMessageW(ref m); }
        if (now.Look((uint)Environment.TickCount, Tick(), p.X, p.Y, reports, button)) break;
      }
      Mice(w, false);
    }
  } catch { } }); t.IsBackground = true; t.Start(); }
  public static bool Battery() { Power p; return GetSystemPowerStatus(out p) && p.Line == 0; }
  // Not asleep while a Sandbox is up. It is no setting: it ends with this program.
  public static void Awake(bool on) { SetThreadExecutionState(on ? 0x80000001u : 0x80000000u); }
  [StructLayout(LayoutKind.Sequential)] struct Rect { public int L, T, R, B; }
  [DllImport("user32")] static extern bool GetClientRect(IntPtr h, out Rect r);
  [DllImport("user32")] static extern bool GetWindowRect(IntPtr h, out Rect r);
  [DllImport("user32")] static extern bool SetCursorPos(int x, int y);
  delegate bool Screen(IntPtr m, IntPtr dc, ref Rect r, IntPtr with);
  [DllImport("user32")] static extern bool EnumDisplayMonitors(IntPtr dc, IntPtr clip, Screen each, IntPtr with);
  // This PC's own pointer. Over the lane's window it is carried along whenever a program in there moves its own, as in every Remote Desktop, and that goes back in as if a hand had moved it: windows in there took
  // the keyboard back (lane2, 26 December, 07:30: 44 places in two minutes, and the question box red on two kits). Beside the window it stays where it is.
  public static bool Over(IntPtr h) { Point p; Rect r; return GetCursorPos(out p) && GetWindowRect(h, out r) && p.X >= r.L && p.X < r.R && p.Y >= r.T && p.Y < r.B; }
  public static bool Aside(IntPtr h) {
    Rect w; if (!GetWindowRect(h, out w)) return false; var all = new List<int[]>(); EnumDisplayMonitors(IntPtr.Zero, IntPtr.Zero, (IntPtr m, IntPtr dc, ref Rect r, IntPtr with) => { all.Add(new[] { r.L, r.T, r.R, r.B }); return true; }, IntPtr.Zero);
    var to = Beside(new[] { w.L, w.T, w.R, w.B }, all.ToArray()); return to != null && SetCursorPos(to[0], to[1]);
  }
  // The middle of the widest strip that the window leaves free on a screen, or nothing. Each is left, top, right, bottom.
  public static int[] Beside(int[] w, int[][] screens) {
    int most = 15; int[] at = null;
    foreach (var s in screens) {
      int x = (s[0] + s[2]) / 2, y = (s[1] + s[3]) / 2, left = Math.Min(w[0], s[2]) - s[0], right = s[2] - Math.Max(w[2], s[0]), above = Math.Min(w[1], s[3]) - s[1], below = s[3] - Math.Max(w[3], s[1]);
      if (left > most) { most = left; at = new[] { s[0] + left / 2, y }; } if (right > most) { most = right; at = new[] { s[2] - right / 2, y }; }
      if (above > most) { most = above; at = new[] { x, s[1] + above / 2 }; } if (below > most) { most = below; at = new[] { x, s[3] - below / 2 }; }
    }
    return at;
  }
  [DllImport("user32")] static extern bool IsZoomed(IntPtr h);
  [DllImport("user32")] static extern bool ShowWindow(IntPtr h, int how);
  [DllImport("user32")] static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, IntPtr l, uint f, uint ms, out IntPtr r);
  // Makes the window larger or smaller, so that the screen in it comes from one size to another, without taking the keyboard, and tells it when that begins and ends, as a hand at its edge does:
  // the client of 23H2 gives the size on to Windows inside only then. What the window was and is now.
  public static string Grow(IntPtr h, int isW, int isT, int w, int t) {
    Rect a, b, c; IntPtr r; if (IsZoomed(h)) ShowWindow(h, 4); GetWindowRect(h, out a); GetClientRect(h, out c);
    w = (int)Math.Round((w - isW) * (double)c.R / isW); t = (int)Math.Round((t - isT) * (double)c.B / isT); // at 125 % a dot in there is more than one out here
    SendMessageTimeoutW(h, 0x231, IntPtr.Zero, IntPtr.Zero, 2, 2000, out r); SetWindowPos(h, IntPtr.Zero, 0, 0, a.R - a.L + w, a.B - a.T + t, 0x14); SendMessageTimeoutW(h, 0x232, IntPtr.Zero, IntPtr.Zero, 2, 2000, out r);
    GetWindowRect(h, out b); return (a.R - a.L) + "x" + (a.B - a.T) + " to " + (b.R - b.L) + "x" + (b.B - b.T);
  }
}
'@
$me = (Get-Process -Id $PID).SessionId; $opened = $away = $ready = $false; $tries = 0; $sized = $sizeUntil = [DateTime]::MinValue; $target = '1920x1080'; $grown = ''; $ours = @(); $had = @(); $id = ''; $before = $none = $null; $told = $clock = $looks = $over = 0
# Newer Windows than 23H2 has a wsb command, for whoever is signed in only. There it opens and ends the Sandbox: ending its programs instead leaves the machine behind, with its memory.
$wsbExe = @("$env:LOCALAPPDATA\Microsoft\WindowsApps\wsb.exe" | Where-Object { Test-Path $_ })[0]
function Wsb([string]$Arguments) { $i = New-Object Diagnostics.ProcessStartInfo $wsbExe, $Arguments; $i.UseShellExecute = $false; $i.CreateNoWindow = $true; $i.RedirectStandardOutput = $true; $i.RedirectStandardError = $true; $p = [Diagnostics.Process]::Start($i); $o = $p.StandardOutput.ReadToEndAsync(); $e = $p.StandardError.ReadToEndAsync(); if (-not $p.WaitForExit(60000)) { $p.Kill(); throw "wsb $($Arguments.Split(' ')[0]) gave no answer in 60 s" }; if ($p.ExitCode) { throw "wsb $($Arguments.Split(' ')[0]): $(($o.Result + $e.Result).Trim())" }; $o.Result }
# The windows of Sandboxes on this desktop. Their server is no window and may stay a while.
function Boxes { @(Get-Process WindowsSandbox, WindowsSandboxClient, WindowsSandboxRemoteSession -ErrorAction SilentlyContinue | Where-Object { $_.SessionId -eq $me }) }
function Mine { if ($opened) { Boxes | Where-Object { $_.Id -notin $had } } }
# Seconds since somebody was there. A desktop like ours sends a key of its own when a window comes or goes, and Windows counts that as input: what falls into the time that the lane's own
# window came or went is nobody, and what was known before that stands.
function Quiet { $s = [Here]::Quiet(); $at = [DateTime]::UtcNow.AddSeconds(-$s); if (-not @($ours | Where-Object { $at -ge $_.from -and $at -le $_.until }).Count) { $s } elseif ($before) { ([DateTime]::UtcNow - $before).TotalSeconds } else { [double]::MaxValue } }
function Ours-For([int]$Seconds) { $q = Quiet; $now = [DateTime]::UtcNow; $script:before = if ($q -lt 86400) { $now.AddSeconds(-$q) }; $script:ours = @(@{ from = $now.AddSeconds(-0.1); until = $now.AddSeconds($Seconds) }) + @($ours | Where-Object { $_.until -gt $now.AddMinutes(-$QuietMinutes) }) }
# Why none may open now, or nothing.
function Why-Not { $q = Quiet; if ($q -lt 60 * $QuietMinutes) { "somebody was at $env:COMPUTERNAME $([int]$q) s ago, and the lane waits for $QuietMinutes quiet minutes" } elseif ([Here]::Battery()) { "$env:COMPUTERNAME runs on its battery" } elseif (@(Boxes).Count) { "a Sandbox is open at $env:COMPUTERNAME that is not the lane's" } }
# Windows tells only an administrator that a program has begun, so this looks for the window's program. Its end rings.
function Window-Comes { $w = [Diagnostics.Stopwatch]::StartNew(); while (-not ($m = @(Mine)).Count) { if ($w.Elapsed.TotalSeconds -gt 40) { return $false }; Start-Sleep -Milliseconds 100 }; $m | ForEach-Object { [Here]::EndOf($_) }; Size-Anew; $true }
function Window-Goes([int]$By) { foreach ($p in @(Mine)) { try { if (-not $p.WaitForExit($By)) { $p.Kill(); $null = $p.WaitForExit(10000) } } catch { } } }
function Connect { $i = New-Object Diagnostics.ProcessStartInfo $wsbExe, "connect --id $id"; $i.UseShellExecute = $false; $i.CreateNoWindow = $true; $null = [Diagnostics.Process]::Start($i) }
function Open-One {
  if ($why = Why-Not) { return $why }; $script:had = @(Boxes | ForEach-Object Id); $script:target = '1920x1080'; $script:grown = $script:id = ''; $script:away = $false; $script:told = $script:clock = $script:looks = $script:over = 0; Ours-For 40; $script:before = $null
  if ($wsbExe) { $script:id = (Wsb "start --raw --config `"$([IO.File]::ReadAllText($wsb).Trim())`"" | ConvertFrom-Json).Id; $script:opened = $true; Connect }
  else { Start-Process "$env:WINDIR\System32\WindowsSandbox.exe" -ArgumentList "`"$($wsb.Replace('/', '\'))`""; $script:opened = $true }
  if (-not (Window-Comes)) { $null = Close-It; return "no Sandbox opened at $env:COMPUTERNAME within 40 s" }; [Here]::Awake($true); 'done'
}
# With wsb in order first, and only its window is ended after that, if it is still there.
function Close-It {
  $said = 'done'; Ours-For 15; if ($opened) { if ($id) { try { $null = Wsb "stop --id $id" } catch { $said = "$_" } }; Window-Goes $(if ($id) { 10000 } else { 0 }); if (@(Mine).Count) { return 'the Sandbox did not close' } }
  $script:opened = $script:away = $script:ready = $false; $script:id = ''; [Here]::Awake($false); $said
}
# Its window decides how large the screen in there is, and inside.ps1 says how large that is. So it is changed by what is missing until it is right, four times at most: where a tiler has
# the window, that one wins. A client that has just connected takes a size of its own a little later, and nothing says when it is done: hence the three seconds between two goes.
function Size-Anew { $script:ready = $false; $script:tries = 0; $script:sized = [DateTime]::MinValue; $script:sizeUntil = [DateTime]::UtcNow.AddSeconds(40) }
function Size-It {
  if (-not $opened -or $away) { return }; $was = $ready; $s = try { [IO.File]::ReadAllText("$box/screen.txt").Trim() } catch { }; $now = [DateTime]::UtcNow
  if ($s -eq $target -or $tries -ge 4) { $script:ready = $true } elseif ($now -gt $sizeUntil) { if (-not $ready) { $script:grown += 'after 40 s it was left as it is. ' }; $script:ready = $true }
  elseif ($s -match '^(\d+)x(\d+)$' -and ($now - $sized).TotalSeconds -gt 3) { $is = $Matches; $h = @(Mine | Where-Object { $_.MainWindowHandle -ne [IntPtr]::Zero })[0]; if ($h) { $t = $target.Split('x'); Ours-For 5; $script:grown += "$s, window $([Here]::Grow($h.MainWindowHandle, $is[1], $is[2], $t[0], $t[1])). "; $script:tries++; $script:sized = $now } }
  if ($ready -and -not $was -and ($h = Its-Window)) { Ours-For 5; $null = [Here]::Aside($h) } # once, when the window is as it stays: whoever sits down here later has the pointer to himself
}
function Its-Window { @(Mine | ForEach-Object MainWindowHandle | Where-Object { $_ -ne [IntPtr]::Zero })[0] }
function Look-At-Pointer { if ($ready -and -not $away -and ($h = Its-Window)) { $script:looks++; if ([Here]::Over($h)) { $script:over++ } } }
function Pointer-Says { if ($over) { "with this PC's own pointer over its window in $over of $looks looks" } elseif ($looks) { "with this PC's own pointer beside its window" } else { '' } }
function Sized { while ($opened -and -not $ready) { Size-It; if (-not $ready) { $null = [Here]::Bell.WaitOne(1000) } }; if ($opened) { 'done' } else { 'the Sandbox is gone' } }
function Window-Word {
  if (-not $opened -or -not [IO.File]::Exists("$box/window.txt")) { return }; try { $what = [IO.File]::ReadAllText("$box/window.txt").Trim(); [IO.File]::Delete("$box/window.txt") } catch { return }
  $did = switch -Regex ($what) {
    '^(dis)?connect$' { if (-not $id) { 'here the window is the Sandbox itself: only a Windows with the wsb command has one without the other'; break } }
    '^disconnect$' { Ours-For 10; $script:away = $true; Window-Goes 0; 'done' }
    '^connect$' { Ours-For 40; $script:target = '1920x1080'; Connect; $script:away = $false; if (Window-Comes) { Sized } else { 'its window did not come back within 40 s' } }
    '^resize (\d{3,4}) (\d{3,4})$' { $script:target = "$($Matches[1])x$($Matches[2])"; Size-Anew; Sized }
    default { "refused: '$what'" }
  }
  [IO.File]::WriteAllText("$box/window.new", "$did", $utf8); [IO.File]::Delete("$box/window-did.txt"); [IO.File]::Move("$box/window.new", "$box/window-did.txt")
}
# Somebody closed its window: that ends all of it. Between the program that starts it and its window there is none for some seconds, so it has to be gone for ten.
function Is-Up {
  if (-not $opened) { return $false }; if ($away -or @(Mine).Count) { $script:none = $null; return $true }
  if (-not $none) { $script:none = [DateTime]::UtcNow }; if (([DateTime]::UtcNow - $none).TotalSeconds -lt 10) { return $true }; $script:none = $null; $null = Close-It; $false
}
function Answer([string]$What) {
  switch -CaseSensitive ($What) {
    'state' { $up = Is-Up; return ConvertTo-Json @{ up = $up; ready = $ready; sizes = $grown; pointer = "$(Pointer-Says)"; process = $PID; quiet = [int][math]::Min((Quiet), 1e6); rang = "$told times by Windows, $clock by the clock"; why = $(if (-not $up) { "$(Why-Not)" } else { '' }) } -Compress }
    'open' { if (Is-Up) { return 'the lane''s Sandbox is open already' }; return Open-One }
    'sized' { $script:sizeUntil = [DateTime]::UtcNow.AddSeconds(40); return Sized }
    'close' { return Close-It } 'end' { return Close-It }
  }
  "refused: '$What'"
}
[Here]::Watch($box, '*.txt'); [Here]::Listen(); $come = $pipe.BeginWaitForConnection($null, $null)
while ($true) {
  # Only while a Sandbox is up it also looks once a second, for its size and for an end that nobody told of.
  $by = [Threading.WaitHandle]::WaitAny(@($come.AsyncWaitHandle, [Here]::Bell), $(if ($opened) { 1000 } else { -1 }))
  if ($opened) { if ($by -eq 1) { $told++ } elseif ($by -ne 0) { $clock++ }; if (Is-Up) { try { Size-It; Window-Word; Look-At-Pointer } catch { $grown += "$_ " } } }
  if ($by -ne 0) { continue }; $what = ''
  try {
    $pipe.EndWaitForConnection($come); $r = New-Object IO.StreamReader $pipe, $utf8, $false, 1024, $true; $what = "$($r.ReadLine())".Trim(); $a = try { "$(Answer $what)" } catch { "$_" }
    $w = New-Object IO.StreamWriter $pipe, $utf8, 1024, $true; $w.WriteLine($a.Replace("`r", ' ').Replace("`n", ' ')); $w.Flush(); $pipe.WaitForPipeDrain()
  } catch { } finally { if ($pipe.IsConnected) { $pipe.Disconnect() } else { try { $pipe.Disconnect() } catch { } } }
  if ($what -ceq 'end') { $pipe.Dispose(); exit 0 }; $come = $pipe.BeginWaitForConnection($null, $null)
}
