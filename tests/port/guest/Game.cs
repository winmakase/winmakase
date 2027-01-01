// Stands in for a game: a window that fills its monitor in front of all others, keeps the mouse on that monitor, and goes small when it loses the front or, as League did twice of twice on
// 25 December, when it is told that the space for windows on its monitor has changed. All that happens to it is a line in a file, with the time, and so is every change of who is in front.
//   game.exe <file> <x> <y> <width> <height> <own|any|none> [dot|stays] [plain|grows]   whose change of that space it minds: its own monitor's, any monitor's or nobody's
// Without a word behind that it is minimised when it loses the front. "dot": it is 1x1 at 0,0 then and not minimised, as League was on 25 December, 18:02. "stays": it stays as big as it is, as a game in a window without a
// border does. "plain": it is not always on top. "grows": it comes as League does, small and like any other window, fills its monitor 3 s later, and puts itself on top of all 1.5 s after that.
using System; using System.Diagnostics; using System.IO; using System.Runtime.InteropServices; using System.Text;
static class Game {
  [StructLayout(LayoutKind.Sequential)] struct RECT { public int L, T, R, B; }
  [StructLayout(LayoutKind.Sequential)] struct MSG { public IntPtr h; public uint m; public IntPtr w, l; public uint t; public int x, y; }
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct WC { public uint style; public Proc proc; public int a, b; public IntPtr inst, icon, cursor, brush; public string menu, name; }
  delegate IntPtr Proc(IntPtr h, uint m, IntPtr w, IntPtr l); delegate void Hook(IntPtr k, uint e, IntPtr h, int o, int c, uint t, uint at);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern ushort RegisterClassW(ref WC c);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr CreateWindowExW(uint ex, string c, string n, uint s, int x, int y, int w, int h, IntPtr p, IntPtr m, IntPtr i, IntPtr l);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr DefWindowProcW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32")] static extern int GetMessageW(out MSG m, IntPtr h, uint a, uint b); [DllImport("user32")] static extern IntPtr DispatchMessageW(ref MSG m); [DllImport("user32")] static extern void PostQuitMessage(int c);
  [DllImport("user32")] static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l); [DllImport("user32")] static extern bool ShowWindow(IntPtr h, int how); [DllImport("user32")] static extern bool IsIconic(IntPtr h); [DllImport("user32")] static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int hh, uint f);
  [DllImport("user32")] static extern bool GetWindowRect(IntPtr h, out RECT r); [DllImport("user32")] static extern IntPtr GetForegroundWindow(); [DllImport("user32")] static extern bool SetForegroundWindow(IntPtr h); [DllImport("user32")] static extern bool SetProcessDPIAware();
  [DllImport("user32")] static extern bool ClipCursor(ref RECT r); [DllImport("user32")] static extern bool GetClipCursor(out RECT r); [DllImport("user32")] static extern IntPtr SetTimer(IntPtr h, IntPtr id, uint ms, IntPtr f);
  [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p); [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32")] static extern IntPtr SetWinEventHook(uint from, uint to, IntPtr dll, Hook f, uint process, uint thread, uint flags); [DllImport("gdi32")] static extern IntPtr CreateSolidBrush(uint c);
  [StructLayout(LayoutKind.Sequential)] struct MI { public int size; public RECT all, work; public uint flags; } [DllImport("user32")] static extern IntPtr MonitorFromRect(ref RECT r, uint f); [DllImport("user32")] static extern bool GetMonitorInfoW(IntPtr m, ref MI i);
  static string Space() { var i = new MI(); i.size = Marshal.SizeOf(i); GetMonitorInfoW(MonitorFromRect(ref mine, 2), ref i); return Place(i.work); }
  static StreamWriter file; static RECT mine, last; static bool small, dot, stays, grows; static int ticks; static string space, minds; static Proc proc; static Hook hook;
  static void Say(string what) { file.WriteLine(DateTime.Now.ToString("HH:mm:ss.fff") + " " + what); }
  static string Who(IntPtr h) { if (h == IntPtr.Zero) return "nobody"; uint p; GetWindowThreadProcessId(h, out p); var s = new StringBuilder(200); GetClassNameW(h, s, 200); var n = "?"; try { n = Process.GetProcessById((int)p).ProcessName; } catch { } return n + " [" + s + "]"; }
  static string Place(RECT r) { return (r.R - r.L) + "x" + (r.B - r.T) + " at " + r.L + "," + r.T; }
  static IntPtr Window(IntPtr h, uint m, IntPtr w, IntPtr l) {
    if (m == 0x6) { // WM_ACTIVATE
      if (((long)w & 0xffff) == 0) { Say("LOST the front to " + Who(GetForegroundWindow())); if (!stays) PostMessageW(h, 0x8000, IntPtr.Zero, IntPtr.Zero); } else { Say("has the front"); if (dot && small && !IsIconic(h)) SetWindowPos(h, IntPtr.Zero, mine.L, mine.T, mine.R - mine.L, mine.B - mine.T, 0x14); ClipCursor(ref mine); }
    }
    if (m == 0x8000 && GetForegroundWindow() != h) { if (dot) SetWindowPos(h, IntPtr.Zero, 0, 0, 1, 1, 0x14); else ShowWindow(h, 7); } // small, without giving the front to somebody of its own choice, unless it has it again already
    if (m == 0x47) { // WM_WINDOWPOSCHANGED
      RECT r; GetWindowRect(h, out r); var s = IsIconic(h) || r.R - r.L < 2 && r.B - r.T < 2;
      if (s != small) Say(s ? "WENT SMALL" : "is big again"); else if (!s && Place(r) != Place(last)) Say("WAS PUT to " + Place(r)); small = s; if (!s) last = r;
    }
    if (m == 0x100) Say("hears key " + (long)w);
    if (m == 0x7e) Say("told that the monitors changed");
    if (m == 0x1a) { // WM_SETTINGCHANGE. The one of the work area every window is told, whichever monitor it was
      if ((long)w != 0x2f) Say("told of another setting, " + (long)w); else {
        var now = Space(); var own = now != space; Say("told that the space for windows changed, " + (own ? "ON ITS OWN MONITOR from " + space + " to " + now : "on another monitor or not at all")); space = now;
        if (!small && (minds == "any" || own && minds == "own")) { Say("MINDS THAT and goes small"); ShowWindow(h, 6); } // which gives the front to the next window, as any program that is made small does
      }
    }
    if (m == 0x113 && grows) { // 100 ms each
      ticks++; if (ticks == 30) { Say("FILLS its monitor"); SetWindowPos(h, IntPtr.Zero, mine.L, mine.T, mine.R - mine.L, mine.B - mine.T, 0x14); }
      if (ticks == 45) { Say("GOES ON TOP of all"); SetWindowPos(h, (IntPtr)(-1), 0, 0, 0, 0, 0x13); }
    }
    if (m == 0x113 && GetForegroundWindow() == h) { RECT r; GetClipCursor(out r); if (Place(r) != Place(mine)) { Say("THE MOUSE WAS LET OUT to " + Place(r)); ClipCursor(ref mine); } } // WM_TIMER, as a game looks with each picture
    if (m == 0x2) PostQuitMessage(0);
    return DefWindowProcW(h, m, w, l);
  }
  static void Main(string[] a) {
    SetProcessDPIAware(); file = new StreamWriter(new FileStream(a[0], FileMode.Create, FileAccess.Write, FileShare.ReadWrite)) { AutoFlush = true };
    int x = int.Parse(a[1]), y = int.Parse(a[2]), w = int.Parse(a[3]), t = int.Parse(a[4]); mine = last = new RECT { L = x, T = y, R = x + w, B = y + t }; space = Space(); minds = a[5]; dot = Array.IndexOf(a, "dot") > 5; stays = Array.IndexOf(a, "stays") > 5; grows = Array.IndexOf(a, "grows") > 5;
    if (grows) { x += w / 4; y += t / 4; w /= 2; t /= 2; last = new RECT { L = x, T = y, R = x + w, B = y + t }; }
    proc = Window; var c = new WC { proc = proc, name = "GameStandIn", brush = CreateSolidBrush(0x00C040E0) }; RegisterClassW(ref c);
    var h = CreateWindowExW(grows || Array.IndexOf(a, "plain") > 5 ? 0u : 0x8, c.name, "a game", 0x90000000, x, y, w, t, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero); // a popup that shows
    hook = (k, e, f, o, i, th, at) => { if (o == 0) Say("in front: " + Who(f)); }; SetWinEventHook(3, 3, IntPtr.Zero, hook, 0, 0, 0);
    SetForegroundWindow(h); SetTimer(h, (IntPtr)1, 100, IntPtr.Zero); MSG m; while (GetMessageW(out m, IntPtr.Zero, 0, 0) > 0) DispatchMessageW(ref m);
  }
}
