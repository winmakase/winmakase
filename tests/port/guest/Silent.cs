using System; using System.IO; using System.Runtime.InteropServices; using System.Threading;
// An Explorer of ours: a tray's window like Windows' own, in a program of that name. What it says when it is asked for the taskbar's state is in a file beside it, and "hang" says nothing for a while.
// It says yes to a bar that asks for its place, and gives it none. "3 26" in room.txt gives it 26 pixels at the top, from the third time on.
static class Silent {
  delegate IntPtr Proc(IntPtr h, uint m, IntPtr w, IntPtr l);
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct WC { public uint style; public Proc proc; public int a, b; public IntPtr inst, icon, cursor, brush; public string menu, name; }
  [StructLayout(LayoutKind.Sequential)] struct MSG { public IntPtr h; public uint m; public IntPtr w, l; public uint t; public int x, y; }
  [StructLayout(LayoutKind.Sequential)] struct COPY { public IntPtr what; public int size; public IntPtr data; }
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern ushort RegisterClassW(ref WC c);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr CreateWindowExW(uint ex, string c, string n, uint s, int x, int y, int w, int g, IntPtr p, IntPtr m, IntPtr i, IntPtr l);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr DefWindowProcW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern bool SetPropW(IntPtr h, string n, IntPtr v);
  [DllImport("user32")] static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int g, uint f);
  [DllImport("user32")] static extern int GetMessageW(out MSG m, IntPtr h, uint a, uint b);
  [DllImport("user32")] static extern IntPtr DispatchMessageW(ref MSG m);
  [DllImport("user32")] static extern bool SystemParametersInfoW(uint a, uint b, ref RECT r, uint f); [DllImport("user32")] static extern int GetSystemMetrics(int n);
  [StructLayout(LayoutKind.Sequential)] struct RECT { public int L, T, R, B; } static int places;
  static readonly string Dir = AppDomain.CurrentDomain.BaseDirectory; static readonly Proc Mine = Hear;
  static IntPtr Hear(IntPtr h, uint m, IntPtr w, IntPtr l) {
    if (m != 0x4A) return DefWindowProcW(h, m, w, l);
    var c = (COPY)Marshal.PtrToStructure(l, typeof(COPY)); if (c.what != IntPtr.Zero) return (IntPtr)1;
    var asked = Marshal.ReadInt32(c.data, 40); var say = File.ReadAllText(Dir + "say.txt").Trim(); File.AppendAllText(Dir + "asked.txt", asked + " " + say + "\n");
    if (say == "hang") { Thread.Sleep(9000); return (IntPtr)1; }
    if (asked == 3 && File.Exists(Dir + "room.txt")) { var room = File.ReadAllText(Dir + "room.txt").Split(' '); if (++places >= int.Parse(room[0])) { var r = new RECT { T = int.Parse(room[1]), R = GetSystemMetrics(0), B = GetSystemMetrics(1) }; SystemParametersInfoW(0x2f, 0, ref r, 0); } }
    return asked == 4 ? (IntPtr)int.Parse(say) : (IntPtr)1;
  }
  static void Main() {
    var c = new WC { proc = Mine, name = "Shell_TrayWnd" }; RegisterClassW(ref c); var h = CreateWindowExW(0x88, c.name, null, 0x80000000, 0, 0, 0, 0, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero);
    SetPropW(h, "TaskbandHWND", h); SetWindowPos(h, (IntPtr)(-1), 0, 0, 0, 0, 0x13); File.WriteAllText(Dir + "ready.txt", h.ToString()); MSG m; while (GetMessageW(out m, IntPtr.Zero, 0, 0) > 0) DispatchMessageW(ref m);
  }
}
