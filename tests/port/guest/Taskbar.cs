using System; using System.Runtime.InteropServices; using System.Text; using System.Threading;
// Asks Windows for the taskbar as other programs do, each time in a process of its own.
static class Taskbar {
  [ComImport, Guid("ea1afb91-9e28-4b86-90e9-9e9f8a5eefaf"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface List3 {
    [PreserveSig] int HrInit(); [PreserveSig] int AddTab(IntPtr h); [PreserveSig] int DeleteTab(IntPtr h); [PreserveSig] int ActivateTab(IntPtr h); [PreserveSig] int SetActiveAlt(IntPtr h);
    [PreserveSig] int MarkFullscreenWindow(IntPtr h, bool f); [PreserveSig] int SetProgressValue(IntPtr h, ulong d, ulong t); [PreserveSig] int SetProgressState(IntPtr h, int f); }
  [ComImport, Guid("56fdf344-fd6d-11d0-958a-006097c9a090")] class ListObject { }
  [StructLayout(LayoutKind.Sequential)] struct RECT { public int l, t, r, b; public override string ToString() { return l + "," + t + "," + r + "," + b; } }
  [StructLayout(LayoutKind.Sequential)] struct ABD { public int size; public IntPtr h; public uint msg, edge; public RECT rc; public IntPtr l; }
  [DllImport("shell32")] static extern UIntPtr SHAppBarMessage(uint m, ref ABD d);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowExW(IntPtr p, IntPtr a, string c, string n);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr GetPropW(IntPtr h, string n);
  [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  [DllImport("user32")] static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32")] static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32")] static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32", SetLastError = true)] static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int g, uint f);
  delegate IntPtr Proc(IntPtr h, uint m, IntPtr w, IntPtr l);
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct WC { public uint style; public Proc proc; public int a, b; public IntPtr inst, icon, cursor, brush; public string menu, name; }
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern ushort RegisterClassW(ref WC c);
  [DllImport("user32", CharSet = CharSet.Unicode, SetLastError = true)] static extern IntPtr CreateWindowExW(uint ex, string c, string n, uint s, int x, int y, int w, int g, IntPtr p, IntPtr m, IntPtr i, IntPtr l);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr DefWindowProcW(IntPtr h, uint m, IntPtr w, IntPtr l);
  static readonly Proc Default = DefWindowProcW;
  // Puts a tray's window in front of all others, and says how long it was the first that a program finds.
  static void Front(IntPtr h) {
    var done = SetWindowPos(h, (IntPtr)(-1), 0, 0, 0, 0, 0x13); if (!done) { Console.WriteLine("not put in front, window {0}, error {1}", h, Marshal.GetLastWin32Error()); return; } var t = System.Diagnostics.Stopwatch.StartNew(); var looks = 0;
    while (t.Elapsed.TotalSeconds < 3) { looks++; if (FindWindowExW(IntPtr.Zero, IntPtr.Zero, "Shell_TrayWnd", null) != h) { Console.WriteLine("first for {0:0.0} ms, {1} looks, all: {2}, then {3}", t.Elapsed.TotalMilliseconds, looks, All(), Owner(FindWindowExW(IntPtr.Zero, IntPtr.Zero, "Shell_TrayWnd", null))); return; } System.Windows.Forms.Application.DoEvents(); }
    Console.WriteLine("still first after 3 s");
  }
  static IntPtr Another() { var c = new WC { proc = Default, name = "Shell_TrayWnd" }; RegisterClassW(ref c); return CreateWindowExW(0x88, "Shell_TrayWnd", null, 0x80000000, 0, 0, 0, 0, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero); }
  [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("kernel32")] static extern IntPtr GetConsoleWindow();
  static string Owner(IntPtr h) { uint p; GetWindowThreadProcessId(h, out p); try { return System.Diagnostics.Process.GetProcessById((int)p).ProcessName; } catch { return "none"; } }
  // Who has a tray's window, the first that a program finds first, and whether it is on top of ordinary windows.
  static string All() { var said = ""; var h = IntPtr.Zero; while ((h = FindWindowExW(IntPtr.Zero, h, "Shell_TrayWnd", null)) != IntPtr.Zero) said += (said == "" ? "" : ", ") + Owner(h) + " " + h + ((GetWindowLongW(h, -20) & 8) != 0 ? " topmost" : ""); return said; }
  [DllImport("user32")] static extern int GetWindowLongW(IntPtr h, int i);
  static IntPtr Explorer() { var h = IntPtr.Zero; while ((h = FindWindowExW(IntPtr.Zero, h, "Shell_TrayWnd", null)) != IntPtr.Zero) if (Owner(h) == "explorer") return h; return IntPtr.Zero; }
  // A bar of another program on an edge of the screen, for so many seconds. As Windows' documentation has it, it takes its place again when Explorer
  // says that places have changed.
  class Bar : System.Windows.Forms.Form {
    public uint Edge; bool taken;
    public void Take(string why) {
      var s = System.Windows.Forms.SystemInformation.PrimaryMonitorSize; var d = new ABD(); d.size = Marshal.SizeOf(d); d.h = Handle; d.msg = 0x8123; d.edge = Edge; if (!taken) { SHAppBarMessage(0, ref d); taken = true; }
      d.rc.r = Edge == 0 ? 60 : s.Width; d.rc.b = Edge == 1 ? 60 : s.Height; if (Edge == 2) d.rc.l = s.Width - 60; if (Edge == 3) d.rc.t = s.Height - 60; var asked = d.rc.ToString();
      SHAppBarMessage(2, ref d); var free = d.rc.ToString(); if (Edge == 0) d.rc.r = d.rc.l + 60; if (Edge == 1) d.rc.b = d.rc.t + 60; if (Edge == 2) d.rc.l = d.rc.r - 60; if (Edge == 3) d.rc.t = d.rc.b - 60;
      SHAppBarMessage(3, ref d); Bounds = System.Drawing.Rectangle.FromLTRB(d.rc.l, d.rc.t, d.rc.r, d.rc.b); Console.WriteLine("{0}: asked {1}, free {2}, set {3}", why, asked, free, d.rc);
    }
    public void Leave() { var d = new ABD(); d.size = Marshal.SizeOf(d); d.h = Handle; SHAppBarMessage(1, ref d); }
    protected override void WndProc(ref System.Windows.Forms.Message m) { if (m.Msg == 0x8123 && taken && (int)m.WParam == 1) Take("again"); base.WndProc(ref m); }
  }
  static void Edge(uint edge, int seconds) {
    var bar = new Bar { Edge = edge, FormBorderStyle = System.Windows.Forms.FormBorderStyle.None, ShowInTaskbar = false, TopMost = true, StartPosition = System.Windows.Forms.FormStartPosition.Manual, BackColor = System.Drawing.Color.Purple };
    bar.Take("first"); bar.Show(); var t = System.Diagnostics.Stopwatch.StartNew(); while (t.Elapsed.TotalSeconds < seconds) { System.Windows.Forms.Application.DoEvents(); Thread.Sleep(20); }
    Console.WriteLine("stands at {0}", bar.Bounds); bar.Leave();
  }
  [STAThread] static void Main(string[] a) {
    var first = FindWindowExW(IntPtr.Zero, IntPtr.Zero, "Shell_TrayWnd", null); var real = Explorer(); RECT f, e; GetWindowRect(first, out f); GetWindowRect(real, out e);
    if (a.Length > 0 && a[0] == "quit") { PostMessageW(first, 0x12, IntPtr.Zero, IntPtr.Zero); Console.WriteLine("asked " + Owner(first)); return; }
    if (a.Length > 0 && a[0] == "hide") { ShowWindow(first, 0); ShowWindow(first, 5); Console.WriteLine("first={0} visible={1} explorer={2}", Owner(first), IsWindowVisible(first), IsWindowVisible(real)); return; }
    if (a.Length > 0 && a[0] == "front") { Front(real); return; }
    if (a.Length > 0 && a[0] == "another") { Front(Another()); return; }
    if (a.Length > 1 && a[0] == "real") { ShowWindow(real, int.Parse(a[1])); Console.WriteLine("explorer={0}", IsWindowVisible(real)); return; }
    if (a.Length > 2 && a[0] == "edge") { Edge(uint.Parse(a[1]), int.Parse(a[2])); return; }
    var d = new ABD(); d.size = Marshal.SizeOf(d); if (a.Length > 1 && a[0] == "state") { d.l = (IntPtr)int.Parse(a[1]); SHAppBarMessage(10, ref d); return; }
    SHAppBarMessage(5, ref d); var list = (List3)new ListObject(); var init = list.HrInit(); var progress = init < 0 ? init : list.SetProgressState(GetConsoleWindow(), 0);
    Console.WriteLine("first={0} init=0x{1:x8} progress=0x{2:x8} band={3} rect={4} pos={5}", Owner(first), init, progress, GetPropW(real, "TaskbandHWND") != IntPtr.Zero && GetPropW(first, "TaskbandHWND") == GetPropW(real, "TaskbandHWND") ? "same" : "other", f.ToString() == e.ToString() ? "same" : f + " not " + e, d.rc);
  }
}
