using System; using System.Collections.Generic; using System.Diagnostics; using System.Drawing; using System.Runtime.InteropServices; using System.Text; using System.Threading; using System.Windows.Forms;
public static class Clip {
  [DllImport("user32", SetLastError = true)] static extern bool OpenClipboard(IntPtr w);
  [DllImport("user32")] static extern bool CloseClipboard();
  [DllImport("user32")] static extern bool EmptyClipboard();
  [DllImport("user32", SetLastError = true)] static extern IntPtr SetClipboardData(uint f, IntPtr h);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern uint RegisterClipboardFormatW(string n);
  [DllImport("user32")] static extern IntPtr GetOpenClipboardWindow();
  [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr w, out uint p);
  [DllImport("kernel32")] static extern IntPtr GlobalAlloc(uint f, UIntPtr n);
  [DllImport("kernel32")] static extern IntPtr GlobalLock(IntPtr h);
  [DllImport("kernel32")] static extern bool GlobalUnlock(IntPtr h);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr CreateWindowExW(uint x, string c, string n, uint s, int l, int t, int w, int h, IntPtr p, IntPtr m, IntPtr i, IntPtr v);
  static Form owner;
  static void Open() { if (owner == null) owner = new Form(); IntPtr w = owner.Handle; for (int i = 0; i < 500; i++) { if (OpenClipboard(w)) return; Thread.Sleep(5); } throw new Exception("the clipboard never came free"); }
  static void Put(uint f, byte[] b) { IntPtr h = GlobalAlloc(2, (UIntPtr)(uint)b.Length); Marshal.Copy(b, 0, GlobalLock(h), b.Length); GlobalUnlock(h); if (SetClipboardData(f, h) == IntPtr.Zero) throw new Exception("cannot copy"); }
  // A mark is "name" (there, one byte), "name=0", "name=1", or "name=?": announced, but never delivered.
  static void Mark(string m) { string[] p = m.Split('='); uint f = RegisterClipboardFormatW(p[0]); if (p.Length == 1) Put(f, new byte[1]); else if (p[1] == "?") SetClipboardData(f, IntPtr.Zero); else Put(f, BitConverter.GetBytes(int.Parse(p[1]))); }
  // Later is how many ms after the copy its mark comes, and 0 for together with it.
  public static void Text(string t, string mark, int later, int hold) {
    Open(); EmptyClipboard(); Put(13, Encoding.Unicode.GetBytes(t + "\0")); if (mark != "" && later == 0) Mark(mark); CloseClipboard();
    if (later > 0) { Thread.Sleep(later); Open(); Mark(mark); CloseClipboard(); }
    if (hold > 0) { Open(); Thread.Sleep(hold); CloseClipboard(); }
  }
  public static void Picture(int w, int h) {
    using (Bitmap b = new Bitmap(w, h)) { using (Graphics g = Graphics.FromImage(b)) { g.Clear(Color.FromArgb(200, 30, 60)); g.FillRectangle(Brushes.Gold, 0, 0, w / 2, h / 2); } Clipboard.SetImage(b); }
  }
  // Like Text, for a picture in one colour that goes by its width.
  static byte[] Dib(int w, int h) {
    int row = (w * 3 + 3) / 4 * 4; byte[] b = new byte[40 + row * h]; for (int i = 40; i < b.Length; i++) b[i] = (byte)w;
    BitConverter.GetBytes(40).CopyTo(b, 0); BitConverter.GetBytes(w).CopyTo(b, 4); BitConverter.GetBytes(h).CopyTo(b, 8); b[12] = 1; b[14] = 24; return b;
  }
  public static void Pixels(int w, int h, string mark, int later) { Both(null, w, h, mark, later); }
  // A text and a picture in one copy, as a spreadsheet does it.
  public static void Both(string t, int w, int h, string mark, int later) {
    Open(); EmptyClipboard(); if (t != null) Put(13, Encoding.Unicode.GetBytes(t + "\0")); Put(8, Dib(w, h)); if (mark != "" && later == 0) Mark(mark); CloseClipboard();
    if (later > 0) { Thread.Sleep(later); Open(); Mark(mark); CloseClipboard(); }
  }
  // A copy that is only announced, as Office does it: the text is handed over when somebody asks. Good for 20 seconds.
  class Announcer : Form {
    public string text; public static int asked;
    protected override void WndProc(ref Message m) { if (m.Msg == 0x305) { asked++; Put(13, Encoding.Unicode.GetBytes(text + "\0")); return; } base.WndProc(ref m); }
  }
  public static int Asked { get { return Announcer.asked; } }
  public static void Announced(string t) {
    Thread n = new Thread(delegate() { Announcer f = new Announcer(); f.text = t; IntPtr w = f.Handle; while (!OpenClipboard(w)) Thread.Sleep(5); EmptyClipboard(); SetClipboardData(13, IntPtr.Zero); CloseClipboard(); System.Windows.Forms.Timer end = new System.Windows.Forms.Timer(); end.Interval = 20000; end.Tick += delegate { Application.ExitThread(); }; end.Start(); Application.Run(); });
    n.SetApartmentState(ApartmentState.STA); n.IsBackground = true; n.Start();
  }
  public static void Clear() { Open(); EmptyClipboard(); CloseClipboard(); }
  // The longest time in which nobody else could open the clipboard, and who had it open for how long altogether. With a window of its
  // own: without one, Windows lets it in beside anybody else who has none, and then it sees nothing and breaks their reading.
  static volatile bool sampling; static Thread sampler; static double longest; static Dictionary<string, double> held, pieces;
  static string Holder() { uint p; IntPtr w = GetOpenClipboardWindow(); if (w == IntPtr.Zero) return "somebody without a window"; GetWindowThreadProcessId(w, out p); try { return Process.GetProcessById((int)p).ProcessName; } catch { return "somebody gone"; } }
  public static void Watch() {
    sampling = true; longest = 0; held = new Dictionary<string, double>(); pieces = new Dictionary<string, double>(); string who = ""; double since = 0;
    sampler = new Thread(delegate() { IntPtr me = CreateWindowExW(0, "STATIC", null, 0, 0, 0, 0, 0, (IntPtr)(-3), IntPtr.Zero, IntPtr.Zero, IntPtr.Zero); Stopwatch s = Stopwatch.StartNew(); double last = 0; while (sampling) {
      if (OpenClipboard(me)) { CloseClipboard(); s.Restart(); last = 0; who = ""; } else { string h = Holder(); double now = s.Elapsed.TotalMilliseconds, before; longest = Math.Max(longest, now); held.TryGetValue(h, out before); held[h] = before + now - last; if (h != who) { who = h; since = last; } pieces.TryGetValue(h, out before); pieces[h] = Math.Max(before, now - since); last = now; }
      Thread.Sleep(1); } }); sampler.Start();
  }
  public static double Longest() { sampling = false; sampler.Join(); return Math.Round(longest); }
  // The longest piece of anybody but the one who copies.
  public static double Others(string copier) { double most = 0; foreach (KeyValuePair<string, double> h in pieces) if (h.Key != copier) most = Math.Max(most, h.Value); return Math.Round(most); }
  public static string Held() { string t = ""; foreach (KeyValuePair<string, double> h in held) t += h.Key + " " + Math.Round(h.Value) + " ms, "; return t.TrimEnd(',', ' '); }
}
