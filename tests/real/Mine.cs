using System; using System.Drawing; using System.Runtime.InteropServices; using System.Threading; using System.Windows.Forms;
// The one window that this opens, on a thread of its own, with a box for text. It counts the clicks it gets.
public static class Mine {
  [DllImport("user32")] static extern bool ShowWindow(IntPtr h, int how);
  static Form f; static TextBox box; public static volatile int Clicks; public static long Handle;
  public static void Open() {
    var ready = new ManualResetEvent(false);
    var t = new Thread(delegate() { f = new Form { Text = "A test of Winmakase", Size = new Size(640, 400), StartPosition = FormStartPosition.CenterScreen, BackColor = Color.SteelBlue }; box = new TextBox { Dock = DockStyle.Top }; f.Controls.Add(box);
      f.MouseDown += delegate { Clicks++; box.Focus(); }; // Whoever starts this may do it with its console hidden, and then Windows hides the first window that it shows as well. The second time it is shown.
      f.Shown += delegate { Handle = f.Handle.ToInt64(); ShowWindow(f.Handle, 1); f.Activate(); ready.Set(); }; Application.Run(f); });
    t.IsBackground = true; t.SetApartmentState(ApartmentState.STA); t.Start(); ready.WaitOne(10000);
  }
  public static string Text() { return (string)f.Invoke(new Func<string>(delegate { return box.Text; })); }
  public static void Close() { if (f != null && !f.IsDisposed) f.Invoke(new Action(f.Close)); }
}
