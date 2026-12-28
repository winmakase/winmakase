# How long a workspace switch takes, for either window manager: from the key until every window is where it belongs.
Add-Type @'
using System; using System.Collections.Generic; using System.Diagnostics; using System.Runtime.InteropServices; using System.Text; using System.Threading;
public static class Timing {
  [StructLayout(LayoutKind.Sequential)] struct RECT { public int L, T, R, B; }
  [StructLayout(LayoutKind.Sequential)] struct KI { public ushort vk, scan; public uint flags, time; public UIntPtr extra; }
  [StructLayout(LayoutKind.Explicit, Size = 40)] struct IN { [FieldOffset(0)] public uint type; [FieldOffset(8)] public KI k; }
  delegate bool Each(IntPtr h, IntPtr l);
  [DllImport("user32", SetLastError = true)] static extern uint SendInput(uint n, IN[] i, int size);
  [DllImport("user32")] static extern uint MapVirtualKeyW(uint c, uint t);
  [DllImport("user32")] static extern bool EnumWindows(Each f, IntPtr l);
  [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32")] static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("dwmapi")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int n);
  static IN Make(int vk, bool down) { return new IN { type = 1, k = new KI { vk = (ushort)vk, scan = (ushort)MapVirtualKeyW((uint)vk, 0), flags = down ? 0u : 2u } }; }
  static void Send(params IN[] i) { if (SendInput((uint)i.Length, i, 40) != i.Length) throw new Exception("SendInput " + Marshal.GetLastWin32Error()); }
  static Dictionary<IntPtr, bool> backdrops = new Dictionary<IntPtr, bool>();
  static bool IsBackdrop(IntPtr h) { bool is_; if (!backdrops.TryGetValue(h, out is_)) { var s = new StringBuilder(64); GetClassNameW(h, s, 64); backdrops[h] = is_ = s.ToString() == "noren-backdrop"; } return is_; }
  // Where each window is, or that it is out of sight: cloaked, or under Noren's backdrop.
  static string[] Look(long[] windows) {
    var at = new Dictionary<long, int>(); for (var i = 0; i < windows.Length; i++) at[windows[i]] = i;
    var all = new string[windows.Length]; var under = false;
    EnumWindows(delegate(IntPtr h, IntPtr l) {
      int i; if (!at.TryGetValue(h.ToInt64(), out i)) { if (!under && IsBackdrop(h) && IsWindowVisible(h)) under = true; return true; }
      int c; DwmGetWindowAttribute(h, 14, out c, 4); RECT r; GetWindowRect(h, out r);
      all[i] = under || c != 0 || !IsWindowVisible(h) ? "hidden" : r.L + "," + r.T + "," + r.R + "," + r.B; return true;
    }, IntPtr.Zero);
    return all;
  }
  // Watches these windows for this long. When the first and the last of them changed place, or came in sight or went out of it, in ms.
  public static double[] Still(long[] windows, int watch) {
    backdrops.Clear(); var w = Stopwatch.StartNew(); var last = Look(windows); double first = 0, done = 0;
    while (w.ElapsedMilliseconds < watch) { var now = Look(windows); var at = w.Elapsed.TotalMilliseconds; for (var i = 0; i < now.Length; i++) if (now[i] != last[i]) { done = at; if (first == 0) first = at; } last = now; Thread.Sleep(1); }
    return new[] { first, done };
  }
  // Caps Lock and a key. When the last of these windows came to where it then stayed, when the first one did, and when the window
  // in front was the one that stayed there, in ms from the key; how many of those coming are shown and of those going hidden; and
  // how long the look took that saw the last change: each time is at most that much too late; and when SendInput came back. The keys come from a thread of their
  // own, as SendInput returns only when the stand-in lets go of them, which is when the new window is in front.
  static volatile bool ready, go; static long sent, back;
  public static double[] Switch(int key, long[] coming, long[] going, int watch) {
    var windows = new List<long>(coming); windows.AddRange(going); var all = windows.ToArray(); backdrops.Clear();
    Send(Make(0x14, true)); Thread.Sleep(15); var w = Stopwatch.StartNew(); ready = go = false;
    var keys = new Thread(delegate() { ready = true; while (!go) { } Interlocked.Exchange(ref sent, w.ElapsedTicks); Send(Make(key, true), Make(key, false), Make(0x14, false)); Interlocked.Exchange(ref back, w.ElapsedTicks); });
    keys.Start(); while (!ready) Thread.Sleep(0);
    var last = Look(all); var front = GetForegroundWindow(); double done = 0, first = 0, focus = 0, before = 0, held = 0; var looks = 0; Interlocked.Exchange(ref sent, 0); go = true;
    while (Interlocked.Read(ref sent) == 0) { } var from = Interlocked.Read(ref sent) * 1000.0 / Stopwatch.Frequency;
    while (w.ElapsedMilliseconds < watch) {
      var now = Look(all); var at = w.Elapsed.TotalMilliseconds - from; looks++;
      for (var i = 0; i < all.Length; i++) if (now[i] != last[i]) { done = at; held = at - before; if (first == 0) first = at; }
      before = at; last = now; var f = GetForegroundWindow(); if (f != front) { front = f; focus = at; }
    }
    keys.Join(); int shown = 0, hidden = 0; for (var i = 0; i < all.Length; i++) if (i < coming.Length ? last[i] != "hidden" && last[i] != null : last[i] == "hidden") { if (i < coming.Length) shown++; else hidden++; }
    return new[] { done, first, focus, shown, hidden, (double)watch / looks, held, Interlocked.Read(ref back) * 1000.0 / Stopwatch.Frequency - from };
  }
}
'@
# How fast this PC is at this moment: the same piece of arithmetic nine times on one thread, and the middle one in ms.
Add-Type 'using System; using System.Diagnostics; public static class Yardstick { public static uint Kept; public static double Measure() { var all = new double[9]; for (var i = 0; i < 9; i++) { var w = Stopwatch.StartNew(); uint x = 1; for (var n = 0; n < 4000000; n++) { x ^= x << 13; x ^= x >> 17; x ^= x << 5; } Kept = x; all[i] = w.Elapsed.TotalMilliseconds; } Array.Sort(all); return all[4]; } }'
# Whether blocks of switches can be compared at all: not when the PC was a tenth faster in one of them than in another.
function Comparable($Sticks) { $m = $Sticks | Measure-Object -Maximum -Minimum; $said = ($Sticks | ForEach-Object { '{0:0.0}' -f $_ }) -join ', '; "$(if ($m.Maximum -le 1.1 * $m.Minimum) { 'comparable' } else { 'NOT COMPARABLE' }): the same arithmetic took $said ms" }
function Middle($Values) { $s = @($Values | Sort-Object); $s[[math]::Floor(($s.Count - 1) / 2)] }
function Say($Values) { $s = @($Values | Sort-Object); 'median {0:0.0}, from {1:0.0} to {2:0.0} ms, of {3}' -f (Middle $s), $s[0], $s[-1], $s.Count }
function Go([int]$To) { [Desk]::Request($hyprPipe, "dispatch hl.dsp.focus({ workspace = $To })") | Out-Null; Until 5 { (Workspace) -eq $To } | Out-Null; Start-Sleep -Milliseconds 700 }
