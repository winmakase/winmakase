// Plays a bar for one scenario: a window along the top of the screen that reserves the strip it covers, as Omarchy's bar
// does. It is the only program here that speaks to Explorer about the strip. Noren only hears of the new work area.
//
//     bar.exe        then one line on its input for each step: reserve HEIGHT, release
using System; using System.Drawing; using System.Runtime.InteropServices; using System.Threading; using System.Windows.Forms;

class Bar : Form {
  [StructLayout(LayoutKind.Sequential)] struct RECT { public int L, T, R, B; }
  [StructLayout(LayoutKind.Sequential)] struct APPBARDATA { public int size; public IntPtr hwnd; public uint message, edge; public RECT rect; public IntPtr data; }
  [DllImport("shell32")] static extern IntPtr SHAppBarMessage(uint what, ref APPBARDATA data);
  [DllImport("user32")] static extern bool SetProcessDPIAware();
  const uint New = 0, Remove = 1, QueryPos = 2, SetPos = 3, AtTop = 1;
  protected override bool ShowWithoutActivation { get { return true; } }
  // No activation, no taskbar button, always on top.
  protected override CreateParams CreateParams { get { var p = base.CreateParams; p.ExStyle |= 0x08000088; return p; } }
  Bar() { FormBorderStyle = FormBorderStyle.None; StartPosition = FormStartPosition.Manual; ShowInTaskbar = false; BackColor = Color.Orange; }
  APPBARDATA Data() { return new APPBARDATA { size = Marshal.SizeOf(typeof(APPBARDATA)), hwnd = Handle, message = 0x8001, edge = AtTop }; }
  void Reserve(int height) {
    var d = Data(); SHAppBarMessage(New, ref d); var s = Screen.PrimaryScreen.Bounds;
    d.rect = new RECT { L = s.Left, T = s.Top, R = s.Right, B = s.Top + height }; SHAppBarMessage(QueryPos, ref d);
    d.rect.B = d.rect.T + height; SHAppBarMessage(SetPos, ref d);
    SetBounds(d.rect.L, d.rect.T, d.rect.R - d.rect.L, height); Show();
  }
  void Release() { Hide(); var d = Data(); SHAppBarMessage(Remove, ref d); }
  [STAThread] static void Main() {
    SetProcessDPIAware(); var bar = new Bar(); var made = bar.Handle; Console.WriteLine("ok " + made);
    new Thread(() => {
      string line;
      while ((line = Console.ReadLine()) != null) {
        // The first line begins with a byte order mark, which is three other letters when our console reads
        // the old code page. Until 24 December 2026 the first strip was not reserved because of it.
        var words = line.Trim().Split(' '); var known = true;
        bar.Invoke((Action)(() => { if (words[0].EndsWith("reserve")) bar.Reserve(int.Parse(words[1])); else if (words[0].EndsWith("release")) bar.Release(); else known = false; }));
        Console.WriteLine(known ? "ok" : "what: " + line);
      }
      bar.Invoke((Action)(() => { bar.Release(); Application.Exit(); }));
    }) { IsBackground = true }.Start();
    Application.Run();
  }
}
