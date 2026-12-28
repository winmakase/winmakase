// The stand-in runs a program that a request names, and waits for it. This one ends when the test says so, and until then nobody admits a window: Noren has looked and has placed nothing.
//   hold.exe <file>   the file gets a line when the test has let go. It has none when somebody ended the program instead, which the stand-in does after 10 s.
using System.IO; using System.Threading;
static class Hold {
  static void Main(string[] a) {
    using (var held = new EventWaitHandle(false, EventResetMode.ManualReset, "winmakase-test-held")) using (var go = new EventWaitHandle(false, EventResetMode.ManualReset, "winmakase-test-go")) { held.Set(); go.WaitOne(); File.WriteAllText(a[0], "let go"); }
  }
}
