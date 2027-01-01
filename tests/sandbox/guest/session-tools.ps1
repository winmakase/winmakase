# What the scenarios of an installed session share beside the rig's own words: whose programs run, keys by their codes, a crash on purpose, monitors that come and go, and a program that
# writes down what it inherits. install/session.ps1 says which folder and which record it is about ($folder, $record). It is read after this.
Types @'
using System; using System.Runtime.InteropServices;
public static class Rough {
  [DllImport("kernel32", SetLastError = true)] static extern IntPtr OpenProcess(uint a, bool i, int id);
  [DllImport("kernel32", SetLastError = true)] static extern IntPtr CreateRemoteThread(IntPtr p, IntPtr a, IntPtr s, IntPtr start, IntPtr x, uint f, IntPtr id);
  [DllImport("user32")] static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("dwmapi")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int n);
  [DllImport("user32")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  // A thread that starts nowhere, which Windows takes for any other crash. Asks for the right to start a thread and for no other.
  public static void Crash(int id) { var p = OpenProcess(0x2, false, id); if (p == IntPtr.Zero || CreateRemoteThread(p, IntPtr.Zero, IntPtr.Zero, new IntPtr(16), IntPtr.Zero, 0, IntPtr.Zero) == IntPtr.Zero) throw new Exception("NOT A RESULT: " + id + " could not be made to crash, error " + Marshal.GetLastWin32Error()); }
  // Keys down in this order and up in reverse, through every hook on the machine.
  public static void Chord(byte[] k) { foreach (var c in k) { keybd_event(c, 0, 0, UIntPtr.Zero); System.Threading.Thread.Sleep(60); } for (int i = k.Length; i-- > 0; ) keybd_event(k[i], 0, 2, UIntPtr.Zero); }
  public static void Panic() { Chord(new byte[] { 0xA2, 0x20, 0x1B }); }
  [DllImport("user32")] static extern bool SendNotifyMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  public static void DisplayChange(int w, int h) { SendNotifyMessageW(new IntPtr(0xFFFF), 0x7E, new IntPtr(32), new IntPtr(h << 16 | w)); }
  public static bool Cloaked(long h) { int v; DwmGetWindowAttribute(new IntPtr(h), 14, out v, 4); return v != 0; }
}
'@
function Running-From([string]$Path) { @(Get-Process | Where-Object { [Desk]::PathOf($_.Id).StartsWith("$Path\", 'OrdinalIgnoreCase') }) }
# What is left of a program that should be gone: running, or ended and only not cleared away yet.
function What-Is($P) { $c = Get-CimInstance Win32_Process -Filter "ProcessId=$($P.Id)"; "left over: $($P.ProcessName) $($P.Id), ended: $($P.HasExited), exit code $(if ($P.HasExited) { '0x{0:X}' -f $P.ExitCode }), $($P.HandleCount) handles, threads: $(($P.Threads | ForEach-Object { "$($_.ThreadState)/$(if ($_.ThreadState -eq 'Wait') { $_.WaitReason })" }) -join ' '); Windows' own list has it: $([bool]$c), with path '$($c.ExecutablePath)', parent $($c.ParentProcessId), $($c.CommandLine)" }
function Named($List, [string]$Name) { $List | Where-Object { $_.ProcessName -eq $Name } | Select-Object -First 1 }
function Phase { if (Test-Path $record) { try { ([IO.File]::ReadAllText($record) | ConvertFrom-Json).phase } catch { 'busy' } } else { 'none' } }
function Ids($List) { (@($List) | Sort-Object Id | ForEach-Object { "$($_.ProcessName) $($_.Id)" }) -join ', ' }
function Shell-Id { $p = Named (Running-From $folder) 'quickshell'; if ($p) { $p.Id } else { 0 } }
# Keys by their codes, held together. Keys can't hold the Windows key.
# Monitors that come and go while everything runs, as with a KVM.
function Set-Monitors([string[]]$Lines) { [IO.File]::WriteAllLines('C:\screens\screens.txt', $Lines); $script:pretend = $Lines.Count; [Desk]::OwnChange(); [Rough]::DisplayChange((Width), (Height)) }
# A program that stands in for the user's apps. It writes down the names in its environment and the entries of its PATH.
function Build-Probe {
  New-Item -ItemType Directory -Force C:\probe | Out-Null
  Add-Type -OutputType WindowsApplication -OutputAssembly C:\probe\terminal.exe @'
using System; using System.Collections; using System.IO; using System.Text;
class Probe {
  static void Main() {
    var s = new StringBuilder(); foreach (DictionaryEntry e in Environment.GetEnvironmentVariables()) s.AppendLine("name " + e.Key);
    foreach (var p in (Environment.GetEnvironmentVariable("PATH") ?? "").Split(';')) if (p.Trim() != "") s.AppendLine("path " + p.Trim().TrimEnd('\\'));
    var me = System.Reflection.Assembly.GetExecutingAssembly().Location; File.WriteAllText(me + ".new", s.ToString()); File.Delete(me + ".txt"); File.Move(me + ".new", me + ".txt");
    if (Path.GetFileName(me) == "menuapp.exe") {
      System.Threading.EventWaitHandle done;
      if (System.Threading.EventWaitHandle.TryOpenExisting(@"Local\WinmakaseMenuProbeDone", out done))
        using (done) done.WaitOne(TimeSpan.FromMinutes(5));
    }
  }
}
'@
  Copy-Item C:\probe\terminal.exe C:\probe\menuapp.exe; Copy-Item C:\probe\terminal.exe C:\probe\session.exe
  $l = (New-Object -ComObject WScript.Shell).CreateShortcut("$env:ProgramData\Microsoft\Windows\Start Menu\Programs\Environment Probe.lnk"); $l.TargetPath = 'C:\probe\menuapp.exe'; $l.Save()
}
# What one of them found: the session's names that it can see, and whether its PATH is the one Windows gives this user at sign-in.
function Probed([string]$Name) {
  $file = "C:\probe\$Name.exe.txt"; if (-not (Test-Path $file)) { return $null }; $all = [IO.File]::ReadAllLines($file)
  $names = @($all | Where-Object { $_ -like 'name *' } | ForEach-Object { $_.Substring(5) }); $path = @($all | Where-Object { $_ -like 'path *' } | ForEach-Object { $_.Substring(5) })
  $user = @('Machine', 'User' | ForEach-Object { [Environment]::GetEnvironmentVariable('PATH', $_) -split ';' } | ForEach-Object { $_.Trim().TrimEnd('\') } | Where-Object { $_ })
  $theirs = @($names | Where-Object { $_ -match '^(HOME|USER|LANG|PWD|OLDPWD|SHLVL|TERM|SHELL|_|(OMARCHY|XDG|HYPRLAND|WAYLAND|QS|QML|MSYS|WINMAKASE|QT).*)$' } | Sort-Object)
  [pscustomobject]@{ theirs = $theirs; path = (($path -join ';') -eq ($user -join ';')); said = "$($names.Count) names, of the session's: $(if ($theirs) { $theirs -join ' ' } else { 'none' }); PATH has $($path.Count) entries, the user's has $($user.Count)" }
}
