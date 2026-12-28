// When Windows put a frame on the screen in which a pixel is the menu's colour, by Desktop Duplication, which hands over
// each frame with its time. Reading the screen's own pixel waits for a whole frame. Written by the port builder.
using System; using System.Diagnostics; using System.IO.Pipes; using System.Runtime.InteropServices; using System.Text;
public static class Frames {
  static void Send(string pipe, string request) { using (var p = new NamedPipeClientStream(".", pipe.Substring(9), PipeDirection.InOut)) { p.Connect(3000); var b = Encoding.UTF8.GetBytes(request); p.Write(b, 0, b.Length); p.Flush(); p.ReadByte(); } }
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
  public static string Open() {
    var g = new Guid("770aae78-f26f-4dba-a829-253c83d1b387"); IntPtr f; Marshal.ThrowExceptionForHR(CreateDXGIFactory1(ref g, out f)); var why = "no adapter has an output";
    for (uint i = 0; i < 8; i++) { IntPtr a, o; if (Fn<Enum>(f, 7)(f, i, out a) != 0) break; if (Fn<Enum>(a, 7)(a, 0, out o) != 0) continue; int l;
      var hr = D3D11CreateDevice(a, 0, IntPtr.Zero, 0, IntPtr.Zero, 0, 7, out dev, out l, out ctx); if (hr != 0) { why = "device " + hr.ToString("x"); continue; }
      hr = Fn<Dup>(As(o, "00cddea8-939b-4b83-a340-a685226666cc"), 22)(As(o, "00cddea8-939b-4b83-a340-a685226666cc"), dev, out dup); if (hr != 0) { why = "duplicate " + hr.ToString("x"); continue; }
      var d = new Tex { W = 1, H = 1, Mips = 1, Array = 1, Format = 87, Samples = 1, Usage = 3, Cpu = 0x20000 }; Marshal.ThrowExceptionForHR(Fn<MkTex>(dev, 5)(dev, ref d, IntPtr.Zero, out tex)); return "adapter " + i; }
    throw new Exception(why);
  }
  static bool Dark(IntPtr res, int x, int y) {
    var t = As(res, "6f15aaf2-d208-4e89-9ab4-489535d34f9c"); var b = new Box { L = (uint)x, T = (uint)y, F = 0, R = (uint)x + 1, B = (uint)y + 1, K = 1 };
    Fn<Copy>(ctx, 46)(ctx, tex, 0, 0, 0, 0, t, 0, ref b); Free(t); Map m; Marshal.ThrowExceptionForHR(Fn<DoMap>(ctx, 14)(ctx, tex, 0, 1, 0, out m)); var p = Marshal.ReadInt32(m.Data); Fn<UnMap>(ctx, 15)(ctx, tex, 0);
    return Math.Abs((p >> 16 & 255) - 26) <= 3 && Math.Abs((p >> 8 & 255) - 27) <= 3 && Math.Abs((p & 255) - 38) <= 4;
  }
  [DllImport("dwmapi")] static extern int DwmGetCompositionTimingInfo(IntPtr h, byte[] info);
  // How long one frame lasts on this screen, in ms. The structure holds its size, the rate as two numbers, then the period in ticks.
  public static double Length() { var b = new byte[4096]; for (int size = 292; size <= 336; size += 4) { BitConverter.GetBytes(size).CopyTo(b, 0); if (DwmGetCompositionTimingInfo(IntPtr.Zero, b) == 0) return Math.Round(BitConverter.ToInt64(b, 12) * 1000.0 / Stopwatch.Frequency, 2); } throw new Exception("Windows doesn't say how long a frame lasts"); }
  // The same sum every time, the middle of three, in ms: the longer it takes, the less of a processor there is for us.
  public static double Sum() { var t = new double[3]; for (int n = 0; n < 3; n++) { var w = Stopwatch.StartNew(); uint a = 1; for (int i = 0; i < 10000000; i++) a = a * 1664525 + 1013904223; if (a == 7) Console.Write(' '); t[n] = w.Elapsed.TotalMilliseconds; } Array.Sort(t); return Math.Round(t[1], 1); }
  static long start;
  // Forgets the frames so far and starts the clock.
  public static void Arm() { Info i; IntPtr r; while (Fn<Acq>(dup, 8)(dup, 0, out i, out r) == 0) { Free(r); Fn<Plain>(dup, 14)(dup); } start = Stopwatch.GetTimestamp(); }
  public static void Fire(string pipe, string request) { Arm(); new System.Threading.Thread(delegate() { Send(pipe, request); }).Start(); }
  // Milliseconds from the start until Windows put up the first frame with the colour there, and until it was in our hands.
  public static double[] Wait(int x, int y, int seconds) {
    Info i; IntPtr r;
    while (Stopwatch.GetTimestamp() - start < seconds * Stopwatch.Frequency) {
      if (Fn<Acq>(dup, 8)(dup, 100, out i, out r) != 0) continue;
      var hit = i.Present != 0 && Dark(r, x, y); Free(r); Fn<Plain>(dup, 14)(dup); var now = Stopwatch.GetTimestamp();
      if (hit) return new[] { Math.Round((i.Present - start) * 1000.0 / Stopwatch.Frequency, 1), Math.Round((now - start) * 1000.0 / Stopwatch.Frequency, 1) };
    } return new[] { -1.0, -1.0 };
  }
}
