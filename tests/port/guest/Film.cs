// Every frame that Windows puts on the screen, by Desktop Duplication: small copies with their times, and what differs.
using System; using System.Collections.Generic; using System.Diagnostics; using System.Drawing; using System.Drawing.Imaging; using System.Runtime.InteropServices; using System.Text; using System.Threading;
public static class Film {
  [DllImport("dxgi")] static extern int CreateDXGIFactory1(ref Guid id, out IntPtr f);
  [DllImport("d3d11")] static extern int D3D11CreateDevice(IntPtr adapter, int type, IntPtr sw, uint flags, IntPtr levels, uint n, uint sdk, out IntPtr dev, out int level, out IntPtr ctx);
  [StructLayout(LayoutKind.Sequential)] struct Info { public long Present, Mouse; public uint Frames; public int Coalesced, Masked, X, Y, Vis; public uint Meta, Shape; }
  [StructLayout(LayoutKind.Sequential)] struct Tex { public uint W, H, Mips, Array, Format, Samples, Quality, Usage, Bind, Cpu, Misc; }
  [StructLayout(LayoutKind.Sequential)] struct Map { public IntPtr Data; public uint Row, Depth; }
  [StructLayout(LayoutKind.Sequential)] struct Box { public uint L, T, F, R, B, K; }
  delegate int Q(IntPtr o, ref Guid id, out IntPtr r); delegate uint Rel(IntPtr o); delegate int Enum(IntPtr o, uint i, out IntPtr r);
  delegate int Dup(IntPtr o, IntPtr dev, out IntPtr r); delegate int Acq(IntPtr o, uint ms, out Info i, out IntPtr r); delegate int Plain(IntPtr o);
  delegate int MkTex(IntPtr o, ref Tex d, IntPtr init, out IntPtr r); delegate int DoMap(IntPtr o, IntPtr t, uint sub, uint how, uint fl, out Map m); delegate void UnMap(IntPtr o, IntPtr t, uint sub);
  delegate void Copy(IntPtr o, IntPtr d, uint ds, uint x, uint y, uint z, IntPtr s, uint ss, ref Box b);
  static T Fn<T>(IntPtr o, int i) { return (T)(object)Marshal.GetDelegateForFunctionPointer(Marshal.ReadIntPtr(Marshal.ReadIntPtr(o), i * IntPtr.Size), typeof(T)); }
  static void Free(IntPtr o) { if (o != IntPtr.Zero) Fn<Rel>(o, 2)(o); }
  static IntPtr As(IntPtr o, string id) { var g = new Guid(id); IntPtr r; Marshal.ThrowExceptionForHR(Fn<Q>(o, 0)(o, ref g, out r)); return r; }
  static IntPtr dup, dev, ctx, tex;
  public static string Open(int width, int height) {
    W = width; H = height; var g = new Guid("770aae78-f26f-4dba-a829-253c83d1b387"); IntPtr f; Marshal.ThrowExceptionForHR(CreateDXGIFactory1(ref g, out f)); var why = "no adapter has an output";
    for (uint i = 0; i < 8; i++) { IntPtr a, o; if (Fn<Enum>(f, 7)(f, i, out a) != 0) break; if (Fn<Enum>(a, 7)(a, 0, out o) != 0) continue; int l;
      var hr = D3D11CreateDevice(a, 0, IntPtr.Zero, 0, IntPtr.Zero, 0, 7, out dev, out l, out ctx); if (hr != 0) { why = "device " + hr.ToString("x"); continue; }
      hr = Fn<Dup>(As(o, "00cddea8-939b-4b83-a340-a685226666cc"), 22)(As(o, "00cddea8-939b-4b83-a340-a685226666cc"), dev, out dup); if (hr != 0) { why = "duplicate " + hr.ToString("x"); continue; }
      var d = new Tex { W = (uint)W, H = (uint)H, Mips = 1, Array = 1, Format = 87, Samples = 1, Usage = 3, Cpu = 0x20000 }; Marshal.ThrowExceptionForHR(Fn<MkTex>(dev, 5)(dev, ref d, IntPtr.Zero, out tex)); return "adapter " + i; }
    throw new Exception(why);
  }

