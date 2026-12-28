using System; using System.Runtime.InteropServices; using System.Threading; using System.Windows.Forms;
// Whether somebody has touched the PC: Windows marks every key and every movement that a program made up, and a person's have no mark. Used by every script here that has to stop then.
public static class Somebody {
  delegate IntPtr Hook(int code, IntPtr what, IntPtr data); static Hook keys, mouse; static int x, y, when, n; [DllImport("user32")] static extern bool GetCursorPos([Out] int[] at); public static volatile string Did = "";
  [DllImport("user32")] static extern IntPtr SetWindowsHookExW(int kind, Hook f, IntPtr module, uint thread); [DllImport("user32")] static extern IntPtr CallNextHookEx(IntPtr h, int code, IntPtr what, IntPtr data);
  [DllImport("kernel32", CharSet = CharSet.Unicode)] static extern IntPtr GetModuleHandleW(string name);
  [DllImport("user32")] static extern bool UnhookWindowsHookEx(IntPtr h); static IntPtr mouseHook; public static void NoMouse() { UnhookWindowsHookEx(mouseHook); }
  public static bool Watch() {
    var ready = new ManualResetEvent(false); var good = false;
    keys = delegate(int code, IntPtr what, IntPtr data) { if (code >= 0 && (Marshal.ReadInt32(data, 8) & 0x10) == 0) Did = "pressed a key"; return CallNextHookEx(IntPtr.Zero, code, what, data); };
    mouse = delegate(int code, IntPtr what, IntPtr data) {
      if (code >= 0 && (Marshal.ReadInt32(data, 12) & 1) == 0) {
        int a = Marshal.ReadInt32(data), b = Marshal.ReadInt32(data, 4); if (what.ToInt32() != 0x200) Did = "used a button of the mouse";
        else { // How far the mouse itself went, and not where the pointer is: Windows moves that when a monitor goes. A mouse that lies still may report a pixel, or moves of nothing twice a second, and after a monitor went one of them is a jump (27 December): a hand makes many in a row.
          var at = new int[2]; GetCursorPos(at); if (a != at[0] || b != at[1]) { var now = Environment.TickCount; if (now - when > 1000) { x = 0; y = 0; n = 0; } when = now; n++; x += a - at[0]; y += b - at[1]; if (n > 3 && Math.Abs(x) + Math.Abs(y) > 8) Did = "moved the mouse"; } }
      }
      return CallNextHookEx(IntPtr.Zero, code, what, data); };
    var t = new Thread(delegate() { var m = GetModuleHandleW(null); good = SetWindowsHookExW(13, keys, m, 0) != IntPtr.Zero && (mouseHook = SetWindowsHookExW(14, mouse, m, 0)) != IntPtr.Zero; ready.Set(); Application.Run(); });
    t.IsBackground = true; t.Priority = ThreadPriority.Highest; t.SetApartmentState(ApartmentState.STA); t.Start(); ready.WaitOne(); return good;
  }
}
