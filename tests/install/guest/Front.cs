using System; using System.IO; using System.Runtime.InteropServices;
// Stands before Windows' taskbar as our shell does while it runs: Windows gives every word for the taskbar to the first window of this name. What it says is in a file beside it.
//   silent       to a change yes, and to what the setting is what our shell says when Explorer gives no answer
//   silent once  the same, and it is gone after the first time that it was asked what the setting is
//   deaf         to a change yes, and nothing changes: the taskbar goes on hiding by itself
// It passes nothing on, so nothing of ours may have a bar to take away while it is there.
static class Front {
  delegate IntPtr Proc(IntPtr h, uint m, IntPtr w, IntPtr l);
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct WC { public uint style; public Proc proc; public int a, b; public IntPtr inst, icon, cursor, brush; public string menu, name; }
  [StructLayout(LayoutKind.Sequential)] struct MSG { public IntPtr h; public uint m; public IntPtr w, l; public uint t; public int x, y; }
  [StructLayout(LayoutKind.Sequential)] struct COPY { public IntPtr what; public int size; public IntPtr data; }
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern ushort RegisterClassW(ref WC c);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr CreateWindowExW(uint ex, string c, string n, uint s, int x, int y, int w, int g, IntPtr p, IntPtr m, IntPtr i, IntPtr l);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr DefWindowProcW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32")] static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int g, uint f);
  [DllImport("user32")] static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32")] static extern IntPtr SetTimer(IntPtr h, IntPtr id, uint ms, IntPtr f);
  [DllImport("user32")] static extern int GetMessageW(out MSG m, IntPtr h, uint a, uint b);
  [DllImport("user32")] static extern IntPtr DispatchMessageW(ref MSG m);
  static readonly string Dir = AppDomain.CurrentDomain.BaseDirectory; static readonly Proc Mine = Hear;
  static void First(IntPtr h) { SetWindowPos(h, (IntPtr)(-1), 0, 0, 0, 0, 0x13); }
  static IntPtr Hear(IntPtr h, uint m, IntPtr w, IntPtr l) {
    if (m == 0x10) Environment.Exit(0);
    if (m == 0x113) { First(h); return IntPtr.Zero; }
    if (m != 0x4A) return DefWindowProcW(h, m, w, l);
    var c = (COPY)Marshal.PtrToStructure(l, typeof(COPY)); if (c.what != IntPtr.Zero) return (IntPtr)1;
    var asked = Marshal.ReadInt32(c.data, 40); var say = File.ReadAllText(Dir + "say.txt").Trim(); File.AppendAllText(Dir + "asked.txt", asked + " " + say + "\n");
    if (asked != 4) return (IntPtr)1;
    if (say == "silent once") PostMessageW(h, 0x10, IntPtr.Zero, IntPtr.Zero);
    return (IntPtr)(say == "deaf" ? 1 : 0x40000000);
  }
  static void Main() {
    var c = new WC { proc = Mine, name = "Shell_TrayWnd" }; RegisterClassW(ref c); var h = CreateWindowExW(0x88, c.name, null, 0x80000000, 0, 0, 0, 0, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero);
    First(h); SetTimer(h, (IntPtr)1, 50, IntPtr.Zero); File.WriteAllText(Dir + "ready.txt", h.ToString()); MSG m; while (GetMessageW(out m, IntPtr.Zero, 0, 0) > 0) DispatchMessageW(ref m);
  }
}
