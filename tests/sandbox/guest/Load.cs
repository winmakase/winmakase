using System; using System.Collections.Generic; using System.Diagnostics; using System.Linq; using System.Runtime.InteropServices; using System.Threading;
// The guest's side of a loaded run (load.ps1): keeps this Windows to a few of its processors, measures them every second, and makes a program answer late.
public static class Load {
  [StructLayout(LayoutKind.Sequential)] struct TIMES { public long Idle, Kernel, User, Dpc, Interrupt; public uint Count, Pad; }
  [DllImport("ntdll")] static extern int NtQuerySystemInformation(int what, [Out] TIMES[] t, int size, out int used);
  [DllImport("ntdll")] static extern int NtSetSystemInformation(int what, ref ulong mask, int size);
  [DllImport("ntdll")] static extern int RtlAdjustPrivilege(int which, [MarshalAs(UnmanagedType.U1)] bool on, [MarshalAs(UnmanagedType.U1)] bool thread, [MarshalAs(UnmanagedType.U1)] out bool was);
  [DllImport("kernel32")] static extern uint GetCurrentProcessorNumber();
  static int all = Environment.ProcessorCount, mine; static ulong Mask(int n) { return n >= 64 ? ulong.MaxValue : (1UL << n) - 1; }
  public static int Processors { get { return all; } }
  // Which processors Windows may give to whoever asked for none in particular: the first so many. Holds for every program at once, those that run
  // already too, and until the next word or the next start (SystemAllowedCpuSetsInformation; it needs the right to raise priorities). 0 is a yes.
  public static int KeepTo(int processors) { bool was; RtlAdjustPrivilege(14, true, false, out was); mine = Math.Min(processors, all); var m = Mask(mine); return NtSetSystemInformation(168, ref m, 8); }
  // On how many processors so many threads are seen that all have work.
  public static int Seen(int threads, int ms) {
    var seen = new int[64]; var w = Stopwatch.StartNew(); var t = Enumerable.Range(0, threads).Select(i => new Thread(() => { while (w.ElapsedMilliseconds < ms) seen[GetCurrentProcessorNumber() & 63] = 1; })).ToArray(); foreach (var x in t) x.Start(); foreach (var x in t) x.Join(); return seen.Sum();
  }
  // Milliseconds for always the same piece of work, one thread of normal priority.
  public static int Work() { var ms = 0; var t = new Thread(() => { var w = Stopwatch.StartNew(); uint x = 1; for (var i = 0; i < 300000000; i++) x = x * 1664525 + 1013904223; if (x == 7) Console.Write(""); ms = (int)w.ElapsedMilliseconds; }); t.Start(); t.Join(); return ms; }

  static readonly List<double[]> seconds = new List<double[]>(); static volatile bool on; static Thread looks;
  static TIMES[] Read() { var t = new TIMES[all]; int used; NtQuerySystemInformation(8, t, all * Marshal.SizeOf(typeof(TIMES)), out used); return t; }
  // From now on, every second: how busy the processors in use were together, and how busy the others.
  public static void Begin() {
    lock (seconds) seconds.Clear(); on = true;
    looks = new Thread(() => {
      var a = Read();
      while (on) {
        Thread.Sleep(1000); var b = Read(); double[] idle = new double[2], sum = new double[2];
        for (var i = 0; i < all; i++) { var k = i < mine ? 0 : 1; idle[k] += b[i].Idle - a[i].Idle; sum[k] += b[i].Kernel - a[i].Kernel + b[i].User - a[i].User; }
        lock (seconds) seconds.Add(new[] { sum[0] > 0 ? 100 - 100 * idle[0] / sum[0] : 0, sum[1] > 0 ? 100 - 100 * idle[1] / sum[1] : 0 }); a = b;
      }
    }) { IsBackground = true, Priority = ThreadPriority.Highest }; looks.Start();
  }
  public static void End() { on = false; if (looks != null) looks.Join(); looks = null; }
  static double[][] All() { lock (seconds) return seconds.ToArray(); }
  public static string Say() {
    var s = All(); if (s.Length == 0) return "nothing measured";
    return string.Format("{0:0.0} % mean, {1:0.0} % in the lowest second, over {2} s, on {3} of the guest's {4} processors; {5:0.0} % mean on the {6} it was not to use", s.Average(x => x[0]), s.Min(x => x[0]), s.Length, mine, all, s.Average(x => x[1]), all - mine);
  }
  // What is wrong with the load that was, or nothing.
  public static string Fell(double floor, double others) {
    var s = All(); if (s.Length < 2) return "it was measured for less than two seconds"; int row = 0, longest = 0; foreach (var x in s) { row = x[0] < floor ? row + 1 : 0; longest = Math.Max(longest, row); }
    if (s.Average(x => x[0]) < floor) return "its mean is under " + floor + " %"; if (longest > 2) return "it was under " + floor + " % for " + longest + " seconds in a row";
    if (all > mine && s.Average(x => x[1]) > others) return "somebody worked on the processors that were not to be used, more than " + others + " %"; return "";
  }
  public static string[] Seconds() { return All().Select((x, i) => string.Format("{0}\t{1:0.0}\t{2:0.0}", i + 1, x[0], x[1])).ToArray(); }

