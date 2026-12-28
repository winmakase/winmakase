# How quickly Explorer answers while a scenario runs, for telling its slowness from GlazeWM's.
Add-Type @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Threading;
[ComImport, Guid("6D5140C1-7436-11CE-8034-00AA006009FA"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IServices { [PreserveSig] int QueryService(ref Guid service, ref Guid kind, out IntPtr found); }
// Asks Explorer two small things over and over, and notes when it was slow to answer: its taskbar a window message, and the
// part of it that hides windows for others (which GlazeWM calls for every window it hides or shows) for that part's address.
public static class Explorer {
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowW(string c, string t);
  [DllImport("user32")] static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, IntPtr l, uint f, uint ms, out IntPtr r);
  static List<string> slow = new List<string>(); static volatile bool stop; static int asked;
  static long Now() { return (long)(System.Diagnostics.Stopwatch.GetTimestamp() * (1e6 / System.Diagnostics.Stopwatch.Frequency)); }
  static void Watch(string name, Action ask) {
    var t = new Thread(delegate() { while (!stop) { var at = Now(); try { ask(); } catch (Exception e) { lock (slow) slow.Add(at + " " + name + " " + e.Message); return; } var took = Now() - at; Interlocked.Increment(ref asked); if (took > 20000) lock (slow) slow.Add(at + " " + name + " us=" + took); Thread.Sleep(5); } });
    t.IsBackground = true; t.SetApartmentState(ApartmentState.MTA); t.Start();
  }
  public static void Start() {
    var tray = FindWindowW("Shell_TrayWnd", null); IServices shell = null; var views = new Guid("1841C6D7-4F9D-42C0-AF41-8747538F10E5");
    Watch("taskbar", delegate() { IntPtr r; SendMessageTimeoutW(tray, 0, IntPtr.Zero, IntPtr.Zero, 0, 3000, out r); });
    Watch("hiding", delegate() {
      if (shell == null) shell = (IServices)Activator.CreateInstance(Type.GetTypeFromCLSID(new Guid("C2F03A33-21F5-47FA-B4BB-156362A2F239")));
      IntPtr found; var hr = shell.QueryService(ref views, ref views, out found); if (hr != 0) throw new Exception("0x" + hr.ToString("X8")); Marshal.Release(found);
    });
  }
  public static string[] Stop() { stop = true; Thread.Sleep(50); lock (slow) { slow.Insert(0, "asked " + asked + " times"); return slow.ToArray(); } }
}
'@
# GlazeWM prints to wherever the stand-in does.
function Start-Logged([string]$Name) { Start-Process C:\t\hypr\winmakase-hypr.exe -NoNewWindow -RedirectStandardOutput "$Out\$Name.out.txt" -RedirectStandardError "$Out\$Name.err.txt"; Start-Hypr; Start-Sleep 1 }
