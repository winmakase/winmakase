using System; using System.Diagnostics; using System.Threading;
// One of the programs that keep a processor busy: "busy.exe 1234". Priority Normal and one thread, as a compiler has. It ends with the program whose id it is given.
static class Busy {
  static void Main(string[] a) { var work = new Thread(Spin); work.IsBackground = true; work.Start(); try { Process.GetProcessById(int.Parse(a[0])).WaitForExit(); } catch { } }
  static void Spin() { uint x = 1; while (true) { x = x * 1664525 + 1013904223; if (x == 0) x = 1; } }
}
