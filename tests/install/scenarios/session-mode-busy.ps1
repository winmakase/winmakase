# Does the mode-only helper reach a busy window? How long does removal wait?
# Must have run: winmakase-omarchy
# The recut keeps the short timeout. Record late delivery separately from
# the removal limit, which applies even when every handler stalls.
if (!(Test-Path C:\box\winmakase-test-machine.txt)) { throw 'NOT A RESULT: guest only' }
. C:\kit\rig\session-tools.ps1
. C:\t\install\session.ps1

Add-Type -ReferencedAssemblies System.Windows.Forms @'
using System;
using System.Runtime.InteropServices;
using System.Threading;
using System.Windows.Forms;
public class BusyWindow : NativeWindow {
  public static readonly CountdownEvent Ready = new CountdownEvent(3), Pumped = new CountdownEvent(3);
  public static readonly ManualResetEvent Start = new ManualResetEvent(false), Release = new ManualResetEvent(false);
  public static volatile bool Hold;
  public static int Late, Slow;
  bool heard;
  public static void Open() {
    var t = new Thread(() => {
      var w = new BusyWindow();
      w.CreateHandle(new CreateParams());
      Ready.Signal();
      Start.WaitOne();
      Thread.Sleep(500);
      EventHandler idle = null;
      idle = delegate { Application.Idle -= idle; Pumped.Signal(); };
      Application.Idle += idle;
      Application.Run();
      GC.KeepAlive(w);
    });
    t.IsBackground = true;
    t.SetApartmentState(ApartmentState.MTA);
    t.Start();
  }
  protected override void WndProc(ref Message m) {
    if (m.Msg == 0x1a && m.LParam != IntPtr.Zero && Marshal.PtrToStringUni(m.LParam) == "ImmersiveColorSet") {
      if (Hold) {
        Interlocked.Increment(ref Slow);
        Release.WaitOne(5000);
      } else if (!heard) {
        heard = true;
        Interlocked.Increment(ref Late);
      }
    }
    base.WndProc(ref m);
  }
}
'@
function Removal-Wait {
  $watch = [Diagnostics.Stopwatch]::StartNew()
  $r = Say-To ('wait-for-colours "' + $app + '"')
  $elapsed = $watch.ElapsedMilliseconds
  Must 'the removal check completed' ($r.code -eq 0) "$elapsed ms" | Out-Host
  $elapsed
}
try {
  Lay-Out
  $helper = "$app\cmds\winmakase-tell-mode.exe"
  $warm = As-Typed $helper ''
  Must 'the mode helper runs' ($warm.code -eq 0)
  $baseline = Removal-Wait
  foreach ($i in 1..3) { [BusyWindow]::Open() }
  Must 'three windows are waiting before dispatch' ([BusyWindow]::Ready.Wait(5000))
  $clock = [Diagnostics.Stopwatch]::StartNew()
  [void][BusyWindow]::Start.Set()
  $first = As-Typed $helper ''
  $sent = $clock.ElapsedMilliseconds
  Must 'all three resumed and pumped messages' ($first.code -eq 0 -and [BusyWindow]::Pumped.Wait(5000))
  Note 'late mode notice after half a second of work' "$([BusyWindow]::Late)/3 heard it, sender took $sent ms"

  # Each recipient now stalls inside its handler, as in session-theme-notice.
  [BusyWindow]::Hold = $true
  $p = Start-Process $helper -WindowStyle Hidden -PassThru
  $wait = Removal-Wait
  [void][BusyWindow]::Release.Set()
  Must 'the helper finished and three windows took the call' ($p.WaitForExit(2000) -and $p.ExitCode -eq 0 -and [BusyWindow]::Slow -ge 3) "$([BusyWindow]::Slow) calls"
  Check 'three slow windows add at most two seconds to removal' (($wait - $baseline) -le 2000) "wait $wait ms, baseline $baseline ms"
} finally {
  [void][BusyWindow]::Start.Set()
  [void][BusyWindow]::Release.Set()
  Clean-Up
}
