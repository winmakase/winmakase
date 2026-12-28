// Who has the keyboard, and programs that take it without anybody seeing them.
using System; using System.Collections.Generic; using System.Diagnostics; using System.IO; using System.Runtime.InteropServices; using System.Text; using System.Threading;
public static class Keyboard {
  [StructLayout(LayoutKind.Sequential)] struct RECT { public int L, T, R, B; }
  [StructLayout(LayoutKind.Sequential)] struct MSG { public IntPtr H; public uint M; public IntPtr W, L; public uint T; public int X, Y; }
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct SI { public int cb; public string r, desk, title; public int x, y, w, h, cx, cy, fill, flags; public short show, r2; public IntPtr r3, i, o, e; }
  [StructLayout(LayoutKind.Sequential)] struct PI { public IntPtr P, T; public int Pid, Tid; }
  delegate void Hook(IntPtr h, uint e, IntPtr w, int o, int c, uint t, uint ms);
  [DllImport("user32")] static extern IntPtr SetWinEventHook(uint a, uint b, IntPtr m, Hook f, uint p, uint t, uint fl);
  [DllImport("user32")] static extern bool PeekMessageW(out MSG m, IntPtr h, uint a, uint b, uint r);
  [DllImport("user32")] static extern IntPtr DispatchMessageW(ref MSG m);
  [DllImport("user32")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int hh, bool paint);
  [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32")] static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr CreateWindowExW(uint ex, string c, string t, uint st, int x, int y, int w, int h, IntPtr p, IntPtr m, IntPtr i, IntPtr l);
  [DllImport("user32")] static extern bool DestroyWindow(IntPtr h);
  [DllImport("user32")] static extern bool ShowWindow(IntPtr h, int n);
  [DllImport("user32")] static extern void mouse_event(uint f, int x, int y, uint d, UIntPtr e);
  [DllImport("dwmapi")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int n);
  [DllImport("dwmapi")] static extern int DwmSetWindowAttribute(IntPtr h, int a, ref int v, int n);
  [DllImport("winmm")] static extern uint timeBeginPeriod(uint n);
  [DllImport("kernel32", CharSet = CharSet.Unicode, SetLastError = true)] static extern bool CreateProcessW(string a, StringBuilder c, IntPtr p, IntPtr t, bool i, uint f, IntPtr e, string d, ref SI s, out PI o);
  [DllImport("kernel32")] static extern bool CloseHandle(IntPtr h);
  // How often a window that is hidden or cloaked got the keyboard.
  public static int Unseen;
  static bool Hidden(IntPtr h) { int c; return h != IntPtr.Zero && (!IsWindowVisible(h) || DwmGetWindowAttribute(h, 14, out c, 4) == 0 && c != 0); }
  static StreamWriter to; static Hook hook; static readonly object door = new object();
  public static string Describe(IntPtr h) {
    if (h == IntPtr.Zero) return "nobody"; var s = new StringBuilder(200); GetClassNameW(h, s, 200); uint p; GetWindowThreadProcessId(h, out p); int c; if (DwmGetWindowAttribute(h, 14, out c, 4) != 0) c = -1; RECT r; GetWindowRect(h, out r);
    var name = "?"; try { using (var q = Process.GetProcessById((int)p)) name = q.ProcessName; } catch { }
    return h + " " + name + " [" + s + "] visible " + IsWindowVisible(h) + " cloaked " + c + " " + (r.R - r.L) + "x" + (r.B - r.T);
  }
  static readonly List<KeyValuePair<DateTime, string>> holders = new List<KeyValuePair<DateTime, string>>();
  public static void Say(string what) { lock (door) { if (to != null) to.WriteLine(DateTime.Now.ToString("HH:mm:ss.fff") + " " + what); if (what.StartsWith("seen: ")) holders.Add(new KeyValuePair<DateTime, string>(DateTime.Now, what.Substring(6))); } }
  // Who had the keyboard at that time, and who after it for so many ms.
  public static string Held(DateTime at, int ms) {
    string first = "nobody known"; var then = new List<string>();
    lock (door) foreach (var h in holders) { var p = h.Value.Split(' '); var name = p.Length > 2 ? p[1] + " " + p[2] : h.Value; if (h.Key <= at) first = name; else if ((h.Key - at).TotalMilliseconds <= ms) then.Add("+" + (int)(h.Key - at).TotalMilliseconds + " " + name); }
    return first + (then.Count > 0 ? ", " + string.Join(", ", then.ToArray()) : "");
  }
  delegate bool Each(IntPtr h, IntPtr l);
  [DllImport("user32")] static extern bool EnumWindows(Each e, IntPtr l);
  // How many console windows there are, also hidden ones.
  public static int Consoles() { var n = 0; EnumWindows(delegate(IntPtr h, IntPtr l) { var s = new StringBuilder(64); GetClassNameW(h, s, 64); if (s.ToString() == "ConsoleWindowClass") n++; return true; }, IntPtr.Zero); return n; }
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowExW(IntPtr p, IntPtr after, string c, string t);
  // The notices of Windows that are on the screen. EnumWindows doesn't tell of them, as they are above the desktop's own windows.
  public static string[] Notices() {
    var l = new List<string>(); var h = IntPtr.Zero;
    while ((h = FindWindowExW(IntPtr.Zero, h, "Windows.UI.Core.CoreWindow", null)) != IntPtr.Zero) { if (Hidden(h)) continue; var d = Describe(h); if (d.Contains(" ShellExperienceHost ")) l.Add(d); }
    return l.ToArray();
  }
  // Writes down every change of the window that has the keyboard, as told and as seen.
  public static void Watch(string path) {
    to = new StreamWriter(path) { AutoFlush = true };
    new Thread(delegate() {
      timeBeginPeriod(1); hook = delegate(IntPtr k, uint e, IntPtr w, int o, int c, uint t, uint ms) { if (Hidden(w)) Unseen++; Say("told " + unchecked((uint)Environment.TickCount - ms) + " ms ago: " + Describe(w)); };
      SetWinEventHook(3, 3, IntPtr.Zero, hook, 0, 0, 0); var last = new IntPtr(-1);
      while (true) { MSG m; while (PeekMessageW(out m, IntPtr.Zero, 0, 0, 1)) DispatchMessageW(ref m); var h = GetForegroundWindow(); if (h != last) { last = h; Say("seen: " + Describe(h)); } Thread.Sleep(1); }
    }) { IsBackground = true }.Start();
  }
  [DllImport("user32")] static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  public static void AltTab() { foreach (var k in new byte[] { 0x12, 9 }) { keybd_event(k, 0, 0, UIntPtr.Zero); Thread.Sleep(40); } Thread.Sleep(150); foreach (var k in new byte[] { 9, 0x12 }) { keybd_event(k, 0, 2, UIntPtr.Zero); Thread.Sleep(40); } }
  // Windows lets the program with the last input event take the keyboard.
  public static void Nudge() { mouse_event(1, 0, 0, 0, UIntPtr.Zero); }
  public static int Start(string line, int show, bool nudge) {
    var s = new SI { flags = 1, show = (short)show }; s.cb = Marshal.SizeOf(typeof(SI)); PI o; if (nudge) Nudge();
    if (!CreateProcessW(null, new StringBuilder(line), IntPtr.Zero, IntPtr.Zero, false, 0x10, IntPtr.Zero, null, ref s, out o)) return -Marshal.GetLastWin32Error();
    CloseHandle(o.P); CloseHandle(o.T); return o.Pid;
  }
  // An ordinary window that takes the keyboard whenever another has it.
  public static Thread Stubborn(int ms) {
    var t = new Thread(delegate() {
      var h = CreateWindowExW(0, "Static", "again and again", 0x00CF0000, 300, 300, 400, 300, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero); ShowWindow(h, 8); var w = Stopwatch.StartNew(); MSG m;
      while (w.ElapsedMilliseconds < ms) { while (PeekMessageW(out m, IntPtr.Zero, 0, 0, 1)) DispatchMessageW(ref m); if (GetForegroundWindow() != h) { Nudge(); SetForegroundWindow(h); } Thread.Sleep(1); }
      DestroyWindow(h);
    }); t.Start(); return t;
  }
  // A window that is there and not drawn, takes the keyboard once and stays for so many milliseconds. When it goes Windows gives the keyboard to another.
  public static volatile bool Holding;
  public static Thread Cloaked(int ms) {
    var t = new Thread(delegate() {
      var h = CreateWindowExW(0, "Static", "", 0x80000000, 300, 300, 400, 300, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero); var on = 1; DwmSetWindowAttribute(h, 13, ref on, 4);
      Holding = true; Nudge(); ShowWindow(h, 5); SetForegroundWindow(h); var w = Stopwatch.StartNew(); MSG m;
      while (w.ElapsedMilliseconds < ms) { while (PeekMessageW(out m, IntPtr.Zero, 0, 0, 1)) DispatchMessageW(ref m); Thread.Sleep(1); }
      Holding = false; DestroyWindow(h);
    }); t.Start(); return t;
  }
}