  // ---- A program that answers late ----
  delegate bool Each(IntPtr h, IntPtr l);
  [DllImport("user32")] static extern bool EnumWindows(Each f, IntPtr l);
  [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  [DllImport("user32", SetLastError = true)] static extern IntPtr SetWindowsHookExW(int kind, IntPtr f, IntPtr library, uint thread);
  [DllImport("user32")] static extern bool UnhookWindowsHookEx(IntPtr h);
  [DllImport("user32")] static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, IntPtr l, uint f, uint ms, out IntPtr r);
  [DllImport("kernel32", CharSet = CharSet.Unicode, SetLastError = true)] static extern IntPtr LoadLibraryW(string f);
  [DllImport("kernel32", CharSet = CharSet.Ansi)] static extern IntPtr GetProcAddress(IntPtr l, string n);
  static readonly List<IntPtr> hooks = new List<IntPtr>(); static readonly AutoResetEvent word = new AutoResetEvent(false), done = new AutoResetEvent(false); static Action todo; static Thread keeper;
  // The hooks belong to the thread that set them and go with it, so they get one of their own.
  static void Do(Action what) { if (keeper == null) { keeper = new Thread(() => { while (true) { word.WaitOne(); todo(); done.Set(); } }) { IsBackground = true }; keeper.Start(); } todo = what; word.Set(); done.WaitOne(); }
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern uint RegisterWindowMessageW(string n);
  static readonly List<IntPtr> slowed = new List<IntPtr>();
  static bool Tell(IntPtr h, int ms) { IntPtr r; return SendMessageTimeoutW(h, RegisterWindowMessageW("winmakase slow"), new IntPtr(ms), IntPtr.Zero, 0, 5000, out r) != IntPtr.Zero && r.ToInt64() == 7351; }
  // Every thread with a window in these programs gets the library (slow.rs), and every window is told. How many took it.
  public static int Slow(string library, int[] programs, int ms) {
    var threads = new HashSet<uint>(); var windows = new List<IntPtr>(); EnumWindows((h, l) => { uint p; var t = GetWindowThreadProcessId(h, out p); if (programs.Contains((int)p)) { threads.Add(t); windows.Add(h); } return true; }, IntPtr.Zero); var error = 0;
    Do(() => { var lib = LoadLibraryW(library); var f = lib == IntPtr.Zero ? lib : GetProcAddress(lib, "slow"); if (f == IntPtr.Zero) { error = Marshal.GetLastWin32Error(); return; } foreach (var t in threads) { var h = SetWindowsHookExW(4, f, lib, t); if (h == IntPtr.Zero) error = Marshal.GetLastWin32Error(); else hooks.Add(h); } });
    if (error != 0) throw new Exception("Windows' error " + error); var took = windows.Where(h => Tell(h, ms)).ToArray(); slowed.AddRange(took); return took.Length;
  }
  public static void NotSlow() { foreach (var h in slowed) Tell(h, 0); slowed.Clear(); if (keeper != null) Do(() => { foreach (var h in hooks) UnhookWindowsHookEx(h); hooks.Clear(); }); }
  // Milliseconds until a window answers a message that asks nothing, -1 after 5 s.
  public static int Answers(long h) { return Answers(h, 0); }
  public static int Answers(long h, uint message) { var w = Stopwatch.StartNew(); IntPtr r; return SendMessageTimeoutW(new IntPtr(h), message, IntPtr.Zero, IntPtr.Zero, 0, 5000, out r) == IntPtr.Zero ? -1 : (int)w.ElapsedMilliseconds; }
}
