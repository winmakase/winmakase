using System; using System.Collections.Generic; using System.Diagnostics; using System.Runtime.InteropServices; using System.Threading;
// Programs that ask for the taskbar's state all the time, as some do on every PC, and a look at who has a tray window meanwhile.
public static class Crowd {
  [StructLayout(LayoutKind.Sequential)] struct D { public int size; public IntPtr h; public uint msg, edge; public int l, t, r, b; public IntPtr p; }
  [DllImport("shell32")] static extern UIntPtr SHAppBarMessage(uint m, ref D d);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowExW(IntPtr p, IntPtr a, string c, string n);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr w, System.Text.StringBuilder t, int n);
  [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr w, out int p);
  static volatile bool on; static readonly List<Thread> all = new List<Thread>(); static readonly List<string> seen = new List<string>(); static int asked;
  static string Trays(int ours) { var s = ""; int p; var w = IntPtr.Zero; for (var n = 0; n < 20 && (w = FindWindowExW(IntPtr.Zero, w, "Shell_TrayWnd", null)) != IntPtr.Zero; n++) { GetWindowThreadProcessId(w, out p); s += (s == "" ? "" : "+") + (p == ours ? "ours" : "Explorer's"); } return s == "" ? "none" : s; }
  // The tray windows, the first in front, and every box that waits for somebody: Explorer has one of its own that it stands still behind.
  public static string Stands(int ours) { var s = "trays: " + Trays(ours) + "; boxes:"; int p; var w = IntPtr.Zero; for (var n = 0; n < 20 && (w = FindWindowExW(IntPtr.Zero, w, "#32770", null)) != IntPtr.Zero; n++) { GetWindowThreadProcessId(w, out p); var t = new System.Text.StringBuilder(80); GetWindowTextW(w, t, 80); s += " '" + t + "' of " + p; } return s; }
  public static void Come(int ours) {
    on = true; asked = 0; seen.Clear(); all.Clear(); var since = Stopwatch.StartNew();
    for (var i = 0; i < 8; i++) all.Add(new Thread(delegate() { while (on) { var d = new D(); d.size = Marshal.SizeOf(d); SHAppBarMessage(4, ref d); Interlocked.Increment(ref asked); } }));
    all.Add(new Thread(delegate() { var was = ""; while (on) { var now = Trays(ours); if (now != was) { seen.Add(since.ElapsedMilliseconds + " ms " + now); was = now; } Thread.Sleep(1); } }));
    foreach (var t in all) { t.IsBackground = true; t.Start(); }
  }
  // Whether ours was still there when the next Explorer had its own.
  public static bool Stood() { var gone = false; foreach (var s in seen) { if (s.IndexOf("Explorer") < 0) gone = true; else if (gone) return s.IndexOf("ours") >= 0; } return false; }
  public static string Go() { on = false; foreach (var t in all) t.Join(20000); return "asked " + asked + " times; trays: " + string.Join(", ", seen.ToArray()); }
}