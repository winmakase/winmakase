// One set of eyes and hands for every scenario, and for a script on a real PC's desktop (tests/real/keys.ps1): what is on the screen, keys and clicks as a person's, and Hyprland's request pipe. The only sender there is.
using System; using System.Collections.Generic; using System.IO; using System.Runtime.InteropServices; using System.Security.Cryptography; using System.Text;
public static class Desk {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [StructLayout(LayoutKind.Sequential)] struct POINT { public int X, Y; }
  [StructLayout(LayoutKind.Sequential)] struct MONITORINFO { public int Size; public RECT Monitor, Work; public uint Flags; }
  delegate bool Each(IntPtr h, IntPtr l);
  [DllImport("user32")] static extern bool SetProcessDPIAware();
  [DllImport("user32")] static extern IntPtr MonitorFromPoint(POINT p, uint f);
  [DllImport("user32")] static extern bool GetMonitorInfoW(IntPtr m, ref MONITORINFO i);
  [DllImport("gdi32", CharSet = CharSet.Unicode)] public static extern int AddFontResourceW(string f);
  [DllImport("user32")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32")] public static extern bool SystemParametersInfoW(uint a, uint b, IntPtr c, uint d);
  [DllImport("user32")] public static extern void mouse_event(uint f, int x, int y, uint d, UIntPtr e);
  [DllImport("user32")] static extern IntPtr GetDC(IntPtr h);
  [DllImport("user32")] static extern int ReleaseDC(IntPtr h, IntPtr d);
  [DllImport("gdi32")] static extern uint GetPixel(IntPtr h, int x, int y);
  [DllImport("user32")] static extern bool EnumWindows(Each f, IntPtr l);
  [DllImport("user32")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32")] static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  [DllImport("user32")] static extern IntPtr WindowFromPoint(POINT p);
  [DllImport("user32")] static extern IntPtr GetAncestor(IntPtr h, uint f);
  [DllImport("user32", EntryPoint = "GetWindowLongPtrW")] static extern IntPtr GetStyle(IntPtr h, int i);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string t);
  [DllImport("user32")] static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, IntPtr l, uint f, uint ms, out IntPtr r);
  public class Win { public long Handle; public uint Process; public string Title, Class; public int X, Y, W, H; public long ExStyle; public bool Topmost, ClickThrough, Layered; }
  static Desk() { SetProcessDPIAware(); }
  [DllImport("user32")] static extern short GetKeyState(int key);
  [DllImport("user32")] static extern short GetAsyncKeyState(int key);
  [DllImport("user32")] static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
  [DllImport("user32")] static extern uint MapVirtualKeyW(uint code, uint how);
  // Whether a lock key's light is on. Asked in a thread of its own, as an old one may still have the state of when it last read a key.
  public static bool Light(int key) { var on = false; var t = new System.Threading.Thread(() => on = (GetKeyState(key) & 1) != 0); t.Start(); t.Join(); return on; }
  public static int[] Held() { var l = new List<int>(); for (var k = 1; k < 255; k++) if ((GetAsyncKeyState(k) & 0x8000) != 0) l.Add(k); return l.ToArray(); }
  // Only cmds-windows-has asks for these times. Sample after Super is down and format after the send.
  public static List<string> CtrlTrace;
  static void Key(int key, bool up) {
    var x = key == 0x90 || key == 0xA3 || key == 0xA5 || key == 0x5B || key == 0x5C || (key >= 0x21 && key <= 0x2E) ? 1u : 0u;
    var scan = (byte)MapVirtualKeyW((uint)key, 0);
    var slash = key == 0xBF && !up;
    var record = CtrlTrace != null && (slash || key == 0xA2 || key == 0xA3 || key == 0x11);
    var at = record ? DateTime.Now : default(DateTime);
    var left = record && slash && GetAsyncKeyState(0xA2) < 0;
    var right = record && slash && GetAsyncKeyState(0xA3) < 0;
    keybd_event((byte)key, scan, x | (up ? 2u : 0u), UIntPtr.Zero);
    if (record) CtrlTrace.Add(at.ToString("HH:mm:ss.fff") + (slash
      ? " before 0xBF left=" + left + " right=" + right
      : " rig Ctrl 0x" + key.ToString("X2") + (up ? " up" : " down")));
  }
  public static void Press(int key) { Key(key, false); System.Threading.Thread.Sleep(30); Key(key, true); System.Threading.Thread.Sleep(50); }
  public static void Hold(int key) { Key(key, false); }
  // Keys down in this order and up in reverse, each held as long as a hand holds it, through every hook on the machine.
  public static void Chord(int[] keys) { var n = 0; try { while (n < keys.Length) { Key(keys[n++], false); System.Threading.Thread.Sleep(60); } } finally { while (n-- > 0) Key(keys[n], true); } } // none stays down, whatever happens
  // Text in the way SendKeys has it written, "yes{ENTER}", "^c", "+(ab)", "{DOWN 3}", as a keyboard sends it: with scan codes, one key after the other, and nothing else done to Windows.
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern short VkKeyScanW(char c);
  static readonly Dictionary<string, int> named = new Dictionary<string, int> { {"BACKSPACE",8},{"BS",8},{"BKSP",8},{"TAB",9},{"ENTER",13},{"ESC",27},{"PGUP",33},{"PGDN",34},{"END",35},{"HOME",36},{"LEFT",37},{"UP",38},{"RIGHT",39},{"DOWN",40},{"INSERT",45},{"INS",45},{"DELETE",46},{"DEL",46} };
  static void Stroke(int key) { Key(key, false); System.Threading.Thread.Sleep(5); Key(key, true); System.Threading.Thread.Sleep(5); }
  static void Letter(char c) {
    var k = (int)VkKeyScanW(c); if (k == -1) throw new Exception("'" + c + "' is on no key of this keyboard"); var with = new List<int>();
    if ((k & 0x100) != 0) with.Add(0xA0); if ((k & 0x200) != 0) with.Add(0xA2); if ((k & 0x400) != 0) with.Add(0xA4); foreach (var w in with) Key(w, false); Stroke(k & 0xFF); foreach (var w in with) Key(w, true);
  }
  public static void Type(string s) { var i = 0; Type(s, ref i, false); }
  static void Type(string s, ref int i, bool inner) {
    var with = new List<int>();
    while (i < s.Length) {
      var c = s[i++]; if (c == ')' && inner) return;
      if (c == '+' || c == '^' || c == '%') { if (i == s.Length) throw new Exception("'" + s + "' ends with " + c); with.Add(c == '+' ? 0xA0 : c == '^' ? 0xA2 : 0xA4); Key(with[with.Count - 1], false); continue; }
      if (c == '(') Type(s, ref i, true); else if (c == '~') Stroke(13);
      else if (c == '{') {
        var e = i + 1 < s.Length ? s.IndexOf('}', i + 1) : -1; if (e < 0) throw new Exception("'" + s + "' has a { without its }"); var w = s.Substring(i, e - i).Split(' '); i = e + 1; int key, f = 0, n = w.Length > 1 ? int.Parse(w[1]) : 1; var name = w[0].ToUpperInvariant();
        if (!named.TryGetValue(name, out key) && name.Length > 1) { if (name[0] != 'F' || !int.TryParse(name.Substring(1), out f) || f < 1 || f > 16) throw new Exception("there is no key called " + w[0]); key = 0x6F + f; }
        while (n-- > 0) if (key != 0) Stroke(key); else Letter(w[0][0]);
      } else Letter(c);
      for (var m = with.Count - 1; m >= 0; m--) Key(with[m], true); with.Clear();
    }
  }
  public static void LetGo(int key) { if (key <= 6) { if (key != 3) mouse_event(key == 1 ? 4u : key == 2 ? 0x10u : key == 4 ? 0x40u : 0x100u, 0, 0, key == 5 ? 1u : key == 6 ? 2u : 0u, UIntPtr.Zero); } else Key(key, true); }
  // The same piece of arithmetic nine times over, about 10 ms each on a quiet PC: least, half and mean in ms. The least says how fast the processor is
  // right now, the mean also how much of it this thread gets.
  public static double[] Pace() {
    var t = new double[9]; uint x = 1; for (var n = 0; n < 9; n++) { var w = System.Diagnostics.Stopwatch.StartNew(); for (var i = 0; i < 7500000; i++) x = x * 1664525 + 1013904223; t[n] = w.Elapsed.TotalMilliseconds; }
    if (x == 7) System.Console.Write(""); double s = 0; foreach (var y in t) s += y; System.Array.Sort(t); return new[] { System.Math.Round(t[0], 1), System.Math.Round(t[4], 1), System.Math.Round(s / 9, 1) };
  }
  // The screen in here follows the PC's own: a KVM switch, a lock or a new monitor there sends every window in here WM_DISPLAYCHANGE, and all of them may lay
  // out anew. Each such moment, with the size after it, and whether the scenario has just said that it makes one itself (OwnChange).
  public class Change { public DateTime At; public string Size; public bool Own; }
  static readonly List<Change> changes = new List<Change>(); static long ownUntil;
  public static string Size() { var s = Screen()[0]; return (s.R - s.L) + "x" + (s.B - s.T); }
  public static void OwnChange() { System.Threading.Interlocked.Exchange(ref ownUntil, DateTime.UtcNow.AddSeconds(5).Ticks); }
  public static Change[] Changes() { lock (changes) return changes.ToArray(); }
  // Windows' own SystemEvents listens in a thread of its own only for somebody who asks from one like this.
  public static void WatchScreen() {
    var t = new System.Threading.Thread(delegate() { Microsoft.Win32.SystemEvents.DisplaySettingsChanged += delegate { var c = new Change { At = DateTime.Now, Size = Size(), Own = DateTime.UtcNow.Ticks < System.Threading.Interlocked.Read(ref ownUntil) }; lock (changes) changes.Add(c); }; });
    t.SetApartmentState(System.Threading.ApartmentState.MTA); t.Start(); t.Join();
  }
  public static RECT[] Screen() { var i = new MONITORINFO { Size = Marshal.SizeOf(typeof(MONITORINFO)) }; GetMonitorInfoW(MonitorFromPoint(new POINT(), 1), ref i); return new[] { i.Monitor, i.Work }; }
  public static int[] Pixel(int x, int y) { var d = GetDC(IntPtr.Zero); var p = GetPixel(d, x, y); ReleaseDC(IntPtr.Zero, d); return new[] { (int)(p & 255), (int)(p >> 8 & 255), (int)(p >> 16 & 255) }; }
  public static Win Describe(IntPtr h) {
    var w = new Win { Handle = h.ToInt64() }; RECT r; GetWindowRect(h, out r); GetWindowThreadProcessId(h, out w.Process);
    var t = new StringBuilder(200); GetWindowTextW(h, t, 200); w.Title = t.ToString(); t = new StringBuilder(200); GetClassNameW(h, t, 200); w.Class = t.ToString();
    w.X = r.L; w.Y = r.T; w.W = r.R - r.L; w.H = r.B - r.T; w.ExStyle = GetStyle(h, -20).ToInt64();
    w.Topmost = (w.ExStyle & 8) != 0; w.ClickThrough = (w.ExStyle & 0x20) != 0; w.Layered = (w.ExStyle & 0x80000) != 0; return w;
  }
  [DllImport("user32", SetLastError = true)] static extern IntPtr OpenInputDesktop(uint f, bool i, uint a);
  [DllImport("user32")] static extern bool CloseDesktop(IntPtr d);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern bool GetUserObjectInformationW(IntPtr h, int i, StringBuilder s, int n, out int l);
  // Which desktop has the keyboard and the screen: Default, unless the session is locked or has lost its display.
  public static string InputDesktop() { var d = OpenInputDesktop(0, false, 1); if (d == IntPtr.Zero) return "none (error " + Marshal.GetLastWin32Error() + ")"; var s = new StringBuilder(100); int l; GetUserObjectInformationW(d, 2, s, 200, out l); CloseDesktop(d); return s.ToString(); }
  // Milliseconds until a window's thread answers, or -1: tells a program that is stuck from one that ignored us.
  public static int Answers(long h, uint ms) { var w = System.Diagnostics.Stopwatch.StartNew(); IntPtr r; return SendMessageTimeoutW(new IntPtr(h), 0, IntPtr.Zero, IntPtr.Zero, 0, ms, out r) == IntPtr.Zero ? -1 : (int)w.ElapsedMilliseconds; }
  [DllImport("user32")] static extern bool RedrawWindow(IntPtr h, IntPtr r, IntPtr region, uint f);
  [DllImport("user32")] static extern bool GetUpdateRect(IntPtr h, IntPtr r, bool erase);
  [DllImport("user32")] static extern bool EnumChildWindows(IntPtr h, Each f, IntPtr l);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, StringBuilder l, uint f, uint ms, out IntPtr r);
  // A window's text box, or the window itself.
  static IntPtr Box(IntPtr h) { var box = h; EnumChildWindows(h, delegate(IntPtr c, IntPtr x) { var s = new StringBuilder(200); GetClassNameW(c, s, 200); if (s.ToString().IndexOf("EDIT", StringComparison.OrdinalIgnoreCase) < 0) return true; box = c; return false; }, IntPtr.Zero); return box; }
  // All of its text, however long, or null if it does not answer.
  public static string TextIn(long window, uint ms) {
    IntPtr n, r; var b = Box(new IntPtr(window)); if (SendMessageTimeoutW(b, 14, IntPtr.Zero, IntPtr.Zero, 2, ms, out n) == IntPtr.Zero) return null;
    var s = new StringBuilder(n.ToInt32() + 100); return SendMessageTimeoutW(b, 13, new IntPtr(s.Capacity), s, 2, ms, out r) == IntPtr.Zero ? null : s.ToString();
  }
  // The same once the window has read everything it was sent. A question from another program is answered before the keys that still wait, so a text that is asked for
  // at once can lack letters that are on their way. Windows has a window draw itself only when its thread has nothing else to read: so it is told to, and when it has,
  // the keys are read. Twice with the same text, 120 ms apart, for what a hook still holds back. Null if that did not come in time.
  public static string TextAfterAll(long window, int ms) {
    var w = System.Diagnostics.Stopwatch.StartNew(); var h = new IntPtr(window); string last = null; long since = 0;
    while (w.ElapsedMilliseconds < ms) {
      RedrawWindow(h, IntPtr.Zero, IntPtr.Zero, 0x81);
      while (Waits(h)) { if (w.ElapsedMilliseconds >= ms) return null; System.Threading.Thread.Sleep(2); }
      var t = TextIn(window, (uint)Math.Max(1, ms - w.ElapsedMilliseconds)); if (t == null) return null;
      if (t != last) { last = t; since = w.ElapsedMilliseconds; } else if (w.ElapsedMilliseconds - since >= 120) return t;
      System.Threading.Thread.Sleep(10);
    }
    return null;
  }
  static bool Waits(IntPtr h) { var any = GetUpdateRect(h, IntPtr.Zero, false); if (!any) EnumChildWindows(h, delegate(IntPtr c, IntPtr x) { any = GetUpdateRect(c, IntPtr.Zero, false); return !any; }, IntPtr.Zero); return any; }
  // Top of the stack first.
  public static Win[] Visible() { var l = new List<Win>(); EnumWindows(delegate(IntPtr h, IntPtr x) { if (IsWindowVisible(h)) l.Add(Describe(h)); return true; }, IntPtr.Zero); return l.ToArray(); }
  // What a window of the shell wants of the keyboard, by the mark that the shell puts on it for the window manager: 0 nothing, as the bar, the wallpaper and a card, 1 all of it, 2 and 3 on demand.
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr GetPropW(IntPtr h, string name);
  public static int WantsKeys(long h) { return (int)(GetPropW(new IntPtr(h), "winmakase-keyboard").ToInt64() & 3); }
  public static Win At(int x, int y) { return Describe(GetAncestor(WindowFromPoint(new POINT { X = x, Y = y }), 2)); }
  [DllImport("kernel32", CharSet = CharSet.Unicode, SetLastError = true)] static extern IntPtr CreateFileW(string n, uint a, uint s, IntPtr sa, uint d, uint f, IntPtr t);
  [DllImport("kernel32", CharSet = CharSet.Unicode)] static extern bool WaitNamedPipeW(string n, uint ms);
  // Where a program's file is, and nothing where Windows does not say. It asks for the right to know that and for no more (0x1000). PowerShell's own way, a process's Path,
  // opens the program with the right to read its memory, and that we do to nobody's.
  [DllImport("kernel32")] static extern IntPtr OpenProcess(uint rights, bool inherit, int id); [DllImport("kernel32")] static extern bool CloseHandle(IntPtr h);
  [DllImport("kernel32", CharSet = CharSet.Unicode)] static extern bool QueryFullProcessImageNameW(IntPtr h, uint how, StringBuilder to, ref int size);
  // Holds a program that a test started, so that its end and the code of that are known afterwards: the rights to wait for it, to ask, to end it and to let it stand still (0x800, port-audio and port-screens), and no other. The Handle of a process opens it
  // with every right there is, unless it kept the one it was started with, which Start-Process does not when the output goes into a file.
  public static System.Diagnostics.Process Keep(System.Diagnostics.Process p) {
    var all = System.Reflection.BindingFlags.Instance | System.Reflection.BindingFlags.NonPublic; var t = typeof(System.Diagnostics.Process); if ((bool)t.GetField("haveProcessHandle", all).GetValue(p)) return p;
    var h = OpenProcess(0x101801, false, p.Id); if (h != IntPtr.Zero) t.GetMethod("SetProcessHandle", all).Invoke(p, new object[] { new Microsoft.Win32.SafeHandles.SafeProcessHandle(h, true) }); return p;
  }
  public static string PathOf(int id) { var h = OpenProcess(0x1000, false, id); if (h == IntPtr.Zero) return ""; try { var n = 1024; var s = new StringBuilder(n); return QueryFullProcessImageNameW(h, 0, s, ref n) ? s.ToString() : ""; } finally { CloseHandle(h); } }
  // Asks Hyprland's request pipe without starting a program, so that a timing measures the shell and not hyprctl.
  public static string Request(string pipe, string q) {
    IntPtr h; for (var i = 0; (h = CreateFileW(pipe, 0xC0000000, 0, IntPtr.Zero, 3, 0, IntPtr.Zero)).ToInt64() == -1; i++) { var e = Marshal.GetLastWin32Error(); if (e != 231 || i > 20) return ""; WaitNamedPipeW(pipe, 250); }
    using (var f = new FileStream(new Microsoft.Win32.SafeHandles.SafeFileHandle(h, true), FileAccess.ReadWrite, 1)) {
      var b = Encoding.UTF8.GetBytes(q); f.Write(b, 0, b.Length); f.Flush(); var all = new MemoryStream(); b = new byte[8192];
      try { int n; while ((n = f.Read(b, 0, b.Length)) > 0) all.Write(b, 0, n); } catch (IOException) { } return Encoding.UTF8.GetString(all.ToArray());
    }
  }
  public static Dictionary<string, string> Hashes(string root) {
    var d = new Dictionary<string, string>(); using (var s = SHA256.Create()) foreach (var f in Directory.EnumerateFiles(root, "*", SearchOption.AllDirectories))
      d[f.Substring(root.Length + 1).Replace('\\', '/')] = BitConverter.ToString(s.ComputeHash(File.ReadAllBytes(f))).Replace("-", ""); return d;
  }
}