  const int Step = 4; static int W, H; static volatile bool on; static Thread thread;
  class Shot { public double Ms; public int[] P; public uint Merged; }
  static List<Shot> shots = new List<Shot>(); static long start; static List<Shot> last = new List<Shot>();
  static int[] Take(IntPtr res) {
    var t = As(res, "6f15aaf2-d208-4e89-9ab4-489535d34f9c"); var b = new Box { L = 0, T = 0, F = 0, R = (uint)W, B = (uint)H, K = 1 }; Fn<Copy>(ctx, 46)(ctx, tex, 0, 0, 0, 0, t, 0, ref b); Free(t);
    Map m; Marshal.ThrowExceptionForHR(Fn<DoMap>(ctx, 14)(ctx, tex, 0, 1, 0, out m)); var w = W / Step; var h = H / Step; var p = new int[w * h]; var row = new int[W];
    for (var y = 0; y < h; y++) { Marshal.Copy(new IntPtr(m.Data.ToInt64() + (long)y * Step * m.Row), row, 0, W); for (var x = 0; x < w; x++) p[y * w + x] = row[x * Step] & 0xffffff; }
    Fn<UnMap>(ctx, 15)(ctx, tex, 0); return p;
  }
  public static void Start() {
    shots.Clear(); Info i; IntPtr r; on = true; var ready = new ManualResetEvent(false);
    thread = new Thread(delegate() {
      start = Stopwatch.GetTimestamp(); var first = true;
      while (on) {
        if (Fn<Acq>(dup, 8)(dup, 50, out i, out r) != 0) { if (first) { first = false; ready.Set(); } continue; }
        if (i.Present != 0) shots.Add(new Shot { Ms = (i.Present - start) * 1000.0 / Stopwatch.Frequency, P = Take(r), Merged = i.Frames }); Free(r); Fn<Plain>(dup, 14)(dup); if (first) { first = false; ready.Set(); }
      }
    }); thread.Priority = ThreadPriority.Highest; thread.Start(); ready.WaitOne();
  }
  static double Unlike(int[] a, int[] b) { var n = 0; for (var k = 0; k < a.Length; k++) { int p = a[k], q = b[k]; if (Math.Abs((p >> 16) - (q >> 16)) + Math.Abs((p >> 8 & 255) - (q >> 8 & 255)) + Math.Abs((p & 255) - (q & 255)) > 24) n++; } return 100.0 * n / a.Length; }
  // For how many milliseconds of the last film more than a tenth of the screen had a colour, to within 12 of 255.
  public static double Showed(int r, int g, int b, double end) {
    double ms = 0; for (var n = 0; n < last.Count; n++) { var c = 0; foreach (var p in last[n].P) if (Math.Abs((p >> 16) - r) < 12 && Math.Abs((p >> 8 & 255) - g) < 12 && Math.Abs((p & 255) - b) < 12) c++; if (c * 10 > last[n].P.Length) ms += (n + 1 < last.Count ? last[n + 1].Ms : Math.Max(end, last[n].Ms)) - last[n].Ms; }
    return ms;
  }
  static double Light(int[] a) { double n = 0; foreach (var p in a) n += (p >> 16) + (p >> 8 & 255) + (p & 255); return n / a.Length / 3; }
  // Stops, saves the frames as one picture, and says of each how much of it is unlike the first, the last and the one before.
  public static string Stop(string path) {
    on = false; thread.Join(); var kept = new List<Shot>(); foreach (var s in shots) if (kept.Count == 0 || Unlike(s.P, kept[kept.Count - 1].P) > 0.02) kept.Add(s); last = kept; if (kept.Count == 0) return "no frames";
    var said = new StringBuilder(); said.AppendFormat("{0} frames, {1} unlike the one before\n", shots.Count, kept.Count); var w = W / Step; var h = H / Step; var a = kept[0].P; var z = kept[kept.Count - 1].P;
    for (var n = 0; n < kept.Count; n++) { var s = kept[n]; said.AppendFormat("{0,3} {1,7:0} ms  light {2,5:0.0}  unlike first {3,5:0.0} %, last {4,5:0.0} %, before {5,5:0.0} %{6}\n", n, s.Ms - kept[0].Ms, Light(s.P), Unlike(s.P, a), Unlike(s.P, z), n > 0 ? Unlike(s.P, kept[n - 1].P) : 0, s.Merged > 1 ? "  of " + s.Merged : ""); }
    var cols = 4; var shown = Math.Min(kept.Count, 24); var rows = (shown + cols - 1) / cols; using (var sheet = new Bitmap(cols * (w + 6), rows * (h + 22))) { using (var g = Graphics.FromImage(sheet)) { g.Clear(Color.Magenta);
      for (var n = 0; n < shown; n++) { using (var b = new Bitmap(w, h, PixelFormat.Format32bppRgb)) { var d = b.LockBits(new Rectangle(0, 0, w, h), ImageLockMode.WriteOnly, PixelFormat.Format32bppRgb); for (var y = 0; y < h; y++) Marshal.Copy(kept[n].P, y * w, new IntPtr(d.Scan0.ToInt64() + y * d.Stride), w); b.UnlockBits(d); g.DrawImage(b, n % cols * (w + 6), n / cols * (h + 22) + 18); } g.DrawString(n + "  " + (kept[n].Ms - kept[0].Ms).ToString("0") + " ms", SystemFonts.DefaultFont, Brushes.White, n % cols * (w + 6), n / cols * (h + 22) + 2); } }
      sheet.Save(path, ImageFormat.Png); }
    return said.ToString();
  }
}
