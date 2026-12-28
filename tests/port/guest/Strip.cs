using System; using System.Collections.Generic; using System.Diagnostics; using System.Runtime.InteropServices; using System.Threading;
public static class Strip {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int L, T, Rt, B; }
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern bool SystemParametersInfoW(uint a, uint b, ref R r, uint f);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern uint RegisterWindowMessageW(string n);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowExW(IntPtr p, IntPtr a, string c, string n);
  [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  [DllImport("ntdll")] static extern int NtSuspendProcess(IntPtr p);
  [DllImport("ntdll")] static extern int NtResumeProcess(IntPtr p);
  // The taskbar window of the first process with this id.
  public static IntPtr Tray(int process) { var h = IntPtr.Zero; uint p; while ((h = FindWindowExW(IntPtr.Zero, h, "Shell_TrayWnd", null)) != IntPtr.Zero) { GetWindowThreadProcessId(h, out p); if (p == process) return h; } return IntPtr.Zero; }
  public static int Freeze(Process p) { return NtSuspendProcess(OpenProcess(0x800, false, p.Id)); }
  public static int Thaw(Process p) { return NtResumeProcess(OpenProcess(0x800, false, p.Id)); }
  // Takes it away, and says so to every window as Windows does at SPIF_SENDCHANGE. By a call that waits for nobody, as Explorer may stand still.
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern bool SendNotifyMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  public static void Take(int w, int h) { var r = new R { Rt = w, B = h }; SystemParametersInfoW(0x2f, 0, ref r, 0); SendNotifyMessageW(new IntPtr(0xFFFF), 0x1a, new IntPtr(0x2f), IntPtr.Zero); }
  // Has a window of its own, and keeps what Windows says to all of them about a taskbar and the work area.
  delegate IntPtr Proc(IntPtr h, uint m, IntPtr w, IntPtr l);
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct WC { public uint style; public Proc proc; public int a, b; public IntPtr inst, icon, cursor, brush; public string menu, name; }
  [StructLayout(LayoutKind.Sequential)] struct MSG { public IntPtr h; public uint m; public IntPtr w, l; public uint t; public int x, y; }
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern ushort RegisterClassW(ref WC c);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr CreateWindowExW(uint ex, string c, string n, uint s, int x, int y, int w, int h, IntPtr p, IntPtr m, IntPtr i, IntPtr l);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr DefWindowProcW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32")] static extern int GetMessageW(out MSG m, IntPtr h, uint a, uint b);
  [DllImport("user32")] static extern IntPtr DispatchMessageW(ref MSG m);
  static readonly List<string> heard = new List<string>(); static Stopwatch since = Stopwatch.StartNew(); static Thread ear; static Proc proc;
  static void Say(string what) { lock (heard) heard.Add(what + " at " + since.ElapsedMilliseconds); }
  public static void Hear() {
    lock (heard) { heard.Clear(); since = Stopwatch.StartNew(); } if (ear != null) return;
    var created = RegisterWindowMessageW("TaskbarCreated"); var ready = new ManualResetEvent(false);
    proc = (h, m, w, l) => { if (m == created) Say("TaskbarCreated"); else if (m == 0x1a && (int)w == 0x2f) Say("work area"); return DefWindowProcW(h, m, w, l); };
    ear = new Thread(delegate() {
      var c = new WC { proc = proc, name = "StripEar" }; RegisterClassW(ref c); CreateWindowExW(0x80, "StripEar", "", 0x80000000u, 0, 0, 1, 1, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero); ready.Set();
      MSG m; while (GetMessageW(out m, IntPtr.Zero, 0, 0) > 0) DispatchMessageW(ref m);
    }) { IsBackground = true }; ear.Start(); ready.WaitOne();
  }
  public static string Heard() { lock (heard) return heard.Count == 0 ? "nothing" : string.Join(", ", heard.ToArray()); }
  [DllImport("kernel32", SetLastError = true)] static extern IntPtr OpenProcess(uint a, bool i, int id);
  [DllImport("kernel32", SetLastError = true)] static extern IntPtr CreateRemoteThread(IntPtr p, IntPtr a, IntPtr s, IntPtr start, IntPtr x, uint f, IntPtr id);
  // A thread that starts nowhere, which Windows takes for any other crash. Asks for the right to start a thread and for no other.
  public static void Crash(int id) { var p = OpenProcess(0x2, false, id); if (p == IntPtr.Zero || CreateRemoteThread(p, IntPtr.Zero, IntPtr.Zero, new IntPtr(16), IntPtr.Zero, 0, IntPtr.Zero) == IntPtr.Zero) throw new Exception("NOT A RESULT: " + id + " could not be made to crash, error " + Marshal.GetLastWin32Error()); }
}
