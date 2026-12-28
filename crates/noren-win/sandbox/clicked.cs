// Clicks for real, and says what Windows then tells a program like Noren: which events come, and when. For windows that open while
// something else has the keyboard and have never been in front since.
//
//     clicked.exe             opens a small tool window, which no window manager lists, and does one line of its input after the other:
//     away                    clicks on that window, so that it is in front
//     bare X Y                clicks there and says who is in front then
//     close HWND              asks that window to close
//     quick X Y HWND [KEYS]   clicks there, and as soon as that window is in front presses those keys together, by their numbers
//     click X Y HWND          clicks there. Whether the window was ever in front before, how long until it was, and the events until then
//                             and 250 ms on. The pointer stays where it is
using System; using System.Collections.Generic; using System.Diagnostics; using System.Runtime.InteropServices; using System.Drawing; using System.Text; using System.Threading; using System.Windows.Forms;

class Clicked {
  delegate void Event(IntPtr hook, uint e, IntPtr h, int o, int c, uint t, uint at);
  [DllImport("user32")] static extern IntPtr SetWinEventHook(uint a, uint b, IntPtr m, Event p, uint pid, uint tid, uint f);
  [DllImport("user32")] static extern IntPtr GetForegroundWindow(); [DllImport("user32")] static extern IntPtr GetDesktopWindow();
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32")] static extern bool SetCursorPos(int x, int y); [DllImport("user32")] static extern void mouse_event(uint f, int x, int y, uint d, UIntPtr e);
  [DllImport("user32")] static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l); [DllImport("user32")] static extern bool SetProcessDPIAware(); [DllImport("user32")] static extern void keybd_event(byte vk, byte scan, uint f, UIntPtr e); [DllImport("winmm")] static extern uint timeBeginPeriod(uint ms);
  const int X = 1650, Y = 880;
  class Away : Form { protected override CreateParams CreateParams { get { var c = base.CreateParams; c.ExStyle |= 0x80 | 8; return c; } } }

  static readonly Stopwatch clock = Stopwatch.StartNew(); static readonly HashSet<long> ever = new HashSet<long>();
  static readonly List<string> heard = new List<string>(); static long target; static double from; static Event keep = OnEvent; static IntPtr away; static Form form;

  static void OnEvent(IntPtr hook, uint e, IntPtr h, int o, int c, uint t, uint at) {
    var ms = clock.Elapsed.TotalMilliseconds; if (o != 0 && !(e == 0x8004)) return; if (e == 0x800B && h == IntPtr.Zero) return;
    lock (heard) {
      if (target == 0) return; var who = h.ToInt64() == target ? "it" : h == GetDesktopWindow() ? "desktop" : h == away ? "" : "other"; if (who == "" || who == "other" && e != 3) return;
      var name = (e == 3 ? "foreground" : e == 0x8004 ? "reorder" : e.ToString("X")) + ":" + who; if (!heard.Exists(s => s.StartsWith(name + "="))) heard.Add(name + "=" + (ms - from).ToString("0.0"));
    }
  }
  // Every window that is in front at any time, whether Windows tells of it or not.
  static void Watch() { while (true) { var h = GetForegroundWindow().ToInt64(); lock (ever) ever.Add(h); Thread.Sleep(1); } }
  static void Click(int x, int y) { SetCursorPos(x, y); mouse_event(1, 1, 1, 0, UIntPtr.Zero); mouse_event(2, 0, 0, 0, UIntPtr.Zero); mouse_event(4, 0, 0, 0, UIntPtr.Zero); }
  static double Until(IntPtr h, int ms) { var s = clock.Elapsed.TotalMilliseconds; while (GetForegroundWindow() != h) { if (clock.Elapsed.TotalMilliseconds - s > ms) return -1; Thread.Sleep(0); } return clock.Elapsed.TotalMilliseconds - s; }

  static void Obey() {
    for (var line = Console.ReadLine(); line != null; line = Console.ReadLine()) {
      // The first line can have a mark in front of it that tells of its encoding, or be nothing else when the input ends at once.
      var first = line.IndexOfAny("abcdefghijklmnopqrstuvwxyz".ToCharArray()); if (first < 0) continue; var w = line.Substring(first).Split(' '); if (w[0] == "away") { Click(X + 100, Y + 60); Console.WriteLine(Until(away, 1000) < 0 ? "no" : "ok"); continue; }
      if (w[0] == "close") { PostMessageW(new IntPtr(long.Parse(w[1])), 0x10, IntPtr.Zero, IntPtr.Zero); Console.WriteLine("ok"); continue; }
      int x = int.Parse(w[1]), y = int.Parse(w[2]);
      if (w[0] == "bare") { Click(x, y); Thread.Sleep(200); var s = new StringBuilder(200); GetClassNameW(GetForegroundWindow(), s, 200); Console.WriteLine("ok " + s); continue; }
      var h = new IntPtr(long.Parse(w[3])); if (w[0] == "quick") {
        Click(x, y); var there = Until(h, 1000) >= 0; for (var i = 4; i < w.Length; i++) keybd_event(byte.Parse(w[i]), 0, 0, UIntPtr.Zero); for (var i = w.Length - 1; i > 3; i--) keybd_event(byte.Parse(w[i]), 0, 2, UIntPtr.Zero);
        Console.WriteLine(there ? "ok" : "no"); continue;
      }
      bool was; lock (ever) was = ever.Contains(h.ToInt64()); var now = GetForegroundWindow() == h;
      lock (heard) { heard.Clear(); target = h.ToInt64(); from = clock.Elapsed.TotalMilliseconds; }
      Click(x, y); var took = Until(h, 1000); Thread.Sleep(250); lock (heard) { target = 0; Console.WriteLine("ok ever=" + (was ? 1 : 0) + " already=" + (now ? 1 : 0) + " front=" + took.ToString("0.0") + " " + string.Join(" ", heard)); }
    }
    form.BeginInvoke(new Action(form.Close));
  }
  [STAThread] static void Main() {
    SetProcessDPIAware(); timeBeginPeriod(1); Console.OutputEncoding = Encoding.ASCII;
    form = new Away { FormBorderStyle = FormBorderStyle.None, ShowInTaskbar = false, StartPosition = FormStartPosition.Manual, Location = new Point(X, Y), Size = new Size(200, 120), BackColor = Color.Gold };
    form.Shown += delegate {
      away = form.Handle; SetWinEventHook(3, 3, IntPtr.Zero, keep, 0, 0, 0); SetWinEventHook(8, 0x17, IntPtr.Zero, keep, 0, 0, 0); SetWinEventHook(0x8000, 0x8018, IntPtr.Zero, keep, 0, 0, 0);
      new Thread(Watch) { IsBackground = true }.Start(); new Thread(Obey) { IsBackground = true }.Start(); Console.WriteLine("ok");
    };
    Application.Run(form);
  }
}
