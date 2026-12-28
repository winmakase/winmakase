# Runs programs in the Sandbox with the rights they have on a real desk. Its user is an administrator with UAC off, so all
# that starts there has all rights. Load it with ". C:\t\hypr-tools\low.ps1", in a scenario that has loaded rig.ps1's functions.
#   Start-LowExplorer         before any stand-in: GlazeWM needs an Explorer with no more rights than its own
#   [Low]::Run('program ...') starts one with fewer rights: the same user at medium integrity and without the administrator's part,
#                             as in the install builder's low.ps1. With the level alone Explorer goes back to all rights by a task,
#                             and GlazeWM, whose tray icon it then refuses, ends at once. Gives its process id
#   [Low]::Ended(ms)          the exit code of the one started last, -1 while it still runs
#   Restore-Explorer          at the end, for whoever comes next in this Sandbox
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Low {
  [DllImport("kernel32")] static extern IntPtr GetCurrentProcess();
  [DllImport("advapi32", SetLastError = true)] static extern bool OpenProcessToken(IntPtr p, uint a, out IntPtr t);
  [DllImport("advapi32", SetLastError = true)] static extern bool CreateRestrictedToken(IntPtr t, uint flags, int a, IntPtr off, int b, IntPtr del, int c, IntPtr only, out IntPtr n);
  [DllImport("advapi32", CharSet = CharSet.Unicode, SetLastError = true)] static extern bool ConvertStringSidToSidW(string s, out IntPtr sid);
  [DllImport("advapi32", SetLastError = true)] static extern bool SetTokenInformation(IntPtr t, int c, ref LABEL l, int n);
  [DllImport("advapi32", CharSet = CharSet.Unicode, SetLastError = true)] static extern bool CreateProcessAsUserW(IntPtr t, string app, System.Text.StringBuilder line, IntPtr a, IntPtr b, bool inherit, uint flags, IntPtr env, string dir, ref START s, out INFO i);
  [StructLayout(LayoutKind.Sequential)] struct LABEL { public IntPtr Sid; public uint Attributes; }
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct START { public int cb; public string r, desktop, title; public int x, y, w, h, cx, cy, fill, flags; public short show, r2; public IntPtr r3, i, o, e; }
  [StructLayout(LayoutKind.Sequential)] struct INFO { public IntPtr Process, Thread; public int Id, ThreadId; }
  static void Need(bool ok, string what) { if (!ok) throw new Exception(what + ": error " + Marshal.GetLastWin32Error()); }
  [DllImport("kernel32")] static extern uint WaitForSingleObject(IntPtr h, uint ms); [DllImport("kernel32")] static extern bool GetExitCodeProcess(IntPtr h, out int code);
  static INFO last;
  // The exit code of the one started last, or -1 if it still runs after so many ms.
  public static int Ended(uint ms) { int code; if (WaitForSingleObject(last.Process, ms) != 0 || !GetExitCodeProcess(last.Process, out code)) return -1; return code; }
  public static int Run(string line) { return Run(line, 4); }
  // 4 takes the administrator's part away too, 0 only lowers the level.
  public static int Run(string line, uint how) {
    IntPtr mine, low, sid; Need(OpenProcessToken(GetCurrentProcess(), 0xF01FF, out mine), "own token");
    Need(CreateRestrictedToken(mine, how, 0, IntPtr.Zero, 0, IntPtr.Zero, 0, IntPtr.Zero, out low), "without the administrator's part"); Need(ConvertStringSidToSidW("S-1-16-8192", out sid), "level");
    var l = new LABEL { Sid = sid, Attributes = 0x20 }; Need(SetTokenInformation(low, 25, ref l, Marshal.SizeOf(l) + 12), "lower it");
    var s = new START(); s.cb = Marshal.SizeOf(s); INFO i;
    Need(CreateProcessAsUserW(low, null, new System.Text.StringBuilder(line), IntPtr.Zero, IntPtr.Zero, false, 0x08000000, IntPtr.Zero, "C:\\t", ref s, out i), line); last = i; return i.Id;
  }
}
'@
$winlogon = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon'
function Start-LowExplorer {
  Set-ItemProperty $winlogon AutoRestartShell 0 -Type DWord; Stop-Process -Name explorer -Force -ErrorAction SilentlyContinue
  # With the administrator's part taken away it makes no taskbar here, and without /nouaccheck it hands over to a task and ends.
  Until 5 { -not (Get-Process explorer -ErrorAction SilentlyContinue) } | Out-Null; Start-Sleep 1; [Low]::Run('C:\Windows\explorer.exe /nouaccheck', 0) | Out-Null
  $ms = Until 30 { [Desk]::FindWindowW('Shell_TrayWnd', [NullString]::Value) -ne [IntPtr]::Zero }; Start-Sleep 6; $ms
}
function Restore-Explorer {
  Set-ItemProperty $winlogon AutoRestartShell 1 -Type DWord; Stop-Process -Name explorer -Force -ErrorAction SilentlyContinue; Start-Sleep 2
  if (-not (Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer.exe }; Start-Sleep 5
}
