// A program with a window that nobody sees, which takes its time over Windows' word that the space for windows has changed, as programs do that have just woken with the monitors. It writes down each such word.
using System; using System.Diagnostics; using System.Drawing; using System.IO; using System.Runtime.InteropServices; using System.Threading; using System.Windows.Forms;
class Slow : Form {
  static int wait; static string file; static readonly Stopwatch clock = Stopwatch.StartNew();
  [DllImport("user32")] static extern bool SystemParametersInfoW(int a, int b, ref Rectangle r, int c);
  static void Say(string what) { using (var s = new FileStream(file, FileMode.Append, FileAccess.Write, FileShare.ReadWrite)) using (var w = new StreamWriter(s)) w.WriteLine(DateTime.Now.ToString("HH:mm:ss.fff") + " " + what); }
  protected override void SetVisibleCore(bool on) { if (!IsHandleCreated) { CreateHandle(); Say("ready"); } base.SetVisibleCore(false); }
  protected override void WndProc(ref Message m) {
    if (m.Msg == 0x1A && m.WParam.ToInt64() == 0x2F) { var r = new Rectangle(); SystemParametersInfoW(0x30, 0, ref r, 0); Say("space " + r.Left + "," + r.Top + "," + r.Width + "," + r.Height); Thread.Sleep(wait); }
    base.WndProc(ref m);
  }
  static void Main(string[] a) { wait = int.Parse(a[0]); file = a[1]; Application.Run(new Slow()); }
}
