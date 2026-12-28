// Which way of moving the foreground works, from a thread that was not pressed for. A probe: noren-win's own way is in
// desk.rs. The foreground belongs to another program, and keys were just typed there by a third one.
//
//     front.exe HWND HWND TRIES        two windows of two other programs
//
// bare     SetForegroundWindow on the desk's thread
// empty    an empty mouse input first
// tap      a spare key that is a hotkey of the desk's thread, and the call inside its WM_HOTKEY
// second-  the same, when another thread of this process has just received a hotkey of its own
// gate-    the same, when that thread is the stand-in's: a keyboard hook that swallows the chord, presses its own CLAIM
//          and then takes no key until the foreground has changed or 50 ms are over (winmakase-hypr's hook.rs)
// gate-its-own-thread   the desk names the window, and the stand-in's thread makes the call inside its WM_HOTKEY
using System; using System.Collections.Generic; using System.Diagnostics; using System.Linq; using System.Runtime.InteropServices; using System.Text.RegularExpressions; using System.Threading;

static class Front {
  const int Claim = 0x97, Spare = 0x98, Second = 0x9A, Chord = 0x9B, Letter = 0x4A, WM_HOTKEY = 0x312, WAIT = 0x8000, HOOK = 0x8001, UNHOOK = 0x8002, OURS = 0x574D4B48;
  [StructLayout(LayoutKind.Sequential)] struct MSG { public IntPtr hwnd; public uint message; public IntPtr w, l; public uint time; public int x, y; }
  [StructLayout(LayoutKind.Sequential)] struct KBD { public uint vk, scan, flags, time; public IntPtr extra; }
  [StructLayout(LayoutKind.Explicit, Size = 40)] struct INPUT { [FieldOffset(0)] public int type; [FieldOffset(8)] public ushort vk; [FieldOffset(12)] public uint flags; [FieldOffset(24)] public IntPtr keyExtra; [FieldOffset(32)] public IntPtr mouseExtra; }
  delegate IntPtr Hook(int code, IntPtr w, IntPtr l); delegate void Win(IntPtr h, uint e, IntPtr w, int o, int c, uint t, uint ms);
  [DllImport("user32")] static extern IntPtr SetWindowsHookExW(int id, Hook f, IntPtr m, uint t);
  [DllImport("user32")] static extern bool UnhookWindowsHookEx(IntPtr h);
  [DllImport("user32")] static extern IntPtr CallNextHookEx(IntPtr h, int c, IntPtr w, IntPtr l);
  [DllImport("user32")] static extern IntPtr SetWinEventHook(uint a, uint b, IntPtr m, Win f, uint p, uint t, uint flags);
  [DllImport("user32")] static extern int GetMessageW(out MSG m, IntPtr h, uint a, uint b);
  [DllImport("user32")] static extern bool PeekMessageW(out MSG m, IntPtr h, uint a, uint b, uint remove);
  [DllImport("user32")] static extern uint MsgWaitForMultipleObjectsEx(uint n, IntPtr h, uint ms, uint mask, uint flags);
  [DllImport("user32")] static extern bool PostThreadMessageW(uint t, uint m, IntPtr w, IntPtr l);
  [DllImport("user32")] static extern bool RegisterHotKey(IntPtr h, int id, uint mods, uint vk);
  [DllImport("user32")] static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32")] static extern uint SendInput(int n, INPUT[] i, int size);
  [DllImport("user32")] static extern bool SystemParametersInfoW(uint a, uint b, out int v, uint f);
  [DllImport("kernel32")] static extern IntPtr GetModuleHandleW(IntPtr n);
  [DllImport("kernel32")] static extern uint GetCurrentThreadId();

