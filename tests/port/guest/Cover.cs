using System; using System.Diagnostics; using System.Runtime.InteropServices; using System.Threading;
// A program's window that can cover the screen, as one does before a tiling window manager has given it its place.
public static class Cover {
  delegate IntPtr Proc(IntPtr h, uint m, IntPtr w, IntPtr l);
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct WC { public uint style; public Proc proc; public int a, b; public IntPtr inst, icon, cursor, brush; public string menu, name; }
  [StructLayout(LayoutKind.Sequential)] struct MSG { public IntPtr h; public uint m; public IntPtr w, l; public uint t; public int x, y; }
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern ushort RegisterClassW(ref WC c);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr CreateWindowExW(uint ex, string c, string n, uint s, int x, int y, int w, int h, IntPtr p, IntPtr m, IntPtr i, IntPtr l);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr DefWindowProcW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32")] static extern int GetMessageW(out MSG m, IntPtr h, uint a, uint b);
  [DllImport("user32")] static extern IntPtr DispatchMessageW(ref MSG m);
  [DllImport("user32")] static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32")] static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32")] static extern void mouse_event(uint f, int x, int y, uint d, UIntPtr e);
  [DllImport("gdi32")] static extern IntPtr CreateSolidBrush(uint c);
  // How many keys came to a program's window.
  public static int Keys;
  // The buttons and the wheel that came to it, as Windows numbers them.
  static readonly System.Collections.Generic.List<string> mouse = new System.Collections.Generic.List<string>();
  public static string Mouse() { lock (mouse) { var s = string.Join(" ", mouse.ToArray()); mouse.Clear(); return s; } }
  static Proc proc = (h, m, w, l) => { if (m == 0x100) Interlocked.Increment(ref Keys); if (m > 0x200 && m < 0x20F) lock (mouse) mouse.Add(m.ToString("x")); return DefWindowProcW(h, m, w, l); }; static bool registered;
  // Made and not shown. With a frame it is an ordinary program, without one it is what games use.
  public static IntPtr Make(bool frame, int x, int y, int w, int h) {
    var r = IntPtr.Zero; var ready = new ManualResetEvent(false);
    new Thread(delegate() {
      if (!registered) { registered = true; var c = new WC { proc = proc, name = "CoverProgram", brush = CreateSolidBrush(0x3050a0) }; RegisterClassW(ref c); }
      r = CreateWindowExW(0, "CoverProgram", "cover", frame ? 0x00CF0000u : 0x80000000u, x, y, w, h, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero); ready.Set();
      MSG m; while (GetMessageW(out m, IntPtr.Zero, 0, 0) > 0) DispatchMessageW(ref m);
    }) { IsBackground = true }.Start(); ready.WaitOne(); return r;
  }
  // One that nobody sees and that lets every click through, over the whole desktop, as programs that draw a cursor of their own have.
  public static IntPtr Overlay(uint ex, int x, int y, int w, int h) {
    var r = IntPtr.Zero; var ready = new ManualResetEvent(false);
    new Thread(delegate() {
      r = CreateWindowExW(ex, "Static", "", 0x80000000u, x, y, w, h, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero); SetLayeredWindowAttributes(r, 0, 1, 2); ShowWindow(r, 4); ready.Set();
      MSG m; while (GetMessageW(out m, IntPtr.Zero, 0, 0) > 0) DispatchMessageW(ref m);
    }) { IsBackground = true }.Start(); ready.WaitOne(); return r;
  }
  [DllImport("user32")] static extern bool SetLayeredWindowAttributes(IntPtr h, uint k, byte a, uint f);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowW(string c, string n);
  // Nothing on the workspace: the desktop has the keyboard.
  public static void Desktop() { mouse_event(1, 0, 0, 0, UIntPtr.Zero); SetForegroundWindow(FindWindowW("Progman", null)); }
  public static void Show(IntPtr h) { mouse_event(1, 0, 0, 0, UIntPtr.Zero); ShowWindow(h, 5); SetForegroundWindow(h); }
  public static void Hide(IntPtr h) { ShowWindow(h, 0); }
  // How many times a window of that program was shown since.
  delegate void Hook(IntPtr k, uint e, IntPtr h, int o, int c, uint t, uint at); static Hook hook; public static int Shown;
  [DllImport("user32")] static extern IntPtr SetWinEventHook(uint a, uint b, IntPtr m, Hook f, uint p, uint t, uint fl);
  public static void CountShown(int program) {
    var ready = new ManualResetEvent(false); Shown = 0;
    new Thread(delegate() { hook = (k, e, h, o, c, t, at) => { if (o == 0 && c == 0) Shown++; }; SetWinEventHook(0x8002, 0x8002, IntPtr.Zero, hook, (uint)program, 0, 0); ready.Set(); MSG m; while (GetMessageW(out m, IntPtr.Zero, 0, 0) > 0) DispatchMessageW(ref m); }) { IsBackground = true }.Start(); ready.WaitOne();
  }
  // The classes of a program's windows without a parent, those that Windows tells of each change of a device, a setting or a display. Seen or not makes no difference to Windows.
  delegate bool Each(IntPtr h, IntPtr l); [DllImport("user32")] static extern bool EnumWindows(Each f, IntPtr l);
  [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p); [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, System.Text.StringBuilder s, int n);
  // Those of the thread that has the panels. Who waits on another holds nobody up.
  public static string[] Told(int program) {
    var all = new System.Collections.Generic.List<string[]>();
    EnumWindows(delegate(IntPtr h, IntPtr l) { uint p; var t = GetWindowThreadProcessId(h, out p); if (p == program) { var c = new System.Text.StringBuilder(200); GetClassNameW(h, c, 200); all.Add(new[] { c.ToString(), t.ToString() }); } return true; }, IntPtr.Zero);
    var main = all.Find(delegate(string[] w) { return w[0].Contains("QWindow"); }); if (main == null) return new string[0];
    return all.FindAll(delegate(string[] w) { return w[1] == main[1]; }).ConvertAll(delegate(string[] w) { return w[0]; }).ToArray();
  }
}