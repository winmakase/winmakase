# What a window is made of, for the question whether a program has its monitor to itself: its title bar and its border by its styles, whether Windows calls it maximised, and its rectangle against its monitor's and against the space for
# windows there. And whether it carries a mark of ours. All of it is asked of Windows, nothing of the program, and no title is read.
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Frame {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int L, T, Rt, B; } [StructLayout(LayoutKind.Sequential)] struct MI { public int Size; public R All, Work; public uint Flags; }
  [DllImport("user32")] static extern int GetWindowLongW(IntPtr h, int i); [DllImport("user32")] static extern bool IsZoomed(IntPtr h); [DllImport("user32")] static extern bool GetWindowRect(IntPtr h, out R r); [DllImport("user32")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr c);
  [DllImport("user32")] static extern IntPtr MonitorFromWindow(IntPtr h, uint f); [DllImport("user32")] static extern bool GetMonitorInfoW(IntPtr m, ref MI i); [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr GetPropW(IntPtr h, string name);
  [DllImport("user32")] public static extern bool ShowWindow(IntPtr h, int how); [DllImport("user32")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  static string Place(R r) { return (r.Rt - r.L) + "x" + (r.B - r.T) + " at " + r.L + "," + r.T; }
  static bool Over(R a, R b) { return a.L <= b.L && a.T <= b.T && a.Rt >= b.Rt && a.B >= b.B; }
  static void Ask(long h, out R r, out MI m) { SetThreadDpiAwarenessContext(new IntPtr(-4)); GetWindowRect(new IntPtr(h), out r); m = new MI(); m.Size = Marshal.SizeOf(typeof(MI)); GetMonitorInfoW(MonitorFromWindow(new IntPtr(h), 2), ref m); }
  public static bool CanGrow(long h) { return (GetWindowLongW(new IntPtr(h), -16) & 0x10000) != 0; }
  public static bool Zoomed(long h) { return IsZoomed(new IntPtr(h)); }
  // By the same words as Noren's: any part of a title bar, or the border to resize by.
  public static bool Framed(long h) { return (GetWindowLongW(new IntPtr(h), -16) & 0xC40000) != 0; }
  public static bool Covers(long h) { R r; MI m; Ask(h, out r, out m); return Over(r, m.All); }
  public static string Of(long h) {
    R r; MI m; Ask(h, out r, out m); var s = GetWindowLongW(new IntPtr(h), -16);
    return "title bar " + ((s & 0xC00000) == 0xC00000 ? "yes" : (s & 0xC00000) != 0 ? "a part" : "NO") + ", border to resize " + ((s & 0x40000) != 0 ? "yes" : "NO") + ", maximised " + (IsZoomed(new IntPtr(h)) ? "yes" : "no") + ", " + Place(r) + ", the monitor " + Place(m.All) + ", for windows " + Place(m.Work) + ": " + (Over(r, m.All) ? "COVERS THE MONITOR" : Over(r, m.Work) ? "covers what is for windows" : "covers neither") + ", style 0x" + s.ToString("x8");
  }
  public static string Mark(long h) { var s = ""; foreach (var n in new[] { "noren-place", "noren-monitor" }) { var v = GetPropW(new IntPtr(h), n); if (v != IntPtr.Zero) s += (s == "" ? "" : " ") + n; } return s; }
}
'@
