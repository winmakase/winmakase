// What is on the screen, by its own pixels.
using System; using System.Collections.Generic; using System.Drawing;
public static class Screen2 {
  static Bitmap Shot(int x, int y, int w, int h) { var b = new Bitmap(w, h); using (var g = Graphics.FromImage(b)) g.CopyFromScreen(x, y, 0, 0, b.Size); return b; }
  // The screen at every 16th point of a part of it, and how many of 1000 points of two such looks are clearly not alike. A picture that was read for another size is never the same in each pixel.
  public static Color[] Take(int x, int y, int w, int h) {
    var all = new List<Color>(); using (var b = Shot(x, y, w, h)) for (var j = 8; j < h; j += 16) for (var i = 8; i < w; i += 16) all.Add(b.GetPixel(i, j)); return all.ToArray();
  }
  public static int Unlike(Color[] a, Color[] b) {
    if (a == null || b == null || a.Length != b.Length) return 1000; var n = 0; for (var i = 0; i < a.Length; i++) if (Math.Abs(a[i].R - b[i].R) > 24 || Math.Abs(a[i].G - b[i].G) > 24 || Math.Abs(a[i].B - b[i].B) > 24) n++; return n * 1000 / a.Length;
  }
  // How many columns of a strip of the screen have something in them that is not its most common colour.
  public static int Inked(int x, int y, int w, int h) {
    using (var b = Shot(x, y, w, h)) {
      var count = 0; for (var i = 0; i < w; i++) { int lo = 765, hi = 0; for (var j = 0; j < h; j++) { var p = b.GetPixel(i, j); var s = p.R + p.G + p.B; lo = Math.Min(lo, s); hi = Math.Max(hi, s); } if (hi - lo > 90) count++; } return count;
    }
  }
  // The mean colour of a part of the screen, by every seventh point.
  public static double[] Mean(int x, int y, int w, int h) {
    using (var b = Shot(x, y, w, h)) { double r = 0, v = 0, u = 0, n = 0; for (var i = 0; i < w; i += 7) for (var j = 0; j < h; j += 7) { var p = b.GetPixel(i, j); r += p.R; v += p.G; u += p.B; n++; } return new[] { r / n, v / n, u / n }; }
  }
}
