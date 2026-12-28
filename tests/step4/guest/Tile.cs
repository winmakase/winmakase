// Stands in for a program of somebody's with an ordinary window. F11 fills its monitor and goes back, as a browser does it for F11 and for a video: the frame comes off and the window lies over the monitor, then the frame
// comes on again and the window goes to where it was. With a number in <file>.busy it does nothing for that many milliseconds between the first two, as a program that is busy. F5 starts the program whose line is in <file>.start, as a launcher does it with a game. Every change of its
// place is a line in a file, with the time, and says whether the program did it itself.
//   tile.exe <file> <name> <colour, as BBGGRR> [top] [bare|thick|work] [max]   "top": small, always on top, and shown without taking the front. "bare": no title bar and no border; "thick": only the border to resize by, as programs
//   have it that draw their own title bar. "work": bare, but maximised it takes only the space for windows, as such programs mostly see to it. "max": it opens maximised
using System; using System.IO; using System.Runtime.InteropServices;
static class Tile {
  [StructLayout(LayoutKind.Sequential)] struct RECT { public int L, T, R, B; }
  [StructLayout(LayoutKind.Sequential)] struct MSG { public IntPtr h; public uint m; public IntPtr w, l; public uint t; public int x, y; }
  [StructLayout(LayoutKind.Sequential)] struct MI { public int size; public RECT all, work; public uint flags; }
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct WC { public uint style; public Proc proc; public int a, b; public IntPtr inst, icon, cursor, brush; public string menu, name; }
  delegate IntPtr Proc(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern ushort RegisterClassW(ref WC c);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr CreateWindowExW(uint ex, string c, string n, uint s, int x, int y, int w, int h, IntPtr p, IntPtr m, IntPtr i, IntPtr l);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr DefWindowProcW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32")] static extern int GetMessageW(out MSG m, IntPtr h, uint a, uint b); [DllImport("user32")] static extern IntPtr DispatchMessageW(ref MSG m); [DllImport("user32")] static extern void PostQuitMessage(int c);
  [DllImport("user32")] static extern bool ShowWindow(IntPtr h, int how); [DllImport("user32")] static extern bool GetWindowRect(IntPtr h, out RECT r); [DllImport("user32")] static extern bool SetProcessDpiAwarenessContext(IntPtr c);
  [DllImport("user32")] static extern IntPtr GetWindowLongPtrW(IntPtr h, int i); [DllImport("user32")] static extern IntPtr SetWindowLongPtrW(IntPtr h, int i, IntPtr v);
  [DllImport("user32")] static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int hh, uint f); [DllImport("gdi32")] static extern IntPtr CreateSolidBrush(uint c);
  [DllImport("user32")] static extern IntPtr MonitorFromWindow(IntPtr h, uint f); [DllImport("user32")] static extern bool GetMonitorInfoW(IntPtr m, ref MI i);
  static StreamWriter file; static string name; static RECT last, was; static IntPtr style; static bool full, itself, work; static Proc proc;
  static void Say(string what) { file.WriteLine(DateTime.Now.ToString("HH:mm:ss.fff") + " " + what); }
  static string Place(RECT r) { return (r.R - r.L) + "x" + (r.B - r.T) + " at " + r.L + "," + r.T; }
  static void Put(IntPtr h, RECT r) { itself = true; SetWindowPos(h, IntPtr.Zero, r.L, r.T, r.R - r.L, r.B - r.T, 0x34); itself = false; }
  static IntPtr Window(IntPtr h, uint m, IntPtr w, IntPtr l) {
    if (m == 0x100 && (long)w == 0x7A) { // WM_KEYDOWN, F11
      full = !full; Say(full ? "fills its monitor" : "goes back");
      if (full) { GetWindowRect(h, out was); style = GetWindowLongPtrW(h, -16); SetWindowLongPtrW(h, -16, new IntPtr(style.ToInt64() & ~0xC40000L)); if (File.Exists(name + ".busy")) System.Threading.Thread.Sleep(int.Parse(File.ReadAllText(name + ".busy"))); var i = new MI(); i.size = Marshal.SizeOf(i); GetMonitorInfoW(MonitorFromWindow(h, 2), ref i); Put(h, i.all); }
      else { SetWindowLongPtrW(h, -16, style); Put(h, was); }
    }
    if (m == 0x100 && (long)w == 0x74) { var s = File.ReadAllText(name + ".start").Trim(); var at = s.IndexOf(' '); System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo(s.Substring(0, at), s.Substring(at + 1)) { UseShellExecute = false }); Say("starts a program"); }
    if (m == 0x24 && work) { // WM_GETMINMAXINFO: how big it is when it is maximised, and where on its monitor
      var i = new MI(); i.size = Marshal.SizeOf(i); GetMonitorInfoW(MonitorFromWindow(h, 2), ref i); Marshal.WriteInt32(l, 8, i.work.R - i.work.L); Marshal.WriteInt32(l, 12, i.work.B - i.work.T); Marshal.WriteInt32(l, 16, i.work.L - i.all.L); Marshal.WriteInt32(l, 20, i.work.T - i.all.T); return IntPtr.Zero;
    }
    if (m == 0x6) Say(((long)w & 0xffff) == 0 ? "lost the front" : "has the front");
    if (m == 0x47) { RECT r; GetWindowRect(h, out r); if (Place(r) != Place(last)) { Say((itself ? "put itself to " : "WAS PUT to ") + Place(r)); last = r; } }
    if (m == 0x2) PostQuitMessage(0);
    return DefWindowProcW(h, m, w, l);
  }
  static void Main(string[] a) {
    SetProcessDpiAwarenessContext(new IntPtr(-4)); name = a[0]; file = new StreamWriter(new FileStream(a[0], FileMode.Create, FileAccess.Write, FileShare.ReadWrite)) { AutoFlush = true }; var top = Array.IndexOf(a, "top", 3) > 0; work = Array.IndexOf(a, "work", 3) > 0; var kind = work || Array.IndexOf(a, "bare", 3) > 0 ? 0x80020000u : Array.IndexOf(a, "thick", 3) > 0 ? 0x80070000u : 0xCF0000u;
    proc = Window; var c = new WC { proc = proc, name = "TileStandIn", brush = CreateSolidBrush(Convert.ToUInt32(a[2], 16)) }; RegisterClassW(ref c);
    var h = CreateWindowExW(top ? 0x8u : 0, c.name, a[1], kind, top ? 100 : 300, top ? 600 : 200, top ? 320 : 900, top ? 200 : 600, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero);
    GetWindowRect(h, out last); Say("opens at " + Place(last)); ShowWindow(h, top ? 4 : Array.IndexOf(a, "max", 3) > 0 ? 3 : 1); MSG m; while (GetMessageW(out m, IntPtr.Zero, 0, 0) > 0) DispatchMessageW(ref m);
  }
}
