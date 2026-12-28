using System; using System.Diagnostics; using System.Drawing; using System.IO; using System.Runtime.InteropServices; using System.Windows.Forms;
// What a program does when its tray icon is clicked: its hidden window takes the keyboard and shows a menu.
// TrayMenu <windows|forms|window> <file>: a menu of Windows, one that a toolkit draws, or one of Windows after which it opens a window.
// TrayMenu icon <file> <windows|forms|none> <colour>: has an icon in the tray, all in one colour, and waits for clicks on it.
class TrayMenu : Form {
  [DllImport("user32")] static extern void mouse_event(uint f, int x, int y, uint d, UIntPtr e);
  [DllImport("user32")] static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32")] static extern IntPtr CreatePopupMenu();
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern bool AppendMenuW(IntPtr m, uint f, UIntPtr id, string s);
  [DllImport("user32")] static extern int TrackPopupMenu(IntPtr m, uint f, int x, int y, int r, IntPtr h, IntPtr rc);
  [DllImport("user32")] static extern short GetAsyncKeyState(int key);
  static string file; static Stopwatch clock = Stopwatch.StartNew();
  static void Say(string s) { File.AppendAllText(file, clock.ElapsedMilliseconds + " " + s + "\r\n"); }
  protected override void SetVisibleCore(bool on) { base.SetVisibleCore(false); }
  static void InTray(string kind, string colour, IntPtr h) {
    var picture = new Bitmap(16, 16); using (var g = Graphics.FromImage(picture)) g.Clear(Color.FromName(colour));
    var icon = new NotifyIcon { Icon = System.Drawing.Icon.FromHandle(picture.GetHicon()), Text = "Has " + kind, Visible = true };
    icon.MouseUp += delegate(object o, MouseEventArgs e) { Say("heard " + e.Button + ", a button is down " + ((GetAsyncKeyState(1) | GetAsyncKeyState(2)) < 0)); };
    if (kind == "forms") {
      var strip = new ContextMenuStrip(); foreach (var s in new[] { "One", "Two", "Three" }) strip.Items.Add(s).Click += delegate { Say("chosen"); };
      strip.Opened += delegate { Say("open"); }; strip.Closed += delegate { Say("closed"); }; icon.ContextMenuStrip = strip;
    }
    if (kind == "windows") icon.MouseUp += delegate(object o, MouseEventArgs e) {
      if (e.Button != MouseButtons.Right) return;
      var m = CreatePopupMenu(); foreach (var s in new[] { "One", "Two", "Three" }) AppendMenuW(m, 0, (UIntPtr)7, s);
      SetForegroundWindow(h); Say("keyboard " + (GetForegroundWindow() == h)); Say("open"); var at = Cursor.Position; var chosen = TrackPopupMenu(m, 0x102, at.X, at.Y, 0, h, IntPtr.Zero); if (chosen != 0) Say("chosen"); Say("closed");
    };
    Say("ready"); Application.Run();
  }
  [STAThread] static void Main(string[] a) {
    file = a[1]; var hidden = new TrayMenu { ShowInTaskbar = false, Text = "hidden" }; var h = hidden.Handle;
    if (a[0] == "icon") { InTray(a[2], a[3], h); return; }
    mouse_event(1, 0, 0, 0, UIntPtr.Zero); SetForegroundWindow(h); Say("keyboard " + (GetForegroundWindow() == h));
    if (a[0] == "forms") {
      var strip = new ContextMenuStrip(); foreach (var s in new[] { "One", "Two", "Three" }) strip.Items.Add(s);
      strip.Closed += delegate { Say("closed"); var t = new Timer { Interval = 5000 }; t.Tick += delegate { Application.Exit(); }; t.Start(); };
      strip.Show(new Point(60, 900)); Say("open"); Application.Run(); return;
    }
    var m = CreatePopupMenu(); foreach (var s in new[] { "One", "Two", "Three" }) AppendMenuW(m, 0, (UIntPtr)7, s);
    Say("open"); var chosen = TrackPopupMenu(m, 0x100, 60, 900, 0, h, IntPtr.Zero); Say("closed");
    if (a[0] == "window" && chosen != 0) { System.Threading.Thread.Sleep(100); var w = new Form { Text = "Chosen", StartPosition = FormStartPosition.Manual, Location = new Point(40, 300), Size = new Size(300, 200) }; w.Shown += delegate { SetForegroundWindow(w.Handle); Say("window"); }; Application.Run(w); return; }
    var end = new Timer { Interval = 5000 }; end.Tick += delegate { Application.Exit(); }; end.Start(); Application.Run();
  }
}