  static void Tap(int vk, int extra) { Send(new INPUT { type = 1, vk = (ushort)vk, keyExtra = (IntPtr)extra }, new INPUT { type = 1, vk = (ushort)vk, flags = 2, keyExtra = (IntPtr)extra }); }
  static void Send(params INPUT[] i) { SendInput(i.Length, i, Marshal.SizeOf(typeof(INPUT))); }
  static double Ms(long from) { return (Stopwatch.GetTimestamp() - from) * 1000.0 / Stopwatch.Frequency; }
  static void Own(int vk) { for (uint m = 0; m < 16; m++) if (!RegisterHotKey(IntPtr.Zero, (int)m + 1, m, (uint)vk)) Console.WriteLine("TROUBLE no hotkey " + vk + " with " + m); }
  static void Start(ThreadStart what, bool first) { var t = new Thread(what) { IsBackground = true }; if (first) t.Priority = ThreadPriority.Highest; t.Start(); }

  // The stand-in's side.
  static uint second, standin; static IntPtr hooked; static Hook hook = OnKey; static Win front = OnFront;
  static readonly AutoResetEvent go = new AutoResetEvent(false), gate = new AutoResetEvent(false), named = new AutoResetEvent(false);
  static volatile bool itsOwn; static IntPtr name; static int came, asked, agreed;
  static IntPtr OnKey(int code, IntPtr w, IntPtr l) {
    if (code == 0) {
      var k = (KBD)Marshal.PtrToStructure(l, typeof(KBD)); var down = (int)w == 0x100 || (int)w == 0x104;
      if (k.vk == Claim && !down) return (IntPtr)1;
      if (k.vk == Chord) { if (down) { gate.Reset(); Tap(Claim, OURS); go.Set(); PostThreadMessageW(standin, WAIT, IntPtr.Zero, IntPtr.Zero); } return (IntPtr)1; }
    }
    return CallNextHookEx(IntPtr.Zero, code, w, l);
  }
  static void OnFront(IntPtr h, uint e, IntPtr w, int o, int c, uint t, uint ms) { if (GetForegroundWindow() == w) gate.Set(); }
  static void StandIn() {
    standin = GetCurrentThreadId(); Own(Claim); MSG m;
    while (GetMessageW(out m, IntPtr.Zero, 0, 0) > 0) {
      if (m.message == HOOK) hooked = SetWindowsHookExW(13, hook, GetModuleHandleW(IntPtr.Zero), 0);
      if (m.message == UNHOOK) UnhookWindowsHookEx(hooked);
      if (m.message == WM_HOTKEY) { came++; if (itsOwn) { if (named.WaitOne(50)) { asked++; said = SetForegroundWindow(name); if (said) agreed++; } } }
      if (m.message == WAIT && !itsOwn) gate.WaitOne(50);
    }
  }
  static void SecondThread() { second = GetCurrentThreadId(); Own(Second); MSG m; while (GetMessageW(out m, IntPtr.Zero, 0, 0) > 0) if (m.message == WM_HOTKEY) go.Set(); }
  static void Watch() { SetWinEventHook(3, 3, IntPtr.Zero, front, 0, 0, 0); MSG m; while (GetMessageW(out m, IntPtr.Zero, 0, 0) > 0) { } }

  // The desk's side.
  static double pressed; static volatile bool said;
  static double Move(string how, IntPtr to) {
    var from = Stopwatch.GetTimestamp(); pressed = -1; said = false; MSG m;
    if (how == "empty") Send(new INPUT { type = 0, mouseExtra = (IntPtr)6379 });
    if (how == "bare" || how == "empty") said = SetForegroundWindow(to);
    if (how == "its-own-thread") { name = to; named.Set(); }
    if (how == "tap") {
      Tap(Spare, 0);
      while (pressed < 0 && Ms(from) < 150) {
        MsgWaitForMultipleObjectsEx(0, IntPtr.Zero, 5, 0x4FF, 4);
        while (PeekMessageW(out m, IntPtr.Zero, 0, 0, 1)) if (m.message == WM_HOTKEY) { pressed = Ms(from); said = SetForegroundWindow(to); }
      }
    }
    while (Ms(from) < 150) { if (GetForegroundWindow() == to) return Ms(from); Thread.SpinWait(50); }
    return -1;
  }
  static string Stats(List<double> v) { v.Sort(); return v.Count == 0 ? "none" : string.Format("p50 {0:0.0} p95 {1:0.0} max {2:0.0}", v[(v.Count - 1) / 2], v[(int)Math.Ceiling(v.Count * 0.95) - 1], v[v.Count - 1]); }

