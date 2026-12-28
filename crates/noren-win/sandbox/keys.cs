// Plays the stand-in for one scenario: it catches a chord with a keyboard hook, gets the right to move the foreground
// from a hotkey, and asks noren-try for the focus. Keys belong to the stand-in, so there is no hook and no hotkey in
// noren-win. In the product both are one process; here the right is handed on with AllowSetForegroundWindow, and a pipe
// lies between the two.
//
//     keys.exe NOREN-TRY PROFILE leader|claim ROUNDS
//     keys.exe hook MS        a second program that hears every key first, takes so long for each and passes it on, until its input ends
//
// leader: the leader key itself is the hotkey, and the hook lets it through (design decision 10).
// claim:  the hook swallows the chord and presses a key no keyboard has, which is the hotkey. The stand-in does this now.
using System; using System.Collections.Generic; using System.Diagnostics; using System.Runtime.InteropServices; using System.Threading;

static class Keys {
  const int F13 = 0x7C, Digit = 0x31, Letter = 0x4A, Claim = 0x97, WM_HOTKEY = 0x312, Chord = 0x8000;
  [StructLayout(LayoutKind.Sequential)] struct MSG { public IntPtr hwnd; public uint message; public IntPtr w, l; public uint time; public int x, y; }
  [StructLayout(LayoutKind.Sequential)] struct KBD { public uint vk, scan, flags, time; public IntPtr extra; }
  [StructLayout(LayoutKind.Explicit, Size = 40)] struct INPUT { [FieldOffset(0)] public int type; [FieldOffset(8)] public ushort vk; [FieldOffset(12)] public uint flags; }
  delegate IntPtr Hook(int code, IntPtr w, IntPtr l);
  [DllImport("user32")] static extern IntPtr SetWindowsHookExW(int id, Hook f, IntPtr m, uint t);
  [DllImport("user32")] static extern IntPtr CallNextHookEx(IntPtr h, int c, IntPtr w, IntPtr l);
  [DllImport("user32")] static extern int GetMessageW(out MSG m, IntPtr h, uint a, uint b);
  [DllImport("user32")] static extern bool PostThreadMessageW(uint t, uint m, IntPtr w, IntPtr l);
  [DllImport("user32")] static extern bool RegisterHotKey(IntPtr h, int id, uint mods, uint vk);
  [DllImport("user32")] static extern bool AllowSetForegroundWindow(int pid);
  [DllImport("user32")] static extern uint SendInput(int n, INPUT[] i, int size);
  [DllImport("kernel32")] static extern IntPtr GetModuleHandleW(IntPtr n);
  [DllImport("kernel32")] static extern uint GetCurrentThreadId();

  static Process noren; static bool claim, leader, allowed; static uint loop; static string request;
  static readonly AutoResetEvent sent = new AutoResetEvent(false); static Hook hook = OnKey;

  static INPUT Key(int vk, bool up) { return new INPUT { type = 1, vk = (ushort)vk, flags = up ? 2u : 0u }; }
  static void Send(params INPUT[] keys) { SendInput(keys.Length, keys, Marshal.SizeOf(typeof(INPUT))); }

  static IntPtr OnKey(int code, IntPtr w, IntPtr l) {
    if (code == 0) {
      var k = (KBD)Marshal.PtrToStructure(l, typeof(KBD)); var down = (int)w == 0x100 || (int)w == 0x104;
      if (k.vk == F13) { leader = down; if (claim) return (IntPtr)1; }
      if (k.vk == Digit && (leader || !down)) {
        if (down && claim) Send(Key(Claim, false), Key(Claim, true)); else if (down) PostThreadMessageW(loop, Chord, IntPtr.Zero, IntPtr.Zero);
        return (IntPtr)1;
      }
    }
    return CallNextHookEx(IntPtr.Zero, code, w, l);
  }
  static void Pass() { allowed = AllowSetForegroundWindow(noren.Id); noren.StandardInput.WriteLine(request); noren.StandardInput.Flush(); sent.Set(); }
  static string Ask(string line) { noren.StandardInput.WriteLine(line); noren.StandardInput.Flush(); return noren.StandardOutput.ReadLine() ?? "no answer"; }
  static void Must(string line) { var a = Ask(line); if (!a.StartsWith("ok")) Console.WriteLine("TROUBLE " + line + ": " + a); }
  static void Exactly(Stopwatch w, double ms) { while (w.Elapsed.TotalMilliseconds < ms) if (ms - w.Elapsed.TotalMilliseconds > 20) Thread.Sleep(1); else Thread.SpinWait(20); }

