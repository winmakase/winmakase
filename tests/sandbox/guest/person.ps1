# With -Person the kit's programs run as they do for somebody at his own desk, while one window of an administrator's PowerShell is open below everything else. In a Sandbox everybody is
# an administrator with every right, so what Windows refuses a program because the other window has more of them would never be seen there. The rig's own machine has the account "rig":
# an administrator of his PC, whom Windows signs in with fewer rights and asks before it gives him more, as the operator is on his. After a restart he sits there, his Explorer is as Windows
# started it, and what a scenario opens gets Explorer's token. The rig itself has the full one, as a hand on the mouse reaches every window too.
# A token without its rights, made here, was no such ground: Explorer took it, showed a taskbar and ended seconds later (shell-1225-062152).
Add-Type @'
using System; using System.IO; using System.Runtime.InteropServices; using System.Text; using System.Diagnostics; using Microsoft.Win32.SafeHandles;
public static class Person {
  [DllImport("kernel32")] static extern IntPtr GetCurrentProcess();
  [DllImport("kernel32")] static extern bool CloseHandle(IntPtr h);
  [DllImport("kernel32", SetLastError = true)] static extern IntPtr OpenProcess(uint rights, bool inherit, int id);
  [DllImport("kernel32")] static extern uint ResumeThread(IntPtr h);
  [DllImport("kernel32")] static extern IntPtr GetStdHandle(int n);
  [DllImport("kernel32", CharSet = CharSet.Unicode, SetLastError = true)] static extern IntPtr CreateFileW(string name, uint access, uint share, ref SEC s, uint how, uint flags, IntPtr like);
  [DllImport("advapi32", SetLastError = true)] static extern bool OpenProcessToken(IntPtr p, uint a, out IntPtr t);
  [DllImport("advapi32", SetLastError = true)] static extern bool DuplicateTokenEx(IntPtr t, uint a, IntPtr s, int level, int kind, out IntPtr n);
  [DllImport("advapi32", CharSet = CharSet.Unicode, SetLastError = true)] static extern bool CreateProcessWithTokenW(IntPtr t, uint logon, string app, StringBuilder line, uint flags, IntPtr env, string dir, ref START s, out INFO i);
  [DllImport("user32", SetLastError = true)] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int t, uint f);
  [StructLayout(LayoutKind.Sequential)] struct SEC { public int n; public IntPtr d; public bool inherit; }
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct START { public int cb; public string r, desktop, title; public int x, y, w, h, cx, cy, fill, flags; public short show, r2; public IntPtr r3, i, o, e; }
  [StructLayout(LayoutKind.Sequential)] struct INFO { public IntPtr Process, Thread; public int Id, ThreadId; }
  static void Need(bool ok, string what) { if (!ok) throw new Exception(what + ": error " + Marshal.GetLastWin32Error()); }
  static IntPtr token;
  static void Make() {
    IntPtr his, e = OpenProcess(0x1000, false, Process.GetProcessesByName("explorer")[0].Id); Need(OpenProcessToken(e, 0xA, out his), "Explorer's token"); CloseHandle(e);
    Need(DuplicateTokenEx(his, 0x02000000, IntPtr.Zero, 2, 1, out token), "a copy of it"); CloseHandle(his);
  }
  // This way of starting something gives it the variables of a fresh sign-in, unless it gets a list. It gets ours.
  static IntPtr Variables() { var l = new System.Collections.Generic.SortedDictionary<string, string>(StringComparer.OrdinalIgnoreCase); foreach (System.Collections.DictionaryEntry v in Environment.GetEnvironmentVariables()) l[(string)v.Key] = (string)v.Value; var b = new StringBuilder(); foreach (var v in l) b.Append(v.Key).Append('=').Append(v.Value).Append('\0'); return Marshal.StringToHGlobalUni(b.Append('\0').ToString()); }
  static IntPtr Open(string f, bool read) {
    var s = new SEC { n = Marshal.SizeOf(typeof(SEC)), inherit = true }; var h = CreateFileW(string.IsNullOrEmpty(f) ? "NUL" : f, read ? 0x80000000 : 0x40000000, 7, ref s, read ? 3u : 2u, 0x80, IntPtr.Zero); Need(h != new IntPtr(-1), f); return h;
  }
  // It starts held, so that whoever asked has its handle, and with that its exit code, however soon it ends. It is the one that Windows gave with the start: the process is not opened for it.
  public static Process Run(string line, string dir, bool quiet, bool hidden, string from, string to, string err) {
    if (token == IntPtr.Zero) Make(); var s = new START(); s.cb = Marshal.SizeOf(typeof(START)); INFO i; var files = from != null || to != null || err != null;
    if (hidden) { s.flags |= 1; s.show = 0; } if (files) { s.flags |= 0x100; s.i = Open(from, true); s.o = Open(to, false); s.e = Open(err, false); }
    var all = Variables(); try { Need(CreateProcessWithTokenW(token, 0, null, new StringBuilder(line), 0x404u | (quiet ? 0x08000000u : 0x10u), all, dir, ref s, out i), line); }
    finally { Marshal.FreeHGlobal(all); if (files) { CloseHandle(s.i); CloseHandle(s.o); CloseHandle(s.e); } }
    try { var p = Process.GetProcessById(i.Id); typeof(Process).GetMethod("SetProcessHandle", System.Reflection.BindingFlags.Instance | System.Reflection.BindingFlags.NonPublic).Invoke(p, new object[] { new Microsoft.Win32.SafeHandles.SafeProcessHandle(i.Process, true) }); return p; } finally { ResumeThread(i.Thread); CloseHandle(i.Thread); }
  }
}
'@
Add-Type -OutputAssembly "$env:TEMP\reach.exe" -OutputType ConsoleApplication -TypeDefinition 'using System; using System.Runtime.InteropServices; static class R { [DllImport("user32", SetLastError = true)] static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int w, int t, uint f); static int Main(string[] a) { return SetWindowPos(new IntPtr(long.Parse(a[0])), IntPtr.Zero, 0, 0, 0, 0, 0x17) ? 0 : Marshal.GetLastWin32Error(); } }'
# What a scenario starts, it starts as that person does. "-Verb RunAs" is the way to an administrator's window, here as everywhere. "&" and [Diagnostics.Process]::Start are the rig's own hand
# and keep its rights: right for asking hyprctl something, wrong for an app that should be his.
function Start-Process {
  param([Parameter(Position = 0)][string]$FilePath, [Parameter(Position = 1)][string[]]$ArgumentList, [string]$WorkingDirectory, [switch]$PassThru, [switch]$Wait, [switch]$NoNewWindow, [string]$WindowStyle, [string]$RedirectStandardInput, [string]$RedirectStandardOutput, [string]$RedirectStandardError, [string]$Verb)
  if ($Verb) { $null = $PSBoundParameters.Remove('Verb'); if ($Verb -ne 'RunAs') { $PSBoundParameters.Verb = $Verb }; return Microsoft.PowerShell.Management\Start-Process @PSBoundParameters }
  $exe = @(Get-Command $FilePath -CommandType Application -ErrorAction SilentlyContinue)[0].Path; $q = [char]34
  # A page of the settings, a document, a shortcut: Explorer opens it, as when somebody clicks it.
  $line = if ($exe -like '*.exe') { "$q$exe$q $ArgumentList" } else { "$($q)C:\Windows\explorer.exe$q $q$FilePath$q" }; $file = { param($f) if ($f) { $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($f) } else { [NullString]::Value } }
  $p = [Person]::Run($line.Trim(), $(if ($WorkingDirectory) { $WorkingDirectory } else { (Get-Location -PSProvider FileSystem).ProviderPath }), [bool]$NoNewWindow, $WindowStyle -eq 'Hidden', (& $file $RedirectStandardInput), (& $file $RedirectStandardOutput), (& $file $RedirectStandardError))
  if ($Wait) { $p.WaitForExit() }; if ($PassThru) { $p }
}
# What Windows answers when a program of his moves a window: 0, or 5 for "access denied".
function Reach([long]$Window) { $p = Start-Process "$env:TEMP\reach.exe" "$Window" -PassThru -Wait -NoNewWindow; $p.ExitCode }
$boss = $null # the administrator's window, for a scenario that wants to know which one it is
# The first part: he is signed in next. The account is the machine's own, from its Setup, and its password is a new one that nobody sees, in a machine that goes back to its checkpoint.
function Sign-Him-In {
  $word = "Aa1-$([guid]::NewGuid().ToString('N'))"; Set-LocalUser rig -Password (ConvertTo-SecureString $word -AsPlainText -Force) -ErrorAction Stop; Enable-LocalUser rig
  $in = { @(Get-LocalGroupMember -SID S-1-5-32-544 -ErrorAction SilentlyContinue | ForEach-Object { "$($_.SID)" }) }; $sid = "$((Get-LocalUser rig).SID)"
  if ($sid -notin (& $in)) { Add-LocalGroupMember -SID S-1-5-32-544 -Member (Get-LocalUser rig) -ErrorAction Stop; Note 'the account rig' 'was no administrator in this machine, though its Setup was told so, and is one for this run' }
  Next-Signs-In rig $word -Administrator; $script:rigHandsOver = $true; Restart-Windows
}
# The second: he is there.
function Be-A-Person {
  $w = [Diagnostics.Stopwatch]::StartNew(); $tray = [Desk]::FindWindowW('Shell_TrayWnd', [NullString]::Value); $null = Start-Process subst.exe 'T: C:\t' -Wait -NoNewWindow # a drive made with an administrator's token is not there for his programs
  $bar = if ($tray -ne [IntPtr]::Zero) { Reach $tray.ToInt64() } else { 'no taskbar' }; $drive = (Start-Process cmd.exe '/c if exist T:\version (exit 7)' -Wait -PassThru -NoNewWindow).ExitCode -eq 7
  $script:boss = Start-Process C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe '-NoProfile -NoExit -Command "$host.UI.RawUI.WindowTitle = ''Administrator: PowerShell''"' -Verb RunAs -PassThru
  Until 20 { $boss.Refresh(); $boss.MainWindowHandle -ne 0 } | Out-Null; $h = $boss.MainWindowHandle; $null = [Person]::SetWindowPos($h, [IntPtr]::Zero, 60, (Height) - 480, 760, 380, 0x14); $his = if ($h -ne 0) { Reach $h.ToInt64() } else { 'no window' }
  # A first sign-in opens Start over everything, and a click beside it closes it.
  foreach ($n in 1..3) { Click ((Width) - 40) ([int]((Height) / 2)); if ((Until 3 { (Say-Front (Front)) -match '\[(Progman|WorkerW)\]' }) -ge 0) { break } }
  $said = "$($env:USERNAME)'s own programs may move the taskbar (error $bar) and not the administrator's PowerShell that is open below (error $his), T: is there for them: $drive. In front: $(Say-Front (Front)). $($w.ElapsedMilliseconds) ms"; Note 'as a person at his own desk' $said
  if ($bar -ne 0 -or $his -ne 5 -or -not $drive) { throw "NOT A RESULT: this is no person's desk: $said. It should be error 0, error 5, True" }
}