  static int Main(string[] a) {
    if (a[0] == "type") { string l; while ((l = Console.ReadLine()) != null) { foreach (Match k in Regex.Matches(l, "[0-9]+")) Tap(int.Parse(k.Value), 0); /* the first line begins with a byte order mark */ Console.WriteLine("ok"); } return 0; }
    var one = (IntPtr)long.Parse(a[0]); var two = (IntPtr)long.Parse(a[1]); var tries = int.Parse(a[2]);
    var typist = Process.Start(new ProcessStartInfo(Process.GetCurrentProcess().MainModule.FileName, "type") { UseShellExecute = false, CreateNoWindow = true, RedirectStandardInput = true, RedirectStandardOutput = true, WorkingDirectory = "C:\\Windows" });
    Action<string> press = keys => { typist.StandardInput.WriteLine(keys); typist.StandardInput.Flush(); };
    Action answered = () => { if (typist.StandardOutput.ReadLine() != "ok") throw new Exception("nobody types"); };
    int lockout; SystemParametersInfoW(0x2000, 0, out lockout, 0); Console.WriteLine("LOCK foreground lock timeout " + lockout + " ms");
    Start(StandIn, true); Start(SecondThread, true); Start(Watch, true); Own(Spare); Thread.Sleep(200);
    var ways = new[] { "bare", "empty", "tap", "second-bare", "second-tap", "gate-bare", "gate-tap", "gate-its-own-thread" };
    var took = ways.ToDictionary(w => w, w => new List<double>()); var key = ways.ToDictionary(w => w, w => new List<double>()); var lied = ways.ToDictionary(w => w, w => 0);
    Console.WriteLine("LOCK first taps " + Move("tap", one) + " " + pressed + " " + Move("tap", two) + " " + pressed); var missing = 0;
    // In blocks, and those in turn, so that no way has the machine at its best or at its worst.
    for (var block = 0; block < 4; block++) foreach (var way in ways) {
      var gated = way.StartsWith("gate-"); var how = way.Replace("gate-", "").Replace("second-", ""); itsOwn = how == "its-own-thread";
      if (gated) { PostThreadMessageW(standin, HOOK, IntPtr.Zero, IntPtr.Zero); Thread.Sleep(50); }
      for (var i = 0; i < tries / 4; i++) {
        var to = GetForegroundWindow() == one ? two : one; press(Letter + " " + Letter); answered(); Thread.Sleep(20); go.Reset(); named.Reset();
        // Who types a chord is held up at the gate with it, so his answer is not waited for until the try is over.
        var chord = way.Contains("-"); if (chord) press((gated ? Chord : Second).ToString());
        if (chord && !go.WaitOne(1000)) { Console.WriteLine("TROUBLE no chord came, " + way + " " + block + " " + i + ", hook " + hooked + ", in front " + GetForegroundWindow()); answered(); if (++missing > 5) break; continue; }
        var ms = Move(how, to); if (ms >= 0) took[way].Add(ms); else if (said) lied[way]++;
        if (pressed >= 0) key[way].Add(pressed); if (chord) answered(); Thread.Sleep(40);
      }
      if (gated) { PostThreadMessageW(standin, UNHOOK, IntPtr.Zero, IntPtr.Zero); Thread.Sleep(60); }
    }
    foreach (var way in ways) Console.WriteLine("FRONT " + way + " became=" + took[way].Count + " of=" + tries / 4 * 4 + " said-yes-but-did-not=" + lied[way] + " ms: " + Stats(took[way]) + (key[way].Count > 0 ? ", of which until the key came: " + Stats(key[way]) : ""));
    Console.WriteLine("LOCK the stand-in's thread got " + came + " hotkeys for " + 3 * tries + " chords; on its own it was given a window " + asked + " times and Windows agreed " + agreed + " times");
    typist.StandardInput.Close(); return 0;
  }
}