  static int slow; static Hook passes = delegate(int code, IntPtr w, IntPtr l) { if (slow > 0) Thread.Sleep(slow); return CallNextHookEx(IntPtr.Zero, code, w, l); };
  static int Listen(int ms) {
    slow = ms; new Thread(() => { Console.In.ReadToEnd(); Environment.Exit(0); }) { IsBackground = true }.Start();
    Console.WriteLine(SetWindowsHookExW(13, passes, GetModuleHandleW(IntPtr.Zero), 0) == IntPtr.Zero ? "no hook" : "ok"); MSG m; while (GetMessageW(out m, IntPtr.Zero, 0, 0) > 0) { } return 0;
  }

  static int Main(string[] a) {
    if (a[0] == "hook") return Listen(int.Parse(a[1]));
    claim = a[2] == "claim"; var rounds = int.Parse(a[3]);
    noren = Process.Start(new ProcessStartInfo(a[0], "--profile " + a[1]) { UseShellExecute = false, CreateNoWindow = true, RedirectStandardInput = true, RedirectStandardOutput = true, WorkingDirectory = "C:\\Windows" });
    var hooks = new Thread(() => {
      loop = GetCurrentThreadId(); if (SetWindowsHookExW(13, hook, GetModuleHandleW(IntPtr.Zero), 0) == IntPtr.Zero) Console.WriteLine("TROUBLE no hook");
      if (!RegisterHotKey(IntPtr.Zero, 1, 0, claim ? (uint)Claim : (uint)F13)) Console.WriteLine("TROUBLE no hotkey");
      sent.Set(); MSG m; while (GetMessageW(out m, IntPtr.Zero, 0, 0) > 0) if (m.message == Chord || claim && m.message == WM_HOTKEY) Pass();
    }) { IsBackground = true, Priority = ThreadPriority.Highest };
    hooks.Start(); sent.WaitOne();
    Must("app a"); Must("app b"); Must("workspace 2"); Must("settle"); Must("app c"); Must("focus a"); Must("settle"); Must("rest");
    Ask("heard KEY");
    // Between two windows of one workspace, and between two workspaces.
    foreach (var way in new[] { new[] { "focus b", "b", "focus a", "a" }, new[] { "workspace 2", "c", "workspace 1", "a" } }) {
      foreach (var delay in new[] { 0, 2, 5, 10, 20, 50 }) {
        int reached = 0, lost = 0, refused = 0; var where = new List<string>();
        for (var i = 0; i < rounds; i++) {
          var at = i % 2 * 2; request = way[at]; var target = way[at + 1];
          Send(Key(F13, false)); Thread.Sleep(15);
          var w = Stopwatch.StartNew(); Send(Key(Digit, false)); Exactly(w, delay); Send(Key(Letter, false), Key(Letter, true));
          Send(Key(Digit, true), Key(F13, true));
          if (!sent.WaitOne(2000)) { Console.WriteLine("TROUBLE the chord was not caught"); return 1; }
          if (!allowed) refused++;
          noren.StandardOutput.ReadLine(); Must("settle"); Must("rest 60"); Must("expect front=" + target);
          var heard = Ask("heard KEY"); var got = heard.Contains(target + " KEY " + Letter + " "); 
          if (got) reached++; else if (!heard.Contains(" KEY " + Letter + " ")) lost++; else where.Add(i.ToString());
        }
        Console.WriteLine("KEYS " + way[0].Split(' ')[0] + " after=" + delay + " of=" + rounds + " reached=" + reached + " elsewhere=" + where.Count + " nowhere=" + lost + " notallowed=" + refused);
      }
    }
    noren.StandardInput.WriteLine("quit"); noren.StandardInput.Close(); Console.WriteLine("ENDED " + noren.StandardOutput.ReadToEnd().Trim()); noren.WaitForExit(5000); return 0;
  }
}
