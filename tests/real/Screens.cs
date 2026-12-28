// What Windows does with the monitors, and when: each message about them, and each change of a monitor's rectangle or of its space for windows, as a line with the time. And what a program can do to them. None of that is written
// into Windows' settings: Back brings what they say. For monitors.ps1.
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text; using System.Threading;
public static class Screens {
  [StructLayout(LayoutKind.Sequential)] struct RECT { public int L, T, R, B; }
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct MI { public int Size; public RECT All, Work; public uint Flags; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Device; }
  [StructLayout(LayoutKind.Sequential)] struct MSG { public IntPtr h; public uint m; public IntPtr w, l; public uint t; public int x, y; }
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct WC { public uint style; public Proc proc; public int a, b; public IntPtr inst, icon, cursor, brush; public string menu, name; }
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct DM {
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Name; public ushort Spec, Driver, Size, Extra; public uint Fields; public int X, Y; public uint Turned, Fixed; public short Color, Duplex, YRes, TT, Collate;
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Form; public ushort LogPixels; public uint Bits, W, H, Flags, Hz, r1, r2, r3, r4, r5, r6, r7, r8; }
  delegate IntPtr Proc(IntPtr h, uint m, IntPtr w, IntPtr l); delegate bool Each(IntPtr m, IntPtr dc, IntPtr r, IntPtr x);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern ushort RegisterClassW(ref WC c);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr CreateWindowExW(uint ex, string c, string n, uint s, int x, int y, int w, int h, IntPtr p, IntPtr m, IntPtr i, IntPtr l);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr DefWindowProcW(IntPtr h, uint m, IntPtr w, IntPtr l); [DllImport("user32")] static extern int GetMessageW(out MSG m, IntPtr h, uint a, uint b); [DllImport("user32")] static extern IntPtr DispatchMessageW(ref MSG m);
  [DllImport("user32")] static extern bool EnumDisplayMonitors(IntPtr dc, IntPtr r, Each f, IntPtr x); [DllImport("user32", CharSet = CharSet.Unicode)] static extern bool GetMonitorInfoW(IntPtr m, ref MI i);
  [DllImport("user32")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr c); [DllImport("user32")] static extern IntPtr RegisterPowerSettingNotification(IntPtr h, ref Guid g, uint f);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettingsExW(string d, ref DM m, IntPtr h, uint f, IntPtr l); [DllImport("user32", CharSet = CharSet.Unicode, EntryPoint = "ChangeDisplaySettingsExW")] static extern int AsWritten(string d, IntPtr m, IntPtr h, uint f, IntPtr l);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern bool EnumDisplaySettingsW(string d, int n, ref DM m);
  [DllImport("user32")] static extern int GetDisplayConfigBufferSizes(uint f, out uint paths, out uint modes); [DllImport("user32")] static extern int QueryDisplayConfig(uint f, ref uint paths, byte[] p, ref uint modes, byte[] m, IntPtr t); [DllImport("user32")] static extern int SetDisplayConfig(uint n, byte[] p, uint k, byte[] m, uint f);
  [DllImport("user32")] static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l); [DllImport("user32")] static extern void mouse_event(uint f, int x, int y, uint d, UIntPtr e); [DllImport("kernel32")] static extern uint SetThreadExecutionState(uint f);
  [DllImport("kernel32", CharSet = CharSet.Unicode, SetLastError = true)] static extern IntPtr CreateWaitableTimerW(IntPtr a, bool manual, string n); [DllImport("kernel32", SetLastError = true)] static extern bool SetWaitableTimer(IntPtr h, ref long due, int period, IntPtr f, IntPtr x, bool wake); [DllImport("kernel32")] static extern bool CloseHandle(IntPtr h);
  [DllImport("powrprof", SetLastError = true)] static extern bool SetSuspendState(bool hibernate, bool force, bool noWake);
  static readonly List<string> lines = new List<string>(); static Proc proc; static volatile string display = "?";
  static void Say(string what) { lock (lines) lines.Add(DateTime.Now.ToString("HH:mm:ss.fff") + " " + what); }
  public static int Count() { lock (lines) return lines.Count; }
  public static string[] Since(int n) { lock (lines) return lines.GetRange(n, lines.Count - n).ToArray(); }
  // 0 off, 1 on, 2 dimmed.
  public static string Display { get { return display; } }
  // This thread gets every monitor's own points from here on, whatever its scale.
  public static void Aware() { SetThreadDpiAwarenessContext(new IntPtr(-4)); }
  static string Place(RECT r) { return (r.R - r.L) + "x" + (r.B - r.T) + " at " + r.L + "," + r.T; }
  static string Now(bool work) {
    var all = new List<string>(); EnumDisplayMonitors(IntPtr.Zero, IntPtr.Zero, delegate(IntPtr m, IntPtr dc, IntPtr r, IntPtr x) { var i = new MI(); i.Size = Marshal.SizeOf(typeof(MI)); if (GetMonitorInfoW(m, ref i)) all.Add(Place(work ? i.Work : i.All)); return true; }, IntPtr.Zero);
    all.Sort(StringComparer.Ordinal); return all.Count == 0 ? "none" : string.Join(" ; ", all.ToArray());
  }
  static IntPtr Window(IntPtr h, uint m, IntPtr w, IntPtr l) {
    if (m == 0x7E) Say("message: the display changed, " + ((long)l & 0xffff) + "x" + ((long)l >> 16 & 0xffff));
    if (m == 0x1A) Say((long)w == 0x2F ? "message: a space for windows changed" : "message: a setting changed, " + (long)w);
    if (m == 0x219) Say("message: devices, 0x" + ((long)w).ToString("X"));
    if (m == 0x218) { if ((long)w == 0x8013) { display = Marshal.ReadInt32(l, 20).ToString(); Say("message: display power " + display); } else Say("message: power, 0x" + ((long)w).ToString("X")); }
    return DefWindowProcW(h, m, w, l);
  }
  public static void Watch() {
    var ready = new ManualResetEvent(false);
    var t = new Thread(delegate() {
      Aware(); proc = Window; var c = new WC { proc = proc, name = "ScreensWatch" }; RegisterClassW(ref c); var h = CreateWindowExW(0, c.name, "", 0x80000000, 0, 0, 0, 0, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero);
      var g = new Guid("6fe69556-704a-47a0-8f24-c28d936fda47"); RegisterPowerSettingNotification(h, ref g, 0); ready.Set(); MSG m; while (GetMessageW(out m, IntPtr.Zero, 0, 0) > 0) DispatchMessageW(ref m); });
    t.IsBackground = true; t.Priority = ThreadPriority.Highest; t.Start(); ready.WaitOne();
    // Windows says nothing when it is through, so what it has is looked at all the time.
    var p = new Thread(delegate() { Aware(); string all = "", work = ""; while (true) { var a = Now(false); if (a != all) { all = a; Say("monitors: " + a); } var b = Now(true); if (b != work) { work = b; Say("for windows: " + b); } Thread.Sleep(4); } });
    p.IsBackground = true; p.Priority = ThreadPriority.Highest; p.Start();
  }
  // When Windows has not only the rectangle of each monitor but also what it is, asked in the way our window manager asks: its adapter, the monitor in use on that, and the description it keeps of it. A line for each
  // change and for each answer that took over 100 ms. No name is written down.
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct DD { public int Size; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Name; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string Text; public uint State; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string Id; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string Key; }
  [StructLayout(LayoutKind.Sequential)] struct PK { public Guid Set; public uint Id; }
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern bool EnumDisplayDevicesW(string of, uint at, ref DD d, uint f); [DllImport("cfgmgr32", CharSet = CharSet.Unicode)] static extern int CM_Get_Device_Interface_PropertyW(string i, ref PK k, out uint kind, byte[] to, ref uint size, uint f);
  [DllImport("cfgmgr32", CharSet = CharSet.Unicode)] static extern int CM_Locate_DevNodeW(out uint d, byte[] id, uint f); [DllImport("cfgmgr32")] static extern int CM_Open_DevNode_Key(uint d, uint may, uint profile, uint how, out IntPtr key, uint f);
  [DllImport("advapi32", CharSet = CharSet.Unicode)] static extern int RegQueryValueExW(IntPtr k, string n, IntPtr r, IntPtr kind, byte[] to, ref int size); [DllImport("advapi32")] static extern int RegCloseKey(IntPtr k);
  static bool Described(string i) {
    var k = new PK { Set = new Guid("78c34fc8-104a-4aca-9ea4-524d52996e57"), Id = 256 }; uint kind, d, size = 512; var id = new byte[514]; IntPtr key; if (CM_Get_Device_Interface_PropertyW(i, ref k, out kind, id, ref size, 0) != 0 || CM_Locate_DevNodeW(out d, id, 0) != 0 || CM_Open_DevNode_Key(d, 1, 0, 1, out key, 0) != 0) return false;
    var to = new byte[1024]; var n = to.Length; var r = RegQueryValueExW(key, "EDID", IntPtr.Zero, IntPtr.Zero, to, ref n); RegCloseKey(key); return r == 0 && n >= 128;
  }
  static string What() {
    var names = new List<string>(); EnumDisplayMonitors(IntPtr.Zero, IntPtr.Zero, delegate(IntPtr m, IntPtr dc, IntPtr r, IntPtr x) { var i = new MI(); i.Size = Marshal.SizeOf(typeof(MI)); if (GetMonitorInfoW(m, ref i)) names.Add(i.Device); return true; }, IntPtr.Zero); int on = 0, use = 0, known = 0;
    foreach (var name in names) for (uint a = 0; ; a++) {
      var d = new DD(); d.Size = Marshal.SizeOf(typeof(DD)); if (!EnumDisplayDevicesW(null, a, ref d, 0)) break; if (d.Name != name) continue; on++;
      for (uint c = 0; ; c++) { var e = new DD(); e.Size = Marshal.SizeOf(typeof(DD)); if (!EnumDisplayDevicesW(name, c, ref e, 1)) break; if ((e.State & 1) == 0) continue; use++; if (Described(e.Id)) known++; break; } break; }
    return names.Count + " monitors, " + on + " on an adapter, " + use + " in use, " + known + " described";
  }
  public static void Names() {
    var t = new Thread(delegate() { Aware(); var last = ""; var w = new System.Diagnostics.Stopwatch(); while (true) { var at = DateTime.Now; w.Restart(); var now = What(); var ms = w.ElapsedMilliseconds; if (now != last || ms > 100) { last = now; Say("names: " + now + ", asked at " + at.ToString("HH:mm:ss.fff") + ", took " + ms + " ms"); } Thread.Sleep(10); } });
    t.IsBackground = true; t.Priority = ThreadPriority.Highest; t.Start();
  }
  // A sign on the main monitor for somebody beside the PC, in front of all and without the keyboard. Empty takes it away.
  [DllImport("gdi32", CharSet = CharSet.Unicode)] static extern IntPtr CreateFontW(int h, int w, int e, int o, int weight, uint i, uint u, uint s, uint set, uint p, uint c, uint q, uint f, string name); [DllImport("user32")] static extern IntPtr SendMessageW(IntPtr h, uint m, IntPtr w, IntPtr l); [DllImport("user32")] static extern int GetSystemMetrics(int n);
  static IntPtr sign; public static void Sign(string what) {
    var old = sign; sign = IntPtr.Zero; if (old != IntPtr.Zero) PostMessageW(old, 0x10, IntPtr.Zero, IntPtr.Zero); if (string.IsNullOrEmpty(what)) return; var ready = new ManualResetEvent(false);
    var t = new Thread(delegate() { Aware(); int w = GetSystemMetrics(0), h = GetSystemMetrics(1), high = h / 40, tall = high * (2 + 2 * what.Split('\n').Length);
      var it = CreateWindowExW(0x08000088, "Static", "\n" + what, 0x90800001, w / 5, (h - tall) / 2, 3 * w / 5, tall, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero); SendMessageW(it, 0x30, CreateFontW(-high, 0, 0, 0, 600, 0, 0, 0, 1, 0, 0, 5, 0, "Segoe UI"), new IntPtr(1)); sign = it; ready.Set();
      MSG m; while (IsWindow(it) && GetMessageW(out m, IntPtr.Zero, 0, 0) > 0) DispatchMessageW(ref m); });
    t.IsBackground = true; t.Start(); ready.WaitOne(3000);
  }
  [DllImport("user32")] static extern bool IsWindow(IntPtr h);
  // What somebody does with the KVM's button, as far as software can: after four seconds these monitors go, x and y of each, and ten seconds later they are back.
  public static void Rehearse(int[] at) {
    var t = new Thread(delegate() { try { Thread.Sleep(4000); for (var i = 0; i + 1 < at.Length; i += 2) Unplug(at[i], at[i + 1]); Thread.Sleep(10000); Again(); } catch (Exception e) { Say("STOPPED: the rehearsal, " + e.Message); } }); t.IsBackground = true; t.Start();
  }
  public static void Dark() { Say("DONE: display power off"); SetThreadExecutionState(0x80000000); PostMessageW(new IntPtr(0xFFFF), 0x112, new IntPtr(0xF170), new IntPtr(2)); }
  public static void Light() { Say("DONE: display power on"); SetThreadExecutionState(0x80000003); mouse_event(1, 1, 0, 0, UIntPtr.Zero); mouse_event(1, -1, 0, 0, UIntPtr.Zero); }
  public static void LetRest() { SetThreadExecutionState(0x80000000); }
  // The PC sleeps and wakes by itself after so long. It comes back here when it is awake.
  public static string Sleep(int seconds) {
    var h = CreateWaitableTimerW(IntPtr.Zero, true, null); long due = -10000000L * seconds; if (!SetWaitableTimer(h, ref due, 0, IntPtr.Zero, IntPtr.Zero, true)) return "no timer, error " + Marshal.GetLastWin32Error(); if (Marshal.GetLastWin32Error() == 50) return "this PC wakes by no timer";
    Say("DONE: sleep"); SetThreadExecutionState(0x80000000); var ok = SetSuspendState(false, false, false); var e = Marshal.GetLastWin32Error(); Say("DONE: awake"); CloseHandle(h); Light(); return ok ? "" : "it does not sleep, error " + e;
  }
  static string DeviceAt(int x, int y) { string d = null; EnumDisplayMonitors(IntPtr.Zero, IntPtr.Zero, delegate(IntPtr m, IntPtr dc, IntPtr r, IntPtr p) { var i = new MI(); i.Size = Marshal.SizeOf(typeof(MI)); if (GetMonitorInfoW(m, ref i) && i.All.L == x && i.All.T == y) d = i.Device; return true; }, IntPtr.Zero); return d; }
  static DM Has(string d) { var m = new DM(); m.Size = (ushort)Marshal.SizeOf(typeof(DM)); if (!EnumDisplaySettingsW(d, -1, ref m)) throw new Exception("what the monitor has can't be read"); return m; }
  static void Good(int r) { if (r != 0) throw new Exception("STOPPED: Windows does not do that to the monitor, " + r); }
  // The next smaller size of the same shape that the monitor at x, y has, or else the next smaller one.
  public static string Smaller(int x, int y) {
    var d = DeviceAt(x, y); var has = Has(d); DM best = new DM(); var found = false; var shape = false;
    for (var n = 0; ; n++) { var m = new DM(); m.Size = (ushort)Marshal.SizeOf(typeof(DM)); if (!EnumDisplaySettingsW(d, n, ref m)) break; if (m.W >= has.W || m.H >= has.H || m.Bits != has.Bits || m.H < 720) continue; var same = m.W * has.H == m.H * has.W; if (!found || same && !shape || same == shape && m.W * m.H > best.W * best.H) { best = m; found = true; shape = same; } }
    if (!found) throw new Exception("STOPPED: the monitor has no smaller size"); best.Fields = 0x180000; Say("DONE: a monitor from " + has.W + "x" + has.H + " to " + best.W + "x" + best.H); Good(ChangeDisplaySettingsExW(d, ref best, IntPtr.Zero, 0, IntPtr.Zero)); return best.W + "x" + best.H;
  }
  public static void Turn(int x, int y) {
    var d = DeviceAt(x, y); var m = Has(d); m.Turned = m.Turned == 0 ? 1u : 0u; var w = m.W; m.W = m.H; m.H = w; m.Fields = 0x180080; Say("DONE: a monitor turned, " + m.W + "x" + m.H); Good(ChangeDisplaySettingsExW(d, ref m, IntPtr.Zero, 0, IntPtr.Zero));
  }
  // The monitor whose picture begins at x, y goes, as if it were unplugged, by a layout that has only the others. A path is 72 bytes with the number of its picture's mode at 12, a mode 64 with the place at 28.
  public static void Unplug(int x, int y) {
    uint n, k; Good(GetDisplayConfigBufferSizes(2, out n, out k)); var p = new byte[72 * n]; var m = new byte[64 * k]; Good(QueryDisplayConfig(2, ref n, p, ref k, m, IntPtr.Zero)); var stay = new List<byte>(); uint left = 0;
    for (var i = 0; i < n; i++) { var mode = BitConverter.ToInt32(p, 72 * i + 12); if (BitConverter.ToInt32(m, 64 * mode + 28) == x && BitConverter.ToInt32(m, 64 * mode + 32) == y) continue; for (var b = 0; b < 72; b++) stay.Add(p[72 * i + b]); left++; }
    if (left != n - 1) throw new Exception("STOPPED: " + (n - left) + " monitors lie at " + x + "," + y); Say("DONE: a monitor unplugged"); Good(SetDisplayConfig(left, stay.ToArray(), k, m, 0x4A0));
  }
  // What there is now is kept, and a layout is made from it: for each monitor that is to be there its place x, y as kept, the place it gets, and its size, 0 for its own. With another size it lies flat, as a monitor does that Windows doesn't know yet.
  static byte[] keptPaths, keptModes; static uint keptN, keptK;
  public static void Keep() { uint n, k; Good(GetDisplayConfigBufferSizes(2, out n, out k)); var p = new byte[72 * n]; var m = new byte[64 * k]; Good(QueryDisplayConfig(2, ref n, p, ref k, m, IntPtr.Zero)); keptPaths = p; keptModes = m; keptN = n; keptK = k; }
  static void Put(byte[] to, int at, int what) { Buffer.BlockCopy(BitConverter.GetBytes(what), 0, to, at, 4); }
  public static void Lay(int[] how) {
    var m = (byte[])keptModes.Clone(); var paths = new List<byte>(); uint n = 0;
    for (var h = 0; h + 5 < how.Length; h += 6) for (var i = 0; i < keptN; i++) {
      var p = new byte[72]; Buffer.BlockCopy(keptPaths, 72 * i, p, 0, 72); var mode = 64 * BitConverter.ToInt32(p, 12); if (BitConverter.ToInt32(keptModes, mode + 28) != how[h] || BitConverter.ToInt32(keptModes, mode + 32) != how[h + 1]) continue;
      Put(m, mode + 28, how[h + 2]); Put(m, mode + 32, how[h + 3]); if (how[h + 4] > 0) { Put(m, mode + 16, how[h + 4]); Put(m, mode + 20, how[h + 5]); Put(p, 40, 1); } paths.AddRange(p); n++;
    }
    if (n != how.Length / 6) throw new Exception("STOPPED: only " + n + " of the monitors are there"); Say("DONE: a layout of " + n); Good(SetDisplayConfig(n, paths.ToArray(), keptK, m, 0x4A0));
  }
  // Whether the shell answers: every 50 ms a message that asks nothing goes to one of its thread's windows, as a key or a click would have to wait for the same thread. Each wait of 100 ms or more is kept, with its beginning.
  [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p); delegate bool EachWindow(IntPtr h, IntPtr l); [DllImport("user32")] static extern bool EnumThreadWindows(uint t, EachWindow f, IntPtr l); [DllImport("user32", SetLastError = true)] static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, IntPtr l, uint f, uint ms, out IntPtr r);
  static readonly List<string> waits = new List<string>(); static volatile bool asks;
  public static uint ThreadOf(long h) { uint p; return GetWindowThreadProcessId(new IntPtr(h), out p); }
  public static void AskShell(uint thread) {
    lock (waits) waits.Clear(); asks = true; var t = new Thread(delegate() { while (asks) {
      var at = DateTime.Now; var w = System.Diagnostics.Stopwatch.StartNew(); var good = false;
      while (asks && !good && w.ElapsedMilliseconds < 60000) { IntPtr one = IntPtr.Zero; EnumThreadWindows(thread, delegate(IntPtr h, IntPtr l) { one = h; return false; }, IntPtr.Zero); IntPtr r; good = one != IntPtr.Zero && SendMessageTimeoutW(one, 0, IntPtr.Zero, IntPtr.Zero, 0, 30000, out r) != IntPtr.Zero; if (!good) Thread.Sleep(5); }
      if (w.ElapsedMilliseconds >= 100 || !good) lock (waits) waits.Add(at.ToString("HH:mm:ss.fff") + " " + w.ElapsedMilliseconds + (good ? "" : " no answer")); Thread.Sleep(50); } }); t.IsBackground = true; t.Start();
  }
  public static string[] AskedShell() { asks = false; Thread.Sleep(80); lock (waits) return waits.ToArray(); }
  // The way back by itself in a moment, so that whoever waits for its first word sees it as with the real button: first a layout by Lay, if there is one, then all of them.
  public static void BackSoon(int[] first, int ms) {
    var t = new Thread(delegate() { try { Thread.Sleep(500); var w = System.Diagnostics.Stopwatch.StartNew(); if (first != null && first.Length > 0) { Lay(first); while (w.ElapsedMilliseconds < ms) Thread.Sleep(5); } Again(); } catch (Exception e) { Say("STOPPED: the way back, " + e.Message); } }); t.IsBackground = true; t.Start();
  }
  // As Windows' settings say: in one step, as when a cable is put in again, and with everything that may help, for the end.
  public static void Again() { Say("DONE: as it was"); Good(SetDisplayConfig(0, null, 0, null, 0x8F)); }
  public static void Back() { Say("DONE: as it was"); AsWritten(null, IntPtr.Zero, IntPtr.Zero, 0, IntPtr.Zero); Good(SetDisplayConfig(0, null, 0, null, 0x8F)); }
}
