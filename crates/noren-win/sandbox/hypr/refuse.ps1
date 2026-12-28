# A restart that an app refuses. Windows asks the programs one level after the other, the highest first, and
# ends each that agrees; the first that does not has the restart called off, a minute later, as nobody is there to press a button.
# Afterwards the Sandbox stays on Windows' own screen: no key arrives and no picture can be taken, and a second restart does nothing. So
# there is one to a Sandbox, and nothing can come after it.
Add-Type -OutputAssembly C:\t\no.exe -OutputType WindowsApplication -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition @'
using System; using System.IO; using System.Runtime.InteropServices; using System.Windows.Forms;
class No : Form {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern bool ShutdownBlockReasonCreate(IntPtr w, string why);
  [DllImport("kernel32.dll")] static extern bool SetProcessShutdownParameters(uint level, uint flags);
  static string file; static void Say(string s) { File.AppendAllText(file, DateTime.UtcNow.Ticks + " " + s + "\r\n"); }
  protected override void OnShown(EventArgs e) { ShutdownBlockReasonCreate(Handle, "It has not been saved"); Say("up"); }
  protected override void WndProc(ref Message m) {
    if (m.Msg == 0x11) { Say("asked"); m.Result = IntPtr.Zero; return; }
    if (m.Msg == 0x16) { Say(m.WParam == IntPtr.Zero ? "called off" : "ends"); if (m.WParam == IntPtr.Zero) return; }
    base.WndProc(ref m);
  }
  [STAThread] static void Main(string[] a) { file = a[0]; SetProcessShutdownParameters(Convert.ToUInt32(a[1], 16), 0); Application.Run(new No { Text = "not saved", Width = 500, Height = 300 }); }
}
'@
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Session {
  [DllImport("kernel32")] static extern IntPtr GetCurrentProcess();
  [DllImport("kernel32")] public static extern bool SetProcessShutdownParameters(uint level, uint flags);
  [DllImport("user32")] public static extern int GetSystemMetrics(int i);
  [DllImport("advapi32", SetLastError = true)] static extern bool OpenProcessToken(IntPtr p, uint a, out IntPtr t);
  [DllImport("advapi32", CharSet = CharSet.Unicode, SetLastError = true)] static extern bool LookupPrivilegeValueW(string s, string n, out long luid);
  [StructLayout(LayoutKind.Sequential, Pack = 4)] struct TP { public int Count; public long Luid; public int On; }
  [DllImport("advapi32", SetLastError = true)] static extern bool AdjustTokenPrivileges(IntPtr t, bool off, ref TP p, int n, IntPtr a, IntPtr b);
  [DllImport("user32", SetLastError = true)] static extern bool ExitWindowsEx(uint flags, uint reason);
  // Not forced, as from a menu. 0 when Windows has taken it on.
  public static int Restart() {
    IntPtr t; long id; if (!OpenProcessToken(GetCurrentProcess(), 0x28, out t) || !LookupPrivilegeValueW(null, "SeShutdownPrivilege", out id)) return Marshal.GetLastWin32Error();
    var p = new TP { Count = 1, Luid = id, On = 2 }; AdjustTokenPrivileges(t, false, ref p, 0, IntPtr.Zero, IntPtr.Zero);
    return ExitWindowsEx(2, 0x80000000) ? 0 : Marshal.GetLastWin32Error();
  }
  [StructLayout(LayoutKind.Sequential)] struct RECT { public int L, T, R, B; }
  [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h); [DllImport("user32")] static extern bool IsIconic(IntPtr h); [DllImport("user32")] static extern bool GetWindowRect(IntPtr h, out RECT r); [DllImport("dwmapi")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int n);
  // What keeps somebody from seeing this window, or nothing.
  public static string Wrong(long window) {
    var h = new IntPtr(window); RECT r; int c; if (!GetWindowRect(h, out r)) return "gone"; if (!IsWindowVisible(h)) return "invisible"; if (IsIconic(h)) return "minimised"; DwmGetWindowAttribute(h, 14, out c, 4); if (c != 0) return "cloaked " + c;
    int x = GetSystemMetrics(76), y = GetSystemMetrics(77), w = Math.Min(r.R, x + GetSystemMetrics(78)) - Math.Max(r.L, x), t = Math.Min(r.B, y + GetSystemMetrics(79)) - Math.Max(r.T, y); return w < 200 || t < 200 ? "off the screen at " + r.L + "," + r.T : "";
  }
}
'@
Check 'this script is asked last of all' ([Session]::SetProcessShutdownParameters(0xFF, 0))
function Homes { @(Hyprctl clients | ForEach-Object { $_ } | Sort-Object title | ForEach-Object { "$($_.title -replace '^noren-try '):$($_.workspace.name)" }) -join ' ' }
# Every window as Windows has it, and whether Noren's backdrop is over it.
function Desk-Now { @($all | ForEach-Object { $w = [Desk]::Describe([IntPtr]$_.Handle); "$($_.Name) $($w.X),$($w.Y) $($w.W)x$($w.H)$(if (Covered $_.Handle) { ' covered' })" }) -join '; ' }
# Six windows on three workspaces, of programs that are asked after everybody here, and the one that refuses.
function Open-All([string]$Level) {
  $script:apps = @(foreach ($n in 1..6) { Open-App "k$n" "at=$(100 + 60 * $n),$(80 + 50 * $n),800,600 level=104" }); Start-Hypr | Out-Host; Until 10 { (Homes).Split(' ').Count -eq 6 } | Out-Null; Start-Sleep 1
  foreach ($n in 2, 3) { Sent $apps[$n] '2'; Sent $apps[$n + 2] '3' }; Start-Sleep -Milliseconds 500; $script:said = "$Out\no.txt"
  $script:no = Start-Process C:\t\no.exe -ArgumentList $said, $Level -PassThru; if ((Until 15 { Client 'not saved' }) -lt 0) { throw 'the app that refuses did not open' }; Start-Sleep 1
  $script:all = @($apps) + [pscustomobject]@{ Name = 'refuses'; Handle = [long](Place 'not saved').Handle }
  Check 'six windows on three workspaces, and the one that refuses' ((Homes) -eq 'k1:1 k2:1 k3:2 k4:2 k5:3 k6:3 not saved:1') (Homes); Shot 'before'
}
# Asks for the restart and watches until it has been called off. Gives back when each of ours ended, in ms, and nothing else, so what it
# notes and checks goes to the host.
function Refused {
  $names = 'winmakase-hypr', 'explorer', 'noren-try', 'no'; $held = @(Get-Process $names -ErrorAction SilentlyContinue | ForEach-Object { $null = $_.Handle; $_ }); $began = [DateTime]::UtcNow; $e = [Session]::Restart(); $seen = $false; $over = $null; $gone = @{}; $log = @(); $last = ''
  while (([DateTime]::UtcNow - $began).TotalSeconds -lt 120) {
    $ending = [Session]::GetSystemMetrics(0x2000) -ne 0; $seen = $seen -or $ending; $now = [int]([DateTime]::UtcNow - $began).TotalMilliseconds
    foreach ($p in $held) { if (-not $gone[$p.Id] -and $p.HasExited) { $gone[$p.Id] = $now; $log += "$now ms: $($p.Name) process $($p.Id) ended, code $($p.ExitCode)" } }
    if ("$ending" -ne $last) { $last = "$ending"; $log += "$now ms: Windows is $(if ($ending) { 'ending the session' } else { 'staying' })" }
    if ($seen -and -not $ending) { if (-not $over) { $over = $now }; if ($now -gt $over + 5000) { break } }; Start-Sleep -Milliseconds 15
  }
  $heard = @(Get-Content $said | ForEach-Object { $t, $w = $_ -split ' ', 2; "$([int](([long]$t - $began.Ticks) / 10000)) ms $w" })
  Note 'the restart' "error $e; $($log -join '; '); the app that refuses heard: $($heard -join ', '); in front now: $([Desk]::InputDesktop())" | Out-Host
  Check 'an app refused the restart and Windows called it off' ($seen -and $over -and ($heard -match 'asked') -and -not $no.HasExited) "over after $over ms" | Out-Host
  @($log | Where-Object { $_ -match 'winmakase-hypr' })
}
