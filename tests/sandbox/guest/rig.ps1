# The guest side of the rig, on Windows PowerShell 5.1. Installs the kit, runs one scenario, writes checks.json.
param([string]$Run, [string]$Scenario, [switch]$Loaded, [Alias('Person')][switch]$rigPerson, [Alias('Part')][int]$rigPart = 1, [Alias('Restart')][switch]$rigRestart, [Alias('Lay')][switch]$rigLay) # part 2 is the same scenario after Restart-Windows
# A scenario is read into this file's scope, where a parameter keeps its kind for good: with an [int]$Part every "foreach ($part in 'cmd', 'git')" of a scenario stops.
# So what a scenario may read is an ordinary variable, and the rig goes by its own.
$Part = $rigPart
# Restarts Windows as somebody does who sits there: from his own session, and every program is asked first. With a wait of a second shutdown would just end them.
if ($rigRestart) { C:\Windows\System32\shutdown.exe /r /t 0; exit $LASTEXITCODE }
$ErrorActionPreference = 'Continue'; $rigBorn = [Diagnostics.Process]::GetCurrentProcess().StartTime; $rigMarks = @()
# When the rig in here was how far, counted from the start of its program: what a run spends before its scenario.
function Mark([string]$What) { $script:rigMarks += "$What $([int]((Get-Date) - $rigBorn).TotalMilliseconds)" }
Mark 'this script'
$desktop = 'C:\Users\WDAGUtilityAccount\Desktop'
foreach ($n in 'kit', 'out') { if (-not (Test-Path "C:\$n")) { New-Item -ItemType SymbolicLink -Path "C:\$n" -Target "$desktop\$n" | Out-Null } }
$Out = "C:\out\$Run"; New-Item -ItemType Directory -Force $Out | Out-Null
Start-Transcript "$Out\run.txt" -Append | Out-Null
Set-Location C:\
$Kit = Get-Content C:\kit\kit.json -Raw | ConvertFrom-Json
$checks = New-Object Collections.ArrayList; $notes = New-Object Collections.ArrayList; $Kept = $null
if ($rigPart -gt 1) { $was = [IO.File]::ReadAllText("$Out\part.json") | ConvertFrom-Json; foreach ($c in $was.checks) { [void]$checks.Add($c) }; foreach ($c in $was.notes) { [void]$notes.Add($c) }; $Kept = $was.kept; "---- part $rigPart, after a restart of Windows ----" }
# With -Person the first part only signs him in. For the scenario its first part begins there (person.ps1).
$rigHeSits = $rigPerson -and $rigPart -gt 1; if ($rigHeSits) { $rigPart = $Part = 1 }; $rigHandsOver = $false
$shell = $null; $lostDisplay = ''; $hyprPipe = '\\.\pipe\t\run\hypr\rig\.socket.sock'

Add-Type -AssemblyName System.Windows.Forms, System.Drawing
# The rig's own helpers, compiled once in each Windows, by the sum of their text, and only loaded after that. Each scenario compiled them anew, for 2.5 s.
function Types([string]$Code, [string[]]$With = 'System') {
  $sum = [BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash([Text.Encoding]::UTF8.GetBytes("$With $Code"))).Replace('-', '').Substring(0, 16); $dll = "C:\kit-types\$sum.dll"
  if (-not [IO.File]::Exists($dll)) { $new = "C:\kit-types\$PID"; $null = [IO.Directory]::CreateDirectory($new); Add-Type -TypeDefinition $Code -ReferencedAssemblies $With -OutputAssembly "$new\$sum.dll" -OutputType Library; [IO.File]::Move("$new\$sum.dll", $dll) }
  Add-Type -Path $dll
}
Types @'
using System; using System.Collections.Generic; using System.IO; using System.Runtime.InteropServices; using System.Security.Cryptography; using System.Text;
// How a program ranks for Windows: its share of the processors, of the disk and of the memory. Whatever it starts gets the same. A scheduled task gives 6, 1, 2
// unless it says otherwise, and what a user starts has 8, 2, 5 (both read on vm).
public static class Rank {
  [DllImport("ntdll")] static extern int NtQueryInformationProcess(IntPtr p, int what, ref int v, int size, out int got);
  [DllImport("ntdll")] static extern int NtSetInformationProcess(IntPtr p, int what, ref int v, int size);
  [DllImport("kernel32")] static extern IntPtr OpenProcess(uint rights, bool inherit, int id); [DllImport("kernel32")] static extern bool CloseHandle(IntPtr h);
  static int Ask(System.Diagnostics.Process p, int what) { var h = OpenProcess(0x400, false, p.Id); if (h == IntPtr.Zero) return -1; int v = -1, got; var r = NtQueryInformationProcess(h, what, ref v, 4, out got); CloseHandle(h); return r == 0 ? v : -1; }
  public static string Of(int id) { using (var p = System.Diagnostics.Process.GetProcessById(id)) return "processors " + p.BasePriority + ", disk " + Ask(p, 33) + ", memory " + Ask(p, 39); }
  public static void AsAUsers(int id) { using (var p = System.Diagnostics.Process.GetProcessById(id)) { p.PriorityClass = System.Diagnostics.ProcessPriorityClass.Normal; int v = 2; var h = OpenProcess(0x200, false, id); NtSetInformationProcess(h, 33, ref v, 4); v = 5; NtSetInformationProcess(h, 39, ref v, 4); CloseHandle(h); } }
}
// Every scenario gets the programs as the kit has them. The one before it may have put another build in their place or a library beside them, and a
// program that Windows still holds can be moved away but not overwritten. Links are left alone. Gives the names of what wasn't as it should be.
public static class Kit {
  static void Walk(DirectoryInfo at, int cut, Dictionary<string, FileInfo> to) {
    foreach (var e in at.EnumerateFileSystemInfos()) {
      if ((e.Attributes & FileAttributes.ReparsePoint) != 0) continue;
      var sub = e as DirectoryInfo; if (sub != null) Walk(sub, cut, to); else to[e.FullName.Substring(cut).Replace('\\', '/')] = (FileInfo)e;
    }
  }
  static Dictionary<string, FileInfo> Files(string root, IEnumerable<string> tops) {
    var all = new Dictionary<string, FileInfo>(StringComparer.OrdinalIgnoreCase); foreach (var t in tops) { var d = new DirectoryInfo(root + "\\" + t); if (d.Exists) Walk(d, root.Length + 1, all); } return all;
  }
  // Names of one and the same file, in both folders: one is a file, and the others are links of it. One that is there already stays that file.
  [DllImport("kernel32", CharSet = CharSet.Unicode, SetLastError = true)] static extern bool CreateHardLinkW(string name, string of, IntPtr none);
  public static void Link(string kit, string here, string[] names) {
    var to = Array.ConvertAll(names, n => here + "\\" + n.Replace('/', '\\')); Directory.CreateDirectory(Path.GetDirectoryName(to[0])); if (!File.Exists(to[0])) File.Copy(kit + "\\" + names[0].Replace('/', '\\'), to[0]);
    for (var i = 1; i < to.Length; i++) { File.Delete(to[i]); if (!CreateHardLinkW(to[i], to[0], IntPtr.Zero)) throw new IOException("no link " + to[i] + ": error " + Marshal.GetLastWin32Error()); }
  }
  public static string[] PutBack(string kit, string here, string away, string[] tops, string[] names) {
    var should = Files(kit, tops); var have = Files(here, tops); var known = new HashSet<string>(names, StringComparer.OrdinalIgnoreCase); var said = new List<string>();
    Action<string> aside = f => { Directory.CreateDirectory(away); File.Move(f, away + "\\" + Guid.NewGuid().ToString("N")); };
    foreach (var f in have) if (!known.Contains(f.Key)) { aside(f.Value.FullName); said.Add("+" + f.Key); }
    foreach (var name in names) {
      FileInfo a, b; if (!should.TryGetValue(name, out a)) continue; if (have.TryGetValue(name, out b) && a.Length == b.Length && a.LastWriteTimeUtc == b.LastWriteTimeUtc) continue;
      var to = here + "\\" + name.Replace('/', '\\'); if (File.Exists(to)) aside(to); Directory.CreateDirectory(Path.GetDirectoryName(to)); a.CopyTo(to); said.Add(name);
    }
    return said.ToArray();
  }
}
'@
Types ([IO.File]::ReadAllText('C:\kit\rig\Desk.cs'))

# On the rig's own machine a scheduled task starts all this, and a shell started from there would rank below what a user starts.
Mark 'its helpers'; $rankWas = [Rank]::Of($PID); [Rank]::AsAUsers($PID); $rankIs = [Rank]::Of($PID)
# Windows writes down every program that starts from here on, with its path. The switch by its number, as its name is another in other languages. Each file is summed when it is first
# started and again when it has changed, on a thread that gives way to all others: by the end an installation may be gone, or another build may lie under the same name.
auditpol /set /subcategory:'{0CCE922B-69AE-11D9-BED3-505054503030}' /success:enable 2>&1 | Out-Null; $rigSees = -not $LASTEXITCODE; if ($rigPart -eq 1 -or -not (Test-Path C:\kit-began.txt)) { [IO.File]::WriteAllText('C:\kit-began.txt', [DateTime]::UtcNow.ToString('o')) }
Types -With System.Core -Code @'
using System; using System.Collections.Generic; using System.Diagnostics.Eventing.Reader; using System.IO; using System.Linq; using System.Runtime.InteropServices; using System.Security.Cryptography; using System.Text.RegularExpressions; using System.Threading;
public static class Started {
  static readonly Regex theirs = new Regex(@"^(?!C:\\)|^C:\\(Windows|Program Files|Program Files \(x86\)|ProgramData|git|pwsh)\\", RegexOptions.IgnoreCase); static EventLogWatcher watcher; public static string Trouble = ""; static readonly HashSet<long> seen = new HashSet<long>(); static volatile bool settling;
  // path -> what was there when it started: its size and time, its sum. The last one counts for "is it still the same", all of them are told.
  static readonly Dictionary<string, List<string[]>> all = new Dictionary<string, List<string[]>>(StringComparer.OrdinalIgnoreCase); static readonly Dictionary<string, int> times = new Dictionary<string, int>(StringComparer.OrdinalIgnoreCase), high = new Dictionary<string, int>(StringComparer.OrdinalIgnoreCase);
  static string Path(EventRecord e) { var p = e.Properties.Count > 5 ? e.Properties[5].Value as string : null; return p == null || theirs.IsMatch(p) ? null : p; }
  static void Look(string p) {
    var f = new FileInfo(p); List<string[]> had; if (!all.TryGetValue(p, out had)) all[p] = had = new List<string[]>(); if (!f.Exists) return;
    var state = f.Length + " " + f.LastWriteTimeUtc.Ticks; if (had.Count > 0 && had[had.Count - 1][0] == state) return;
    try { using (var s = new FileStream(p, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete, 1 << 16)) using (var h = SHA256.Create()) had.Add(new[] { state, BitConverter.ToString(h.ComputeHash(s)).Replace("-", "") }); } catch (IOException) { } catch (UnauthorizedAccessException) { }
  }
  public static void Watch(string kept) {
    if (File.Exists(kept)) foreach (var l in File.ReadAllLines(kept)) { var c = l.Split('\t'); List<string[]> had; if (!all.TryGetValue(c[0], out had)) all[c[0]] = had = new List<string[]>(); if (c.Length > 2) had.Add(new[] { c[1], c[2] }); }
    watcher = new EventLogWatcher(new EventLogQuery("Security", PathType.LogName, "*[System[EventID=4688]]"));
    watcher.EventRecordWritten += (o, a) => { if (a.EventRecord == null) { if (a.EventException != null) Trouble = a.EventException.Message; return; } var was = Thread.CurrentThread.Priority; try { Thread.CurrentThread.Priority = ThreadPriority.Lowest; using (a.EventRecord) { if (settling) lock (seen) { seen.Add(Convert.ToInt64(a.EventRecord.Properties[4].Value)); Monitor.PulseAll(seen); } var p = Path(a.EventRecord); if (p != null) lock (all) Look(p); } } catch (Exception x) { Trouble = x.Message; } finally { Thread.CurrentThread.Priority = was; } };
    watcher.Enabled = true;
  }
  // Windows writes a start down some seconds late, but in order. So one more program is started, and when that one has come, all before it have. How long that took, or -1.
  public static int Settle(int ms) {
    settling = true; var w = System.Diagnostics.Stopwatch.StartNew(); var i = new System.Diagnostics.ProcessStartInfo(Environment.SystemDirectory + @"\cmd.exe", "/c exit") { UseShellExecute = false, CreateNoWindow = true };
    using (var p = System.Diagnostics.Process.Start(i)) lock (seen) while (!seen.Contains(p.Id)) { var left = ms - (int)w.ElapsedMilliseconds; if (left <= 0 || !Monitor.Wait(seen, left)) return seen.Contains(p.Id) ? (int)w.ElapsedMilliseconds : -1; } return (int)w.ElapsedMilliseconds;
  }
  public static void Keep(string kept) { lock (all) File.WriteAllLines(kept, all.SelectMany(a => a.Value.Count == 0 ? new[] { a.Key } : a.Value.Select(v => a.Key + "\t" + v[0] + "\t" + v[1]))); }
  // Everything that started since then: path, sum or nothing, how often, how often with more rights than a person's programs have. What the watcher has not come to yet is looked at now.
  public static string[][] Since(string utc) {
    if (watcher != null) watcher.Enabled = false;
    using (var r = new EventLogReader(new EventLogQuery("Security", PathType.LogName, "*[System[EventID=4688 and TimeCreated[@SystemTime>='" + utc + "']]]"))) for (EventRecord e; (e = r.ReadEvent()) != null;) using (e) { var p = Path(e); if (p == null) continue; int n; times.TryGetValue(p, out n); times[p] = n + 1; high.TryGetValue(p, out n); high[p] = n + (e.Properties.Count > 14 && e.Properties[14].Value + "" == "S-1-16-8192" ? 0 : 1); }
    lock (all) { foreach (var p in times.Keys) if (!all.ContainsKey(p)) Look(p); return times.OrderBy(t => t.Key).SelectMany(t => all[t.Key].Count == 0 ? new[] { new[] { t.Key, "", t.Value.ToString(), high[t.Key].ToString() } } : all[t.Key].Select(v => new[] { t.Key, v[1], t.Value.ToString(), high[t.Key].ToString() })).ToArray(); }
  }
  // Which program of ours opened another one with the right to read its memory. Windows writes down, into one file and in order, who starts, who ends and who opens whom (its own providers, so no
  // program is asked), and whoever had a number at an opening is who came with it last and has not ended. Sees: the opening that the rig plants was told of, without which an empty list says nothing.
  // The tests' own stand in a list of their own, Tests: the scenario, which runs in the rig's process, and every PowerShell, one that the kit started too. What runs on the PC itself and not in this Windows (agent.ps1, desk.ps1) is not seen here.
  public static int Openings, Starts; public static bool Sees; public static string[] Tests; public static string Took = "";
  static readonly Guid lives = new Guid("22fb2cd6-0e7b-422b-a0c7-2fad1fd0e716"), opens = new Guid("e02a841c-75a3-4fa7-afc8-ae09cf9b7f23");
  [System.Runtime.InteropServices.DllImport("kernel32", CharSet = System.Runtime.InteropServices.CharSet.Unicode)] static extern uint QueryDosDevice(string drive, System.Text.StringBuilder to, int size);
  static string NameOf(string p) { return p == null ? null : p.IndexOf(@"\git\usr\bin\", StringComparison.OrdinalIgnoreCase) >= 0 ? "git's programs" : System.IO.Path.GetFileName(p); }
  // An update has the kit before running as well, and what that one does is not the new one's: where two kits ran, the commit in the folder's name says whose program it was.
  static string KitOf(string p) { return p == null ? "" : Regex.Match(p, @"\\winmakase-[^\\]*-([0-9a-f]{7,})\\", RegexOptions.IgnoreCase).Groups[1].Value; }
  // Each event of that file as it lies there (EVENT_RECORD, 64 bits). The event log's own reader makes an object of every one and of all that is in it: 4 s for the 60,000 of an ordinary scenario, 28 s for session-rough's.
  delegate void OnEvent(IntPtr e); static readonly long lives1 = Half(lives, 0), lives2 = Half(lives, 8), opens1 = Half(opens, 0), opens2 = Half(opens, 8); static long Half(Guid g, int at) { return BitConverter.ToInt64(g.ToByteArray(), at); }
  [DllImport("advapi32", EntryPoint = "OpenTraceW", SetLastError = true)] static extern ulong OpenTrace(IntPtr file); [DllImport("advapi32")] static extern int ProcessTrace(ulong[] all, int count, IntPtr from, IntPtr to); [DllImport("advapi32")] static extern int CloseTrace(ulong one);
  static void Each(string etl, Action<IntPtr> on) {
    // EVENT_TRACE_LOGFILEW, 448 bytes: the file's name, at 28 how (as records), at 424 whom to call. Nothing may be thrown through Windows' own code, so what goes wrong is kept and thrown behind it.
    Exception broke = null; OnEvent call = e => { if (broke == null) try { on(e); } catch (Exception x) { broke = x; } }; var file = Marshal.AllocHGlobal(448); var name = Marshal.StringToHGlobalUni(etl); var h = ulong.MaxValue;
    try {
      for (var i = 0; i < 448; i += 8) Marshal.WriteInt64(file, i, 0); Marshal.WriteIntPtr(file, 0, name); Marshal.WriteInt32(file, 28, 0x10000000); Marshal.WriteIntPtr(file, 424, Marshal.GetFunctionPointerForDelegate(call));
      h = OpenTrace(file); if (h == ulong.MaxValue) throw new System.ComponentModel.Win32Exception(); var said = ProcessTrace(new[] { h }, 1, IntPtr.Zero, IntPtr.Zero); if (said != 0) throw new System.ComponentModel.Win32Exception(said);
    } finally { if (h != ulong.MaxValue) CloseTrace(h); Marshal.FreeHGlobal(file); Marshal.FreeHGlobal(name); GC.KeepAlive(call); }
    if (broke != null) throw broke;
  }
  // The program's path in what Windows says of a start. Where it stands there differs from one Windows to the next, and it always begins with "\Device\".
  static string PathIn(IntPtr v, int size) { for (var i = 0; i + 16 <= size; i += 2) if (Marshal.ReadInt64(v, i) == 0x007600650044005CL && Marshal.ReadInt64(v, i + 8) == 0x005C006500630069L) return Marshal.PtrToStringUni(IntPtr.Add(v, i)); return ""; }
  public static string[] Readers(string etl, string utc, int me, DateTime boot) {
    var had = new Dictionary<long, string>(); var found = new SortedDictionary<string, int>(StringComparer.Ordinal); var tests = new SortedDictionary<string, int>(StringComparer.Ordinal); var running = new Dictionary<long, string>(); var kits = new HashSet<string>(); var before = new List<KeyValuePair<DateTime, KeyValuePair<long, string>>>(); var first = true;
    var w = System.Diagnostics.Stopwatch.StartNew(); var to = new System.Text.StringBuilder(260); QueryDosDevice("C:", to, 260); var c = to + @"\";
    // What came before that file, from the security log, since Windows was started: no number is kept over that.
    using (var r = new EventLogReader(new EventLogQuery("Security", PathType.LogName, "*[System[EventID=4688 and TimeCreated[@SystemTime>='" + utc + "']]]"))) for (EventRecord e; (e = r.ReadEvent()) != null;) using (e) {
      var p = e.Properties[5].Value as string; if (KitOf(p) != "") kits.Add(KitOf(p)); if (e.TimeCreated.Value >= boot) before.Add(new KeyValuePair<DateTime, KeyValuePair<long, string>>(e.TimeCreated.Value, new KeyValuePair<long, string>(Convert.ToInt64(e.Properties[4].Value), p))); }
    var log = w.ElapsedMilliseconds; Each(etl, e => {
      if (first) { first = false; var at = DateTime.FromFileTime(Marshal.ReadInt64(e, 16)); foreach (var b in before) if (b.Key < at) had[b.Value.Key] = b.Value.Value; }
      long half1 = Marshal.ReadInt64(e, 24), half2 = Marshal.ReadInt64(e, 32); var kind = Marshal.ReadInt16(e, 40); var v = Marshal.ReadIntPtr(e, 96);
      if (half1 == lives1 && half2 == lives2) {
        if (kind != 1 && kind != 2) return; long id = (uint)Marshal.ReadInt32(v); if (kind == 2) { had.Remove(id); return; }
        var path = PathIn(v, (ushort)Marshal.ReadInt16(e, 86)); had[id] = path.StartsWith(c, StringComparison.OrdinalIgnoreCase) ? @"C:\" + path.Substring(c.Length) : path; Starts++; return; }
      if (half1 != opens1 || half2 != opens2 || kind != 5) return;
      Openings++; long rights = (uint)Marshal.ReadInt32(v, 4); if ((rights & 0x92000010L) == 0) return; // to read, or all that reading is part of
      long by = (uint)Marshal.ReadInt32(e, 12), whom = (uint)Marshal.ReadInt32(v); if (by == whom) { if (by == me) Sees = true; return; }
      string p, o; had.TryGetValue(by, out p); var test = by == me || (p != null && Regex.IsMatch(p, @"\\(powershell|pwsh)\.exe$", RegexOptions.IgnoreCase)); if (!test && (p == null || theirs.IsMatch(p))) return; had.TryGetValue(whom, out o); var t = NameOf(o);
      if (t == null && !running.TryGetValue(whom, out t)) { try { t = System.Diagnostics.Process.GetProcessById((int)whom).ProcessName + ".exe"; } catch (ArgumentException) { t = "one that had ended"; } running[whom] = t; }
      var name = by == me ? "the scenario" : NameOf(p); if (kits.Count > 1 && KitOf(p) != "" && name != "git's programs") name += " of " + KitOf(p); var key = name + " opened " + t + " with 0x" + rights.ToString("X") + (Marshal.ReadInt32(v, 8) == 0 ? "" : ", refused"); int n; var to1 = test ? tests : found; to1.TryGetValue(key, out n); to1[key] = n + 1; });
    Took = "the log " + log + " ms, the file " + (w.ElapsedMilliseconds - log); Tests = tests.Select(f => f.Key + ", " + f.Value + " times").ToArray(); return found.Select(f => f.Key + ", " + f.Value + " times").ToArray();
  }
}
'@
if ($rigPart -eq 1 -and (Test-Path C:\kit-ran.tsv)) { [IO.File]::Delete('C:\kit-ran.tsv') }; if ($rigSees) { try { [Started]::Watch('C:\kit-ran.tsv') } catch { "what starts is only looked at in the end: $_" } }
# Who opens whom, and with which rights, from here on. It goes into a file that is read at the end.
$rigTrace = "C:\kit-opens-$rigPart.etl"; $rigOpens = $false; if ($rigSees) { [IO.File]::Delete($rigTrace); [IO.File]::WriteAllLines('C:\kit-trace.txt', [string[]]('{e02a841c-75a3-4fa7-afc8-ae09cf9b7f23} 0xffffffffffffffff 0xff', '{22fb2cd6-0e7b-422b-a0c7-2fad1fd0e716} 0x10 0xff'))
  logman.exe create trace rig-opens -pf C:\kit-trace.txt -bs 64 -nb 16 64 -o $rigTrace -ets 2>&1 | Out-Null; $rigOpens = -not $LASTEXITCODE }
if ($rigPart -eq 1) { [IO.File]::Delete('C:\kit-readers.txt'); [IO.File]::Delete('C:\kit-tests-read.txt') }
function Read-Opens {
  if (-not $rigOpens) { return }; $script:rigOpens = $false; $null = [Diagnostics.Process]::GetProcessById($PID).Handle; logman.exe stop rig-opens -ets 2>&1 | Out-Null
  $boot = if ($rigPart -gt 1) { (Get-WinEvent -FilterHashtable @{ LogName = 'System'; ProviderName = 'Microsoft-Windows-Kernel-General'; Id = 12 } -MaxEvents 1 -ErrorAction Stop).TimeCreated } else { [DateTime]::MinValue }
  [IO.File]::AppendAllLines('C:\kit-readers.txt', [string[]]@([Started]::Readers($rigTrace, [IO.File]::ReadAllText('C:\kit-began.txt'), $PID, $boot))); [IO.File]::AppendAllLines('C:\kit-tests-read.txt', [string[]]@([Started]::Tests)); if (-not [Started]::Sees) { throw 'Windows did not tell of the opening that the rig planted, so who opened whom is not known' }; if (-not [Started]::Starts) { throw 'Windows told of no start, so whose number it was is not known' }
}

# ---- What a scenario can call ----

# What a run stood on, read at its end: the rank its programs began with, whether Windows Defender watched, and each program that ran, by the sum of its file, held against the
# list of what the kit has. The list of names alone would say what was laid there and not what ran: on 25 December a scenario judged the shell that the one before had left.
# A scenario that is about another build on purpose says so in its head: "# Other builds: why".
$ground = $rigWas = $null
function Say-Ground {
  $g = [ordered]@{ person = [bool]$rigPerson; rank = [Rank]::Of($PID); elevated = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole('Administrators'); defender = 'not there'; programs = @(); wrong = @() }
  try { $d = Get-CimInstance -Namespace root/Microsoft/Windows/Defender -ClassName MSFT_MpComputerStatus -ErrorAction Stop; $g.defender = "$(if ($d.RealTimeProtectionEnabled) { 'on' } else { 'off' }), service $(if ($d.AMServiceEnabled) { 'on' } else { 'off' })" } catch { $s = Get-Service WinDefend -ErrorAction SilentlyContinue; if ($s) { $g.defender = "off, its service is $($s.Status)" } }
  if ($g.rank -ne 'processors 8, disk 2, memory 5') { $g.wrong += "the rig's programs began with the rank $($g.rank), and what a user starts has 8, 2, 5" }
  if (-not $rigSees) { $g.programs = @('not seen, as this account may not switch on what Windows writes down about it'); return $g }
  $g.late = [Started]::Settle(30000); if ($g.late -lt 0) { $g.trouble = 'Windows did not write down the last start within 30 s, so some programs may be missing here' }
  $ran = @([Started]::Since([IO.File]::ReadAllText('C:\kit-began.txt'))); $meant = (Get-Content "C:\kit\scenarios\$Scenario.ps1" -Raw) -match '(?m)^# Other builds: \S'
  $known = New-Object 'Collections.Generic.HashSet[string]' ([StringComparer]::OrdinalIgnoreCase); foreach ($h in $manifest.Values) { [void]$known.Add($h) }
  if (Test-Path C:\t\install) { Add-Type -AssemblyName System.IO.Compression.FileSystem; foreach ($f in Get-Item C:\t\install\zip-*\*.zip) { $z = [IO.Compression.ZipFile]::OpenRead($f.FullName); try { $e = $z.GetEntry('files.sha256'); if ($e) { $r = New-Object IO.StreamReader $e.Open(); foreach ($l in $r.ReadToEnd() -split "`n") { if ($l -match '^([0-9a-fA-F]{64})\s') { [void]$known.Add($Matches[1]) } } } } finally { $z.Dispose() } } }
  foreach ($one in $ran) {
    $p, $sum, $n, $high = $one; $name = [IO.Path]::GetFileNameWithoutExtension($p); $should = if ($p -like 'C:\t\*') { $manifest[$p.Substring(5).Replace('\', '/')] }
    $is = if (-not $sum) { 'gone before it could be read' } elseif ($should) { if ($sum -eq $should) { 'as in the kit' } else { 'NOT THE KIT''S' } } elseif ($known.Contains($sum)) { 'a copy of the kit''s' } else { 'not in the kit' }
    $g.programs += "$p $(if ($sum) { $sum.Substring(0, 16) } else { '-' }) x$n $is, $(if ($high -eq '0') { 'not elevated' } elseif ($high -eq $n) { 'elevated' } else { "elevated $high times of $n" })"
    if ($rigPerson -and $high -eq $n -and $name -in 'quickshell', 'winmakase-hypr', 'winmakase-session') { $g.wrong += "$p ran with an administrator's rights, and this run is to judge it without" }
    if (-not $meant -and ($is -eq 'NOT THE KIT''S' -or ($is -eq 'not in the kit' -and $name -match '^(quickshell|qs|winmakase|winmakase-(hypr|session|omarchy)|omarchy(-.+)?|hyprctl)$'))) { $g.wrong += "$p ran, and its sum $($sum.Substring(0, 16)) is not one of the kit's" }
  }
  if ([Started]::Trouble) { $g.trouble = "$($g.trouble) $([Started]::Trouble)".Trim() }
  if ($rigOpens) { try { Read-Opens; $g.openings = [Started]::Openings; $g.readers = @([IO.File]::ReadAllLines('C:\kit-readers.txt') | Select-Object -Unique); $g.testers = @([IO.File]::ReadAllLines('C:\kit-tests-read.txt') | Select-Object -Unique) } catch { $g.trouble = "$($g.trouble) $_".Trim() } }
  $g
}

# Who has the keyboard: the program and its window's class, never the title.
function Say-Front($Win) { if ($Win) { "$((Get-Process -Id $Win.Process -ErrorAction SilentlyContinue).ProcessName) [$($Win.Class)]" } else { 'nobody' } }
function Front { $h = [Desk]::GetForegroundWindow(); if ($h -ne [IntPtr]::Zero) { [Desk]::Describe($h) } }
# The keyboard as every scenario finds it, whoever ran before it in this Sandbox: Caps Lock off, Num Lock as at sign-in, nothing held down. What had to be
# put right is said together with whose it was, and one that can't be put right is red, as every letter typed after it would be wrong.
function Set-Keyboard {
  $kept = 'C:\kit-keyboard.txt'; $was = if (Test-Path $kept) { @(Get-Content $kept) } else { @("$([Desk]::Light(0x90))", 'its sign-in') }; $right = @(); $script:rigAfter = $was[1]
  foreach ($k in [Desk]::Held()) { [Desk]::LetGo($k); $right += "key 0x$($k.ToString('X2')) was held down" }
  if ([Desk]::Light(0x14)) { [Desk]::Press(0x14); $right += 'Caps Lock was on' }
  if ("$([Desk]::Light(0x90))" -ne $was[0]) { [Desk]::Press(0x90); $right += "Num Lock was $(if ($was[0] -eq 'True') { 'off' } else { 'on' })" }
  if ($right) { Note 'the keyboard was put right' "$($right -join ', '), after $($was[1])" }
  $held = @([Desk]::Held()); if ($held.Count -or [Desk]::Light(0x14) -or "$([Desk]::Light(0x90))" -ne $was[0]) { Check 'the keyboard could be put right' $false "Caps Lock $([Desk]::Light(0x14)), Num Lock $([Desk]::Light(0x90)) and not $($was[0]), held: $(($held | ForEach-Object { '0x' + $_.ToString('X2') }) -join ' '), after $($was[1])" }
  [IO.File]::WriteAllLines($kept, [string[]]@($was[0], $Scenario))
}
# The ground is not put right, as nobody's desk starts from the same one either: the scenario before can leave the taskbar with the keyboard. Every result says what was in front
# when the scenario began, and after which one. When a set-up fails and that was neither the desktop nor a window of the scenario's own, or it is neither at that moment, the
# verdict says so too, so that whoever reads it sees at once which kind of red it is.
$rigAfter = ''; $rigBegan = $null; $rigAtRed = $null
function Ground($Win) {
  $kind = if (-not $Win) { 'other' } elseif ($Win.Class -in 'Progman', 'WorkerW') { 'desktop' } else { $p = Get-Process -Id $Win.Process -ErrorAction SilentlyContinue; if ($scenarioRan -and $p.StartTime -gt (Get-Date) - $scenarioRan.Elapsed) { 'own' } else { 'other' } }
  @{ kind = $kind; front = "$(Say-Front $Win)$(if ($Win.Class -eq 'Shell_TrayWnd') { ', the taskbar' })" }
}
function Ground-Line($Began, $AtRed, [string]$After) {
  $said = @(if ($Began.kind -eq 'other') { "$($Began.front) had the keyboard when the scenario began, after $After" }; if ($AtRed.kind -eq 'other') { "$($AtRed.front) had it when the set-up failed" })
  if ($said) { "the ground was not the desktop: $($said -join ', and '). It may be that and not the build or the scenario" }
}
# A check whose name begins with "set-up" is about the scenario's own ground, never about something the kit does (that is Must, below). When one is red nothing after it says anything, so the scenario ends
# there, and the run is NOT A RESULT: neither green nor red, and it costs its owner no turn. The same goes for one that throws "NOT A RESULT: why", and for one that stops at an error of its own: only
# a check that was not so is red.
$notResult = ''
# For something the kit does and that everything after it needs: red when it is not so, and the scenario ends there. "set-up" is not for that, as the kit's fault would be no result then.
function Must([string]$Name, $Pass, $Value = '') { Check $Name $Pass $Value; if (-not $Pass) { throw "it ends here, as everything after it needs this: $Name" } }
# One result, and at how many seconds of the scenario it came. A scenario passes when all of its checks do. A failed one also says who had the keyboard, as keys that went to
# the wrong window look like a program that ignored them.
function Check([string]$Name, $Pass, $Value = '') {
  if ($rigAsks -and -not $notResult -and $Name -notmatch '^set-up\b' -and ($o = Over-All)) { Check $rigBare $false "$o at '$Name', which said $([bool]$Pass): $Value"; return }
  if (-not $Pass) { Keep-At-Red; try { $Value = "$Value (in front: $(Say-Front (Front))$(if ($script:keysSent) { ", and when the last keys were sent: $(Say-Front $script:keysTo)" })$(if ($script:clicked) { ", the last click: $script:clicked" }))" } catch { } }
  [void]$checks.Add([ordered]@{ name = $Name; pass = [bool]$Pass; value = $Value; at = $(if ($scenarioRan) { [math]::Round($scenarioRan.Elapsed.TotalSeconds, 1) }) }); [void]$checkedAt.Add((Get-Date)); "{0} {1}: {2}" -f $(if ($Pass) { 'PASS' } else { 'FAIL' }), $Name, $Value
  if (-not $Pass -and $Name -match '^set-up\b') { if (-not $script:notResult) { $script:notResult = "$($Name): $Value"; $script:rigAtRed = Ground (Front) }; throw "NOT A RESULT: $Name" }
}
# Windows' own that lies over the desktop: Start, its search or a notice that has the keyboard, or that covers the middle of the screen. What is looked at under one says nothing about ours, in red or in green: a menu
# was taken for closed with Start over it (port-keyboard-1226-032906), and the next scenario's keys went to a notice (cmds-restart-1225-225412). So a check that is made under one is a set-up that failed, in every
# scenario, but for one whose head says "# Start is part of it: <why>". A kit that opens Start by itself is not hidden by that: the same set-up failing in every run is red in the gate.
$rigBare = "set-up: no window of Windows' own lies over the desktop"; $rigAsks = $false
function Over-All {
  try { foreach ($w in @(Front) + @([Desk]::At([int]((Width) / 2), [int]((Height) / 2)))) { if ($w -and $w.Class -eq 'Windows.UI.Core.CoreWindow' -and ($p = (Get-Process -Id $w.Process -ErrorAction SilentlyContinue).ProcessName) -in 'SearchHost', 'StartMenuExperienceHost', 'ShellExperienceHost') { return "$p, $($w.W)x$($w.H) at $($w.X),$($w.Y)" } } } catch { }
}
# What Windows, or the scenario before this one, has left open goes as when somebody clicks beside it.
function Bare-Desktop {
  if (-not ($was = Over-All)) { return }; $w = [Diagnostics.Stopwatch]::StartNew()
  foreach ($n in 1..3) { Click ((Width) - 40) ([int]((Height) / 2)); if ((Until 3 { -not (Over-All) }) -ge 0) { $script:clicked = $null; Note 'taken off the desktop before it began' "$was, by $n clicks beside it, in $($w.ElapsedMilliseconds) ms"; return } }
  Check $rigBare $false "$(Over-All), after 3 clicks beside it"
}
# The logs of our programs as they are when a check goes red, each time anew. A session's scenario takes its folder away before the end, and three reds of session-look had nothing left that said why.
# Those that say when each did what, and what the shell itself says, which lies in the run folder of the same home.
function Keep-At-Red {
  try {
    $to = "$Out\at-red"; $null = New-Item -ItemType Directory -Force $to
    foreach ($d in ($logPlaces + "$env:XDG_STATE_HOME".Replace('/t/', 'C:\t\')) | Where-Object { $_ } | Select-Object -Unique) {
      Get-ChildItem "$d\winmakase\logs\*.log" -ErrorAction SilentlyContinue | ForEach-Object { Copy-Item -LiteralPath $_.FullName $to -Force }
      Get-ChildItem "$d\..\..\..\run\quickshell\by-id\*\log.log" -ErrorAction SilentlyContinue | ForEach-Object { Copy-Item -LiteralPath $_.FullName "$to\shell-says-$($_.Directory.Name).txt" -Force }
    }
  } catch { "the logs at this red were not kept: $_" | Out-Host }
}
# Something worth knowing that is neither pass nor fail. It ends up in result.json too.
function Note([string]$Name, $Value) { [void]$notes.Add([ordered]@{ name = $Name; value = $Value }); "NOTE ${Name}: $Value" }
# How many times slower than usual this machine is right now, going by how long it takes to start cmd.exe. At least 1.
function Slowness { $s = 1..5 | ForEach-Object { (Measure-Command { cmd.exe /c exit }).TotalMilliseconds } | Sort-Object; [math]::Max(1, [math]::Round($s[2] / 75, 1)) }
# One look at how fast this PC is, before and after everything that is timed; Limit takes one by itself. A limit that was missed while the PC was slower
# than at its best in this run, by more than the factor, is not comparable: neither green nor red. While the factor is 0 the looks are only written down.
$paces = New-Object Collections.ArrayList; $rigMissed = New-Object Collections.ArrayList; $paceFactor = 0
function Pace([string]$When) { $p = [Desk]::Pace(); [void]$paces.Add([ordered]@{ at = [math]::Round($scenarioRan.Elapsed.TotalSeconds, 2); when = $When; least = $p[0]; half = $p[1]; mean = $p[2]; load = [bool]$rigLoad }) }
# Milliseconds that something takes, with a look at the pace right before and right after it. For Limit, or for a list that goes to Limit.
function Timed([string]$Name, [scriptblock]$Do) { Pace "before $Name"; $w = [Diagnostics.Stopwatch]::StartNew(); $null = & $Do; $ms = [int]$w.ElapsedMilliseconds; Pace "after $Name"; $ms }
# Milliseconds from Until, or a list of them, against a limit. A list is judged by its best value: a busy machine makes
# some of them slow, a slow path makes all of them slow. The limit grows with how slow the machine is; result.json keeps both.
# For how long something may take, and for nothing else: what comes out (which window has the letter) is for Check, which no load ever softens.
# The rig's own machine on another PC is faster in some things and slower in others. -There is the limit for that one; without it a limit that is missed there
# says nothing yet, and one that is met is met. For a Sandbox on another PC there is no limit of its own at all.
$rigVm = $env:COMPUTERNAME -eq 'RIG'; $rigFar = [bool]$env:WINMAKASE_FAR
function Limit([string]$Name, $Ms, [int]$Max, [int]$There = 0) {
  if ($rigVm -and $There) { $Max = $There }; Pace "at the limit: $Name"; $at = $paces.Count - 1; $n = $checks.Count
  $s = @($Ms | ForEach-Object { if ($null -eq $_) { -1.0 } else { [double]$_ } } | Sort-Object); $m = if ($s.Count) { $s[0] } else { -1 }; # as numbers: as text "-1", which never came, is more than 0 and less than 100
  $slow = if ($rigLoad) { 2 } else { [math]::Max($slowAtStart, (Slowness)) } # twice under a load, see load.ps1
  if ($rigLoad) { [void]$stretched.Add("$Name x $slow") }
  # The best of a list says how fast the build can be. The longest one says whether anybody ever had to wait: on 24 December a menu took 9.3 s once of five, and the check was green.
  $long = $s.Count -gt 1 -and $m -ge 0 -and $m -le $Max * $slow -and $s[-1] -gt 3 * $Max * $slow
  Check $Name ($m -ge 0 -and $m -le $Max * $slow -and -not $long) "$(if ($long) { "once it took $($s[-1]) ms, over three times the limit. The best: " })$m ms, limit $Max$(if ($slow -gt 1) { " x $slow for a $(if ($rigLoad) { 'loaded run' } else { 'busy machine' })" })$(if ($s.Count -gt 1) { ", all: $($Ms -join ' ')" })"
  if (($rigFar -or ($rigVm -and -not $There)) -and $m -ge 0 -and -not $checks[$n].pass) { $c = $checks[$n]; $c.pass = $null; $c.value = "$($c.value). This limit was set in the Sandbox on the first PC, and none is set for $(if ($rigFar) { "the Sandbox on $env:WINMAKASE_FAR" } else { 'this machine (Limit ... -There)' })"; "NOT COMPARABLE $($c.name): $($c.value)"; return }
  if ($m -ge 0 -and -not $checks[$n].pass) { [void]$rigMissed.Add(@{ check = $n; from = [math]::Max(0, $at - 1); to = $at; load = [bool]$rigLoad }) }
}
# At the end, as the best look may come last. What never came (-1) stays red, and so does every other check.
function Judge-Missed {
  if (-not $paceFactor) { return }
  foreach ($x in $rigMissed) {
    $best = ($paces | Where-Object { $_.load -eq $x.load } | ForEach-Object { $_.least } | Measure-Object -Minimum).Minimum; $then = ($paces[$x.from..$x.to] | ForEach-Object { $_.least } | Measure-Object -Maximum).Maximum; $c = $checks[$x.check]
    if ($then -gt $paceFactor * $best) { $c.pass = $null; $c.value = "$($c.value). The same arithmetic took $then ms around it and $best ms at its best in this run"; "NOT COMPARABLE $($c.name): $($c.value)" }
  }
}
# When the screen changed from outside, what was judged across it says little about a build: from the change until 10 s after it, and as long as the size is another
# one than at the start. A red check of that stretch becomes neither green nor red. A green one stays green, and a later red one stays red.
$checkedAt = New-Object Collections.ArrayList; $screenThen = [Desk]::Size(); $screenSince = Get-Date
function Judge-Screen {
  $all = @([Desk]::Changes()); $theirs = @($all | Where-Object { -not $_.Own }); $now = [Desk]::Size(); $stretches = @()
  for ($i = 0; $i -lt $theirs.Count; $i++) {
    $c = $theirs[$i]; $next = if ($i + 1 -lt $theirs.Count) { $theirs[$i + 1].At }; $till = if ($c.Size -eq $screenThen) { $c.At } elseif ($next) { $next } else { Get-Date }; $stretches += @{ from = $c.At; till = $till.AddSeconds(10) }
    Note "the screen changed at $($c.At.ToString('HH:mm:ss'))" "not comparable: it is $($c.Size) now and was $(if ($i) { $theirs[$i - 1].Size } else { $screenThen }). It follows the PC's own screen, and no scenario did that"
  }
  $script:screens = [ordered]@{ start = $screenThen; end = $now; changes = @($all | ForEach-Object { [ordered]@{ at = $_.At.ToString('HH:mm:ss.fff'); size = $_.Size; own = $_.Own } }) }
  Note 'screen' "$screenThen at the start, $now at the end, changed $($theirs.Count) times from outside$(if ($all.Count -gt $theirs.Count) { " and $($all.Count - $theirs.Count) times by this scenario" })"
  for ($i = 0; $i -lt $checkedAt.Count; $i++) {
    $c = $checks[$i]; if ($false -ne $c.pass) { continue }; $from = if ($i) { $checkedAt[$i - 1] } else { $screenSince }; $to = $checkedAt[$i]
    $hit = @($stretches | Where-Object { $_.from -le $to -and $_.till -ge $from })[0]; if ($hit) { $c.pass = $null; $c.value = "$($c.value). The screen changed from outside at $($hit.from.ToString('HH:mm:ss'))"; "NOT COMPARABLE $($c.name): $($c.value)" }
  }
}
# Waits for a condition. Milliseconds it took, or -1.
# What it asks is run inside it and sees its variables before the caller's, so those have names that no scenario uses: a $w here hid the caller's own three times (monitors-away-1227-063428).
function Until([double]$Seconds, [scriptblock]$Ok) { $untilClock = [Diagnostics.Stopwatch]::StartNew(); while ($untilClock.Elapsed.TotalSeconds -lt $Seconds) { if (& $Ok) { return [int]$untilClock.ElapsedMilliseconds }; Start-Sleep -Milliseconds 10 }; -1 }
# What something is once it has stayed the same for so many ms, or what it was last when the time is over. $rested says which it was.
function At-Rest([scriptblock]$Thing, [int]$For = 400, [double]$Within = 10) {
  $restSeen = @{ last = "$(& $Thing)"; since = [Diagnostics.Stopwatch]::StartNew() }
  $script:rested = (Until $Within { $restNow = "$(& $Thing)"; if ($restNow -ne $restSeen.last) { $restSeen.last = $restNow; $restSeen.since.Restart() }; $restSeen.since.ElapsedMilliseconds -ge $For }) -ge 0; $restSeen.last
}
# Does something and waits for the line that a program of ours writes when it is so: milliseconds, or -1 when it never came. For every wait on the shell or the stand-in, as a sleep
# is too short on a busy PC and too long on every other. The shell says: $shellOpened (below), "shell memory why=hidden" (it is away again),
# "shell first-frame", "shell appbar space=there", "shell load step=settled"; the stand-in: "hypr noren-settled" and whatever hypr-*.log has.
#   if ((Once { Shortcut 'omarchy:menu.root' } $shellOpened) -lt 0) { ... }
# -In says which file, by a path, also with a *, when it is another one than those or two of them could have the same words.
# Several words mean any of them. $shellOpened is what the shell says when a menu, the launcher or a panel is up: another line the first time, when its window is made, than later. It says both of every
# window it has, so only one that wants the keyboard counts: right after a first start another one's first picture was taken for the menu's, which the shell had refused (menu-early-1226-034359).
$shellOpened = 'shell open id=', 'shell first-frame '
# No events can mean nothing happened only if the producer actually logged this start.
function Require-Timing([string]$Piece, [string]$State, [int]$ProcessId = 0) {
  $pattern = " $Piece start version=" + $(if ($ProcessId) { ".* pid=$ProcessId\b" })
  foreach ($f in Get-ChildItem "$State\winmakase\logs\$Piece-*.log" -ErrorAction SilentlyContinue) {
    if (Select-String -LiteralPath $f.FullName -Pattern $pattern -Quiet) { return }
  }
  Must "$Piece timings are available" $false "timing log off or missing for $Piece. Set profile = true in session.toml and restart, or WINMAKASE_PROFILE=1 for a direct launch." | Out-Host
}
function Once([scriptblock]$Do, [string[]]$Says, [double]$Seconds = 10, [string]$In) {
  $files = { if ($In) { return @(Get-Item $In -ErrorAction SilentlyContinue) }; @(($logPlaces + "$env:XDG_STATE_HOME".Replace('/t/', 'C:\t\')) | Where-Object { $_ } | Select-Object -Unique | ForEach-Object { Get-ChildItem "$_\winmakase\logs\*.log" -ErrorAction SilentlyContinue }) }
  $from = @{}; foreach ($f in & $files) { $r = New-Object IO.FileStream $f.FullName, 'Open', 'Read', 'ReadWrite, Delete'; try { $from[$f.FullName] = $r.Length } finally { $r.Dispose() } }
  if (-not $In -and $Says[0] -like 'shell *' -and $data -and (Get-Command Shell-Id -ErrorAction SilentlyContinue)) {
    Require-Timing shell "$data\home\.local\state" (Shell-Id)
  }
  & $Do | Out-Null; $keys = "$Says" -eq "$shellOpened"
  Until $Seconds { foreach ($f in & $files) { $r = New-Object IO.StreamReader (New-Object IO.FileStream $f.FullName, 'Open', 'Read', 'ReadWrite, Delete'); try { $null = $r.BaseStream.Seek([long]$from[$f.FullName], 'Begin'); $new = $r.ReadToEnd() } finally { $r.Dispose() }
    if ($keys) { foreach ($l in $new -split "`n") { if ($l -match ' shell (?:open|first-frame) .*?\bid=(0x[0-9a-f]+)' -and [Desk]::WantsKeys([Convert]::ToInt64($Matches[1], 16))) { return $true } } } else { foreach ($s in $Says) { if ($new.Contains($s)) { return $true } } } }; $false }
}
# A wait that is meant as one: how long a hand rests, how long something has to stay as it is. Never for "it will be done by then".
function Pause([int]$Milliseconds, [string]$Why) { if (-not $Why) { throw 'say why it waits, or wait for the thing itself: Until, Once' }; Start-Sleep -Milliseconds $Milliseconds }
# ---- Judges that make no fault of their own ----
# What a window has in its text box, after it has read all it was sent. For every check on letters: asked for at once, some that were on their way counted as lost.
function Typed-In([long]$Window, [double]$Seconds = 5) { $t = [Desk]::TextAfterAll($Window, [int]($Seconds * 1000)); if ($null -eq $t) { throw "NOT A RESULT: window $Window had not read its keys after $Seconds s" }; $t }
# What a file says that another program puts in place again and again, as the shell does with shell.json, live.json and history.json. It is opened only when it has changed:
# while somebody has it open, even only to read, Windows lets nobody put a new one there, and a scenario that looks all the time stops what it wants to see.
# "Until 5 { (Still $file) -match 'x' }" is right, "Until 5 { [IO.File]::ReadAllText($file) -match 'x' }" is not. Empty while there is no file. Not for a log that stays
# open: its size in the folder is an old one.
$stillSeen = @{}
function Still([string]$Path) {
  $i = try { @((New-Object IO.DirectoryInfo (Split-Path $Path)).GetFiles((Split-Path $Path -Leaf)))[0] } catch { }; if (-not $i) { return '' }; $s = "$($i.Length) $($i.LastWriteTimeUtc.Ticks)"
  if ("$($stillSeen[$Path].stamp)" -ne $s) { try { $r = New-Object IO.StreamReader (New-Object IO.FileStream $Path, 'Open', 'Read', 'ReadWrite, Delete'); try { $stillSeen[$Path] = @{ stamp = $s; text = $r.ReadToEnd() } } finally { $r.Dispose() } } catch [IO.IOException] { } }
  "$($stillSeen[$Path].text)"
}
# When the shell stood still, by its own log. It hears nobody then, and a click that waited longer than 2 seconds it drops on purpose: a red after a click has its reason here.
$logPlaces = @('C:\t\home\.local\state') # and where XDG_STATE_HOME says, which a scenario may have put elsewhere
function Shell-Waits {
  $bar = $script:barLogged = $false # $barLogged: its log says that there was a bar, so an empty answer means that it never waited
  foreach ($f in @(($logPlaces + "$env:XDG_STATE_HOME".Replace('/t/', 'C:\t\')) | Where-Object { $_ } | Select-Object -Unique | ForEach-Object { Get-ChildItem "$_\winmakase\logs\shell-*.log" -ErrorAction SilentlyContinue } | Sort-Object CreationTime)) {
    foreach ($l in Select-String -LiteralPath $f.FullName -Pattern 'T([\d:.]+) \d+ shell (start |first-frame |stall ms=(\d+) work-ms=(\d+)|odd what=click-too-old ms=(\d+))') {
      $g = $l.Matches[0].Groups; if ($g[2].Value -eq 'start ') { $bar = $false } elseif ($g[2].Value -eq 'first-frame ') { $bar = $script:barLogged = $true }
      elseif ($g[5].Success) { [pscustomobject]@{ until = $g[1].Value; ms = [int]$g[5].Value; work = 0; bar = $bar; click = $true } } else { [pscustomobject]@{ until = $g[1].Value; ms = [int]$g[3].Value; work = [int]$g[4].Value; bar = $bar; click = $false } }
    }
  }
}
# Whether the bar was ever deaf, by the shell's own log and not by a click that may land beside it: once it is there, the shell must not stand still for 2 seconds, 4 in a loaded run.
# 2 seconds is the shell's own bound, from there it drops a click.
function Check-Never-Deaf {
  $most = if ($rigLoad) { 4000 } else { 2000 }; $all = @(Shell-Waits); $waits = @($all | Where-Object { $_.bar -and -not $_.click } | Sort-Object ms -Descending); $clicks = @($all | Where-Object click).Count
  Check 'once the bar is there it is never deaf' ($barLogged -and [int]$waits[0].ms -lt $most -and -not $clicks) $(if (-not $barLogged) { 'shell timing log off or missing the first frame, expected WINMAKASE_PROFILE=1' } elseif (-not $waits) { 'it never stood still long enough for its log' } else { "the shell stood still for $($waits[0].ms) ms at the longest, until $($waits[0].until), $($waits[0].work) of them work; the bound is $most. Clicks it dropped as too old: $clicks" })
}
# What a scenario leaves behind for the one after it in the same machine: one line for each thing, before it and after it, and what is new or gone is named as its own. On 25 December a shortcut of
# cmds-restart made click red, and a home of session-update-real's install-fresh. It looks and puts nothing back.
function Rig-State {
  $me = (Get-Process -Id $PID).SessionId; Get-Process | Where-Object { $_.SessionId -eq $me -and $_.Id -ne $PID } | ForEach-Object { [Desk]::PathOf($_.Id) } | Where-Object { $_ -and $_ -notmatch '^C:\\(Windows|Program Files|ProgramData\\Microsoft)\\' } | ForEach-Object { "program $_" }
  $of = [Environment]; $all = [IO.SearchOption]::AllDirectories
  foreach ($d in 'Programs', 'CommonPrograms') { try { [IO.Directory]::GetFiles($of::GetFolderPath($d), '*', $all) | ForEach-Object { "shortcut $_" } } catch { } }
  foreach ($d in 'DesktopDirectory', 'CommonDesktopDirectory') { try { [IO.Directory]::GetFileSystemEntries($of::GetFolderPath($d)) | ForEach-Object { "shortcut $_" } } catch { } } # and not what lies in a folder there: in a Sandbox one is the kit itself, 9,900 files, 3 s for each look
  foreach ($d in 'C:\', 'C:\Users', $env:LOCALAPPDATA, $env:APPDATA, "$env:LOCALAPPDATA\Programs", $env:ProgramFiles) { try { [IO.Directory]::GetFileSystemEntries($d) | Where-Object { $_ -notlike 'C:\kit*' <# the rig's own #> } | ForEach-Object { "file $_" } } catch { } }
  foreach ($k in 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run', 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Run', 'HKCU:\Environment', 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize', 'HKCU:\Control Panel\Desktop') { $i = Get-Item $k -ErrorAction SilentlyContinue; if ($i) { $i.GetValueNames() | ForEach-Object { $v = $i.GetValue($_); "setting $k $_ (as $("$v".GetHashCode()))" <# never what it is #> } } }
  try { $s = New-Object -ComObject Schedule.Service; $s.Connect(); $s.GetFolder('\').GetTasks(1) | ForEach-Object { "task $($_.Name)" } } catch { "tasks: could not be asked, $_" }
  try { "clipboard $(if (@([Windows.Forms.Clipboard]::GetDataObject().GetFormats()).Count) { 'has something' } else { 'empty' })" } catch { }
}
function Rig-Left($Was, $Now) { $a = [Collections.Generic.HashSet[string]][string[]]@($Was); $b = [Collections.Generic.HashSet[string]][string[]]@($Now); @($Now | Where-Object { -not $a.Contains($_) } | Select-Object -Unique | ForEach-Object { "new: $_" }) + @($Was | Where-Object { -not $b.Contains($_) } | Select-Object -Unique | ForEach-Object { "gone: $_" }) }
# The windows that are there now and were not when the scenario began, and which of them has the keyboard: port-private's Windows notification had it for five scenarios after it. The program and the class, never the title.
function Rig-Windows($Was) { $front = [long][Desk]::GetForegroundWindow(); foreach ($w in [Desk]::Visible()) { if ($Was[$w.Handle] -or $w.W -le 1 -or $w.H -le 1 -or [Behind]::Cloaked($w.Handle)) { continue }; "new: window $(Say-Front $w)$(if ($w.Handle -eq $front) { ', AND IT HAS THE KEYBOARD' })" } }
# Writes the results and ends the run. With a reason, the host throws this Sandbox away and starts over in a new one.
function Finish([string]$StartOver = '') {
  Stop-All; if (Get-Command Monitors-Gone -ErrorAction SilentlyContinue) { Monitors-Gone }; if ($rigWas) { $w = [Diagnostics.Stopwatch]::StartNew(); $l = try { @(Rig-Left $rigWas.files @(Rig-State)) + @(& $rigWas.behind $rigWas.desk (& $rigWas.look)) + @(Rig-Windows $rigWas.desk.Windows) } catch { "the look itself failed: $_" }; Note 'left behind' "$(if ($l) { "$($l.Count): $($l -join '; ')" } else { 'nothing' }) (looked for $($w.ElapsedMilliseconds) ms)" }
  # The pretend Hyprland writes hypr.txt itself.
  if ((Test-Path C:\t\run\hypr\rig\hyprland.log) -and -not (Test-Path "$Out\hypr.txt")) { Copy-Item C:\t\run\hypr\rig\hyprland.log "$Out\hypr.txt" }
  # The profile logs of the shell, the stand-in and the commands, which say when each did what on one clock. A scenario may have put its state elsewhere.
  foreach ($d in ($logPlaces + "$env:XDG_STATE_HOME".Replace('/t/', 'C:\t\')) | Where-Object { $_ } | Select-Object -Unique) { foreach ($f in @(Get-ChildItem "$d\winmakase\logs\*.log" -ErrorAction SilentlyContinue)) { if (-not (Test-Path "$Out\$($f.Name)")) { try { Copy-Item $f.FullName $Out -ErrorAction Stop } catch { "the log $($f.Name) could not be copied: $_" } } } }
  $said = @(Shell-Waits | Where-Object { $_.ms -ge 2000 } | ForEach-Object { if ($_.click) { "a click dropped at $($_.until), it came $($_.ms) ms late" } else { "$($_.ms) ms until $($_.until), $($_.work) of them work$(if (-not $_.bar) { ', before there was a bar' })" } })
  if ($said) { Note 'the shell stood still for 2 seconds or more' ($said -join '; ') }
  [IO.File]::WriteAllText("$Out\checks.json", (ConvertTo-Json @{ checks = @($checks); notes = @($notes); paces = @($paces); screen = $screens; startOver = $StartOver; notResult = "$notResult"; ground = $ground } -Depth 4))
  if ($StartOver) { "starting over: $StartOver" }
  Stop-Transcript | Out-Null
  [IO.File]::WriteAllText("$Out\done.txt", '1')
  exit
}
# Restarts Windows and runs the same scenario again from its first line, with $Part 2 and with what is given here as $Kept. Checks and notes go on. What was installed or written down
# is still there, no program is, but those that start by themselves. Every program is asked to end, as when somebody restarts by hand: one that doesn't let Windows go makes a red. $signIn is when somebody was signed in again, by Windows itself. Only with -Place vm: a Sandbox is gone then.
#   if ($Part -eq 1) { ...; Restart-Windows @{ bar = $bar } }
#   Check 'the bar is where it was' ((Bar-Place) -eq $Kept.bar) ...
# With -As and -Password Windows signs in somebody else then, an ordinary user whom the scenario made, and part 2 runs in that user's own session without an administrator's rights:
#   if ($Part -eq 1) { New-LocalUser ...; Restart-Windows @{ } -As $name -Password $word }
function Next-Signs-In([string]$Name, [string]$Word, [switch]$Administrator) {
  if (-not (Get-LocalUser $Name -ErrorAction SilentlyContinue)) { throw "NOT A RESULT: there is no account $Name to sign in" }; $who = "$env:COMPUTERNAME\$Name"
  $is = "$((Get-LocalUser $Name).SID)" -in @(Get-LocalGroupMember -SID S-1-5-32-544 | ForEach-Object { "$($_.SID)" }); if ($is -ne $Administrator) { throw "NOT A RESULT: $Name is $(if (-not $is) { 'not ' })an administrator" }
  # What the rig itself needs there: orders come through C:\box, results go to its own folder.
  foreach ($d in 'C:\box', 'C:\t', "$desktop\out") { icacls.exe $d /grant "$($who):(OI)(CI)M" /T /C /Q | Out-Null }; foreach ($d in "$desktop\kit", 'C:\git') { icacls.exe $d /grant "$($who):(OI)(CI)RX" /T /C /Q | Out-Null }
  $do = New-ScheduledTaskAction -Execute powershell.exe -Argument '-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File C:\box\waiter.ps1'
  Register-ScheduledTask "rig waiter $Name" -Action $do -Trigger (New-ScheduledTaskTrigger -AtLogOn -User $who) -Principal (New-ScheduledTaskPrincipal -UserId $who -LogonType Interactive -RunLevel $(if ($Administrator) { 'Highest' } else { 'Limited' })) -Settings (New-ScheduledTaskSettingsSet -ExecutionTimeLimit 0 -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries) -Force -ErrorAction Stop | Out-Null
  # No film and no questions before the first desktop of a new account.
  $k = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\OOBE'; New-Item $k -Force | Out-Null; Set-ItemProperty $k DisablePrivacyExperience 1 -Type DWord; Set-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System' EnableFirstLogonAnimation 0 -Type DWord
  $k = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon'; 'AutoLogonCount', 'AutoLogonSID' | ForEach-Object { Remove-ItemProperty $k $_ -ErrorAction SilentlyContinue }
  foreach ($v in @('AutoAdminLogon', '1'), @('DefaultDomainName', $env:COMPUTERNAME), @('DefaultUserName', $Name), @('DefaultPassword', $Word)) { Set-ItemProperty $k $v[0] $v[1] -ErrorAction Stop }
  "Windows signs in $Name next, who is $(if ($Administrator) { 'an administrator, with fewer rights until he asks for more' } else { 'no administrator' })"
}
function Restart-Windows([hashtable]$Keep = @{}, [string]$As, [string]$Password) {
  if ($rigPerson -and -not $rigHandsOver) { throw 'NOT A RESULT: with -Person Windows was restarted already, and a run does that once' }; if ($env:COMPUTERNAME -ne 'RIG') { throw 'NOT A RESULT: only the Hyper-V machine can restart Windows and go on, with -Place vm' }; if ($rigPart -ne 1) { throw 'NOT A RESULT: a scenario restarts Windows once' }
  if ($As) { Next-Signs-In $As $Password }
  Judge-Missed; Judge-Screen; [IO.File]::WriteAllText("$Out\part.json", (ConvertTo-Json @{ checks = @($checks); notes = @($notes); kept = $Keep } -Depth 5)); 'restarting Windows'
  if ($rigSees) { [Started]::Keep('C:\kit-ran.tsv') }; try { Read-Opens } catch { "who opened whom before the restart is not known: $_" }; Stop-Transcript | Out-Null; [IO.File]::WriteAllText("$Out\restart.txt", '1'); [Environment]::Exit(0) # "exit" ends only the scenario's own file, and the rig would go on to a verdict
}
# Without a display nothing can be typed, clicked or photographed, and whatever a scenario then finds says nothing about the shell.
function Need-Display { $d = [Desk]::InputDesktop(); if ($d -ne 'Default') { $script:lostDisplay = "the Sandbox lost its display (input desktop: $d)"; throw $lostDisplay } }
function Shot([string]$Name) { Need-Display; $s = [Desk]::Screen()[0]; $i = New-Object Drawing.Bitmap ($s.R - $s.L), ($s.B - $s.T); $g = [Drawing.Graphics]::FromImage($i); try { $g.CopyFromScreen($s.L, $s.T, 0, 0, $i.Size); $i.Save("$Out\$Name.png") } catch { "no shot of $($Name): $_" } finally { $g.Dispose(); $i.Dispose() } }
# What a keyboard sends for this text, in SendKeys' way of writing it. Until 25 December SendKeys itself did it. That gives no scan codes, so programs that go by them saw something no
# keyboard sends: a shell surface closed with it and stayed open with real keys (cmds-plugins-use-expose-corner).
function Keys([string]$Keys) { Need-Display; $script:keysSent = $true; $script:keysTo = Front; [Desk]::Type($Keys) }
Set-Alias Real-Keys Keys
# Keys by their codes, with their place on the keyboard: Chord 0x5B, 0x31 is the Windows key and 1. The rig's is the only sender: Keys for text, Chord, Click, and [Desk]::Hold and LetGo for what stays down.
function Chord([int[]]$Codes) { Need-Display; $script:keysSent = $true; $script:keysTo = Front; [Desk]::Chord($Codes) }
function Click([int]$X, [int]$Y) { Need-Display; [Desk]::SetCursorPos($X, $Y) | Out-Null; Pause 400 'a hand rests before it clicks'; $script:clicked = "$((Get-Date).ToString('HH:mm:ss.fff')) at $X,$Y on $(Say-Front ([Desk]::At($X, $Y)))"; [Desk]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [Desk]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero) }
# Puts a plain picture behind everything. Setting a theme brings one in the menu's own colour, and then Dark sees menus
# that aren't there: call this after it. Before the shell starts it is there from the beginning.
function Plain-Wallpaper([string]$Colour = 'SteelBlue') {
  $i = New-Object Drawing.Bitmap 640, 360; $g = [Drawing.Graphics]::FromImage($i); $g.Clear([Drawing.Color]::FromName($Colour)); $g.Dispose()
  New-Item -ItemType Directory -Force C:\t\run\pictures | Out-Null; $file = "$Colour-$([guid]::NewGuid().ToString('N').Substring(0, 6)).png"; $i.Save("C:\t\run\pictures\$file", [Drawing.Imaging.ImageFormat]::Png); $i.Dispose()
  if ((Shell-Alive) -and (Test-Path C:\t\cmds\omarchy-theme-bg-set.exe)) { & C:\t\cmds\omarchy-theme-bg-set.exe "/t/run/pictures/$file" | Out-Null } else { Remove-Item "$state\background" -Force -ErrorAction SilentlyContinue; Copy-Item "C:\t\run\pictures\$file" "$state\background" } # a theme leaves a link there, which can't be written over
}
# Is the pixel the background of the theme's menus and cards (tokyo-night)?
function Dark([int]$X, [int]$Y) { $p = [Desk]::Pixel($X, $Y); [math]::Abs($p[0] - 26) -le 3 -and [math]::Abs($p[1] - 27) -le 3 -and [math]::Abs($p[2] - 38) -le 4 }
# Runs something and waits for the pixel to turn dark. Milliseconds, or -1 if it never did or already was.
function Appears([int]$X, [int]$Y, [double]$Seconds, [scriptblock]$Do) { if (Dark $X $Y) { "($X,$Y) is dark before anything opened" | Out-Host; return -1 }; $w = [Diagnostics.Stopwatch]::StartNew(); & $Do | Out-Null; if ((Until $Seconds { Dark $X $Y }) -lt 0) { -1 } else { [int]$w.ElapsedMilliseconds } }
# Has Hyprland press one of the shell's global shortcuts (contract C2), as a key bound to it would.
function Load-Frames { if (-not ('Frames' -as [type])) { Types ([IO.File]::ReadAllText('C:\kit\rig\Frames.cs')) System.Core; "frames from $([Frames]::Open())" | Out-Host } }
function Shortcut([string]$Name) { Load-Frames; [Frames]::Fire($hyprPipe, "dispatch hl.dsp.global(`"$Name`")") }
# Runs something and times what it puts at a point: when Windows showed it and when it was read back. The point must not have
# the menu's colour before, and must still have it half a second later. The sum before it says how busy the PC is.
$timed = @{}
function Time-Pixels([string]$What, [int]$X, [int]$Y, [scriptblock]$Do) {
  Load-Frames; $sum = [Frames]::Sum(); if (Dark $X $Y) { $t = -1, -1 } else { & $Do | Out-Null; $t = [Frames]::Wait($X, $Y, 10); Start-Sleep -Milliseconds 500; if (-not (Dark $X $Y)) { $t = -2, -2 } }
  if (-not $timed[$What]) { $timed[$What] = @() }; $timed[$What] += , @($t + $sum)
}
# Judges them in frames, as a picture can only come with one: every 31 ms in the Sandbox, every 7 on lane3's screen. Other work
# on the PC adds frames, so only those count that came while the sum before them was quick: it takes 12 ms here when all is quiet. With fewer than three of those
# the best one counts: a slow path makes all of them slow, a busy PC only some.
# The limits were set with the Sandbox's frames of 31 ms. A machine whose frames are shorter needs more of them for the same work, so there the time counts that
# the limit gave in the Sandbox.
function Report([string]$What, [int]$Frames) {
  $f = [Frames]::Length(); $all = @($timed[$What]); if (-not $all[0]) { Check "$What, within $Frames frames" $false 'nothing was timed'; return }; $sum = [math]::Min(12, @($timed.Values | ForEach-Object { $_ } | ForEach-Object { $_[2] } | Sort-Object)[0])
  $say = @(foreach ($t in $all) { if ($t[0] -lt 0) { 'not seen' } else { "$([int][math]::Round($t[0] / $f))$(if ($t[2] -gt 1.4 * $sum) { ' (busy)' })" } }); $seen = @($all | Where-Object { $_[0] -ge 0 })
  $calm = @($seen | Where-Object { $_[2] -le 1.4 * $sum }); $few = $calm.Count -lt 3; $n = @($(if ($few) { $seen } else { $calm }) | ForEach-Object { [int][math]::Round($_[0] / $f) } | Sort-Object); $is = if ($few) { $n[0] } else { $n[[int][math]::Floor($n.Count / 2)] }
  $ms = @($(if ($few) { $seen } else { $calm }) | ForEach-Object { $_[0] } | Sort-Object); $ms = if ($few) { $ms[0] } else { $ms[[int][math]::Floor($ms.Count / 2)] }; $short = $f -lt 25; $may = [int](31.25 * $Frames); $at = $checks.Count
  Check "$What, within $Frames frames" ($all.Count -and $seen.Count -eq $all.Count -and $(if ($short) { $null -ne $ms -and $ms -le $may } else { $is -le $Frames })) "$is frames of $f ms, $(if ($short) { "$ms ms, limit $may as in the Sandbox, " })$(if ($few) { "the best of $($seen.Count), as the PC was busy" } else { "the middle of $($calm.Count) while the PC was quiet" }). All: $($say -join ', '). In ms: $(($all | ForEach-Object { $_[0] }) -join ' ')"
  if ($rigFar -and $all.Count -and $seen.Count -eq $all.Count -and -not $checks[$at].pass) { $c = $checks[$at]; $c.pass = $null; $c.value = "$($c.value). This limit was set in the Sandbox on the first PC"; "NOT COMPARABLE $($c.name)" }
}
# Windows' own sounds: its "you can't do that" comes out of the host's speakers, so they are off in every scenario. The audio service runs
# as always, and what a program plays itself is still heard. A scenario that needs them calls Windows-Sounds 'on'; the next one starts without.
function Windows-Sounds([ValidateSet('on', 'off')][string]$Which) {
  if (-not (Test-Path C:\kit\kit.json)) { throw 'this is neither the Sandbox nor a machine of the rig' }
  foreach ($k in @(Get-ChildItem HKCU:\AppEvents\Schemes\Apps -Recurse -ErrorAction SilentlyContinue | Where-Object { $_.PSChildName -eq '.Current' })) {
    $usual = if ($Which -eq 'on') { [string](Get-ItemProperty -LiteralPath ($k.PSPath -replace '\.Current$', '.Default') -ErrorAction SilentlyContinue).'(default)' } else { '' }
    Set-ItemProperty -LiteralPath $k.PSPath -Name '(default)' -Value $usual
  }
  Set-ItemProperty HKCU:\AppEvents\Schemes -Name '(default)' -Value $(if ($Which -eq 'on') { '.Default' } else { '.None' }); Set-ItemProperty 'HKCU:\Control Panel\Sound' -Name Beep -Value $(if ($Which -eq 'on') { 'yes' } else { 'no' })
  [Desk]::SystemParametersInfoW(2, [uint32]($Which -eq 'on'), [IntPtr]::Zero, 0) | Out-Null # SPI_SETBEEP
}
function Width { $s = [Desk]::Screen()[0]; $s.R - $s.L }
function Height { $s = [Desk]::Screen()[0]; $s.B - $s.T }
# Height of the strip reserved at the top of the screen.
function Strip { $s = [Desk]::Screen(); $s[1].T - $s[0].T }
# Waits until the strip has been there for 3 seconds without a break, and says how often it went away first. -1 if never.
function Steady-Strip([double]$Seconds = 40) {
  $w = [Diagnostics.Stopwatch]::StartNew(); $since = -1.0; $lost = 0
  while ($w.Elapsed.TotalSeconds -lt $Seconds) {
    if ((Strip) -gt 0) { if ($since -lt 0) { $since = $w.Elapsed.TotalSeconds } elseif ($w.Elapsed.TotalSeconds - $since -ge 3) { return $lost } }
    elseif ($since -ge 0) { $since = -1.0; $lost++ }
    Start-Sleep -Milliseconds 10
  }
  -1
}
# Calls a function in the shell: Ipc notifications notify Title Body normal. Quotes inside JSON need a backslash, and no spaces.
function Ipc { & C:\t\qs\bin\qs.exe --no-color ipc -n -p /t/omarchy/shell call -- @args 2>&1 | Out-String }
# The libraries that a program asks for when it starts, as its file lists them.
function Asks-For([string]$Program) {
  $b = [IO.File]::ReadAllBytes($Program); $pe = [BitConverter]::ToInt32($b, 60); $parts = [BitConverter]::ToUInt16($b, $pe + 6); $first = $pe + 24 + [BitConverter]::ToUInt16($b, $pe + 20)
  $at = { param($r) for ($i = $first; $i -lt $first + 40 * $parts; $i += 40) { $v = [BitConverter]::ToUInt32($b, $i + 12); if ($r -ge $v -and $r -lt $v + [BitConverter]::ToUInt32($b, $i + 16)) { return [int]($r - $v + [BitConverter]::ToUInt32($b, $i + 20)) } } }
  $p = & $at ([BitConverter]::ToUInt32($b, $pe + 144)); while ($n = [BitConverter]::ToUInt32($b, $p + 12)) { $o = & $at $n; [Text.Encoding]::ASCII.GetString($b, $o, [Array]::IndexOf($b, [byte]0, $o) - $o).ToLower(); $p += 20 }
}
# Lets these programs see the monitors in $Monitors instead of the one there is (guest/screens.rs): the library goes beside each,
# under a name that it asks for. Start them afterwards, and Check-Screens before anything is judged by them.
function Put-Screens([string[]]$Programs, [string[]]$Monitors) {
  New-Item -ItemType Directory -Force C:\screens | Out-Null; if ($Monitors) { [IO.File]::WriteAllLines('C:\screens\screens.txt', $Monitors) }
  foreach ($p in $Programs) {
    $asks = @(Asks-For $p); $to = Split-Path $p; $its = 'C:\t\qs\bin\vcruntime_real.dll', 'C:\t\qs\bin\vcruntime140.dll' | Where-Object { Test-Path $_ } | Select-Object -First 1
    if ($asks -contains 'vcruntime140.dll') { if ($its -ne "$to\vcruntime_real.dll") { Copy-Item $its "$to\vcruntime_real.dll" -Force }; Copy-Item C:\kit\rig\screens\vcruntime140.dll $to -Force }
    elseif ($asks -contains 'wtsapi32.dll') { Copy-Item C:\Windows\System32\wtsapi32.dll "$to\wtsapi_real.dll" -Force; Copy-Item C:\kit\rig\screens\wtsapi32.dll $to -Force }
    else { throw "$p can't be shown pretend monitors: it asks for neither vcruntime140.dll nor wtsapi32.dll" }
  }
}
# How many monitors each program that runs says it has. A pretence that didn't take would test the wrong thing and could pass.
$ownCount = [ordered]@{
  'the stand-in' = { if (Get-Process winmakase-hypr -ErrorAction SilentlyContinue) { @(Hyprctl monitors | ForEach-Object { $_ }).Count } }
  'the shell' = { if (Get-Process quickshell -ErrorAction SilentlyContinue) { Shell-Counts C:\t\qs\bin\quickshell.exe } }
}
# Asked of the shell's own program, with a config that opens no window and in a folder of its own.
function Shell-Counts([string]$Program) {
  [IO.File]::WriteAllText('C:\screens\count.qml', "import QtQuick; import Quickshell`nShellRoot { Component.onCompleted: console.log('SCREENS|' + Quickshell.screens.length + '|'); Timer { interval: 100; running: true; onTriggered: Qt.quit() } }"); New-Item -ItemType Directory -Force C:\screens\run | Out-Null
  $keep = @{}; foreach ($n in 'HOME', 'XDG_RUNTIME_DIR', 'XDG_STATE_HOME', 'XDG_CONFIG_HOME', 'HYPRLAND_INSTANCE_SIGNATURE') { $keep[$n] = [Environment]::GetEnvironmentVariable($n); [Environment]::SetEnvironmentVariable($n, $(if ($n -notlike 'HYPR*') { 'C:/screens/run' })) }
  try { $said = & $Program --no-color -n -p C:/screens/count.qml 2>&1 | Out-String } finally { foreach ($n in $keep.Keys) { [Environment]::SetEnvironmentVariable($n, $keep[$n]) } }
  if ($said -match 'SCREENS\|(\d+)\|') { [int]$Matches[1] } else { throw "it said $($said.Trim())" }
}
function Check-Screens([int]$Want, [string]$When, $Counts = $ownCount) {
  $say = @(foreach ($k in $Counts.Keys) { $n = try { & $Counts[$k] } catch { "no answer: $_" }; if ($null -ne $n) { [pscustomobject]@{ who = $k; n = $n } } })
  Check "each program sees $Want monitors $When" ($say.Count -and -not @($say | Where-Object { "$($_.n)" -ne "$Want" })) $(if ($say) { ($say | ForEach-Object { "$($_.who) $($_.n)" }) -join ', ' } else { 'none of them runs' })
}
# Asks whoever plays Hyprland: (Hyprctl activeworkspace).id. No program is started, here or in Emit.
function Hyprctl([string]$What) { [Desk]::Request($hyprPipe, "j/$What") | ConvertFrom-Json }
# Sends an event to the shell as Hyprland would (contract C2): Emit 'globalshortcut>>omarchy:menu.root,1'. The pretend Hyprland only.
function Emit([string]$Event) { [Desk]::Request($hyprPipe, "emit $Event") }
# Asks the stand-in again for everything the shell asked it for so far, and keeps the answers for tests/contract.
function Record-Replies {
  $log = 'C:\t\run\hypr\rig\hyprland.log'; if (-not (Test-Path $log)) { return }
  $asked = Select-String -Path $log -Pattern ' asked (.*) -> \d+ bytes$' | ForEach-Object { $_.Matches[0].Groups[1].Value } | ForEach-Object { if ($_.StartsWith('[[BATCH]]')) { $_.Substring(9).Split(';') } else { $_ } }
  [Desk]::Request($hyprPipe, 'rig/recording') | Out-Null # what the log has after this isn't the shell's
  $replies = [ordered]@{}; foreach ($q in $asked | ForEach-Object { $_.Trim() } | Where-Object { $_ -notmatch '^(reload|winmakase/)' } | Select-Object -Unique) { $replies[$q] = [Desk]::Request($hyprPipe, $q) }
  [IO.File]::WriteAllText("$Out\replies.json", (ConvertTo-Json @{ standIn = (Get-FileHash (Hypr-Exe)).Hash; replies = $replies }))
}
# Something only the host can do: 'resize 1600 900', 'disconnect', 'connect'. Waits for it.
# On another PC its desk program does it (host/desk.ps1), and what counts is what the screen in here is like afterwards.
# What it asks for is the scenario's own change of the screen, until it is done and some seconds after. Else everything that is judged behind it could only be green or not comparable, and never red.
function Ask-Host([string]$What) {
  [IO.File]::Delete('C:\box\window-did.txt'); [IO.File]::WriteAllText('C:\box\window.new', $What); [IO.File]::Move('C:\box\window.new', 'C:\box\window.txt'); $ms = Until 100 { [Desk]::OwnChange(); [IO.File]::Exists('C:\box\window-did.txt') }
  $did = if ($ms -ge 0) { [IO.File]::ReadAllText('C:\box\window-did.txt').Trim(); [IO.File]::Delete('C:\box\window-did.txt') } else { 'no answer in 100 s' }; $script:rigSize = if ($What -match '^resize (\d+) (\d+)$') { "$($Matches[1])x$($Matches[2])" } else { '1920x1080' }
  if ($did -eq 'done') { $ms = if ($What -eq 'disconnect') { Until 20 { [Desk]::OwnChange(); [Desk]::InputDesktop() -ne 'Default' } } else { Until 40 { [Desk]::OwnChange(); [Desk]::InputDesktop() -eq 'Default' -and [Desk]::Size() -eq $rigSize } }; if ($ms -lt 0) { $did = "it was done, and in here the screen is $([Desk]::Size()) with $([Desk]::InputDesktop()) in front" } }
  if ($did -ne 'done') { Check "set-up: the lane's window does '$What'" $false $did | Out-Host }; "host: $What, $did"
}
# A hand at this machine's own keyboard, from outside (host/machine.ps1): 'lock', 'lock and hold', 'let go', 'sign in'. Nothing that runs in here can press a key on the lock screen. Waits until it is done and Windows has the screen that belongs to it.
function Hand([string]$Does) {
  $f = 'C:\box\hand'; [IO.File]::Delete("$f-did.txt"); [IO.File]::WriteAllText("$f.tmp", $Does); [IO.File]::Move("$f.tmp", "$f.txt"); $ms = Until 95 { [Desk]::OwnChange(); [IO.File]::Exists("$f-did.txt") }
  $did = if ($ms -ge 0) { [IO.File]::ReadAllText("$f-did.txt").Trim(); [IO.File]::Delete("$f-did.txt") } else { 'no answer in 95 s' }
  if ($did -eq 'done' -and $Does -ne 'let go') { $open = $Does -eq 'sign in'; if ((Until 20 { [Desk]::OwnChange(); ([Desk]::InputDesktop() -eq 'Default') -eq $open }) -lt 0) { $did = "it was done, and in here $([Desk]::InputDesktop()) is in front" } }
  Must "set-up: a hand at the keyboard outside does '$Does'" ($did -eq 'done') "$did, after $ms ms" | Out-Host
}
# Files of Omarchy that differ from what was copied in, were added, or are gone.
function Changed {
  $now = [Desk]::Hashes('C:\t\omarchy'); $bad = @()
  foreach ($k in $omarchyFiles.Keys) { if (-not $now.ContainsKey($k)) { $bad += "gone $k" } elseif ($now[$k] -ne $omarchyFiles[$k]) { $bad += "changed $k" } }
  foreach ($k in $now.Keys) { if (-not $omarchyFiles.ContainsKey($k)) { $bad += "added $k" } }; $bad
}
function Check-Omarchy([string]$When) { $bad = @(Changed); Check "omarchy's files unchanged $When" ($bad.Count -eq 0) "$($omarchyFiles.Count) files, $($bad.Count) differ $(($bad | Select-Object -First 5) -join ', ')" }
# Starts whatever plays Hyprland: the real stand-in when the kit has it, the pretend one otherwise or with -Fake. A run that has a Noren, by a kit's zip or by -Noren, gets that
# one, as the installed session starts it.
function Hypr-Exe { @('C:\t\noren\winmakase-hypr.exe', 'C:\t\hypr\winmakase-hypr.exe', 'C:\t\fake\fakehypr.exe' | Where-Object { Test-Path $_ })[0] }
function Start-Hypr([switch]$Fake, [string[]]$Words = @()) {
  $exe = if ($Fake) { 'C:\t\fake\fakehypr.exe' } else { Hypr-Exe }; $name = [IO.Path]::GetFileNameWithoutExtension($exe)
  if ($exe -like '*\noren\*' -and [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($exe)).Contains('--backend')) { $Words = @($Words) + '--backend', 'noren' } # one from before GlazeWM was cut doesn't start without it
  if (-not (Get-Process $name -ErrorAction SilentlyContinue)) { $more = if ($Words) { @{ ArgumentList = $Words } } else { @{} }; Start-Process $exe -WindowStyle Hidden @more | Out-Null } # Start-Process takes no empty list
  $script:hyprPipe = "\\.\pipe\$($env:XDG_RUNTIME_DIR.Replace('/', '\').Trim('\'))\hypr\$env:HYPRLAND_INSTANCE_SIGNATURE\.socket.sock" # it names its pipe after these two
  $ms = Until 20 { [Desk]::Request($hyprPipe, 'j/monitors') }; if ($ms -lt 0) { Must "$name answers on its pipe" $false "not within 20 s; it $(if (Get-Process $name -ErrorAction SilentlyContinue) { 'runs' } else { 'is not running' })" }; "$name.exe answers after $ms ms"
}
# Whether every bar has the room it asked for, by the shell's own log: on whichever edge, and also when there is no bar that asks. By the time it has drawn anything it has asked.
function Bars-Have-Room {
  $f = Get-ChildItem 'C:\t\home\.local\state\winmakase\logs\shell-*.log' -ErrorAction SilentlyContinue | Sort-Object CreationTime | Select-Object -Last 1; if (-not $f) { return $false }
  $drew = $false; $last = @{}
  foreach ($l in Select-String -LiteralPath $f.FullName -Pattern ' shell (start |first-frame |appbar space=([\w-]+) monitor=(\S+))') { $g = $l.Matches[0].Groups; if ($g[3].Success) { $last[$g[3].Value] = $g[2].Value } elseif ($g[1].Value -eq 'start ') { $drew = $false; $last = @{} } else { $drew = $true } }
  $drew -and -not @($last.Values | Where-Object { $_ -notin 'there', 'asked-and-there' })
}
# Starts Omarchy's shell and waits until it answers, its start-up cover is gone and its bar has its strip.
# Milliseconds to the first answer, or -1.
function Start-Shell {
  Start-Hypr | Out-Host
  # Works out the menu's conditions ahead of time. Without it Omarchy asks bash, and that is what a run would time.
  if (Test-Path C:\t\cmds\winmakase-omarchy.exe) { $w = [Diagnostics.Stopwatch]::StartNew(); $said = & C:\t\cmds\winmakase-omarchy.exe build-menu 2>&1 | Out-String; "menu built in $($w.ElapsedMilliseconds) ms, exit $LASTEXITCODE $said" | Out-Host; if ($LASTEXITCODE) { Check 'cmds builds the menu' $false $said | Out-Host } }
  $script:shell = Start-Process C:\t\qs\bin\quickshell.exe -ArgumentList '--no-color -n -p /t/omarchy/shell' -PassThru -NoNewWindow -RedirectStandardOutput "$Out\shell.txt" -RedirectStandardError "$Out\shell.err.txt"
  $null = [Desk]::Keep($script:shell)
  $ms = Until 60 { (Ipc shell ping) -match 'ok|pong' }
  # Omarchy covers the screen, and says when the cover goes, only at the first start of a session. At every start it says when each screen's bar is there with its widgets and the wallpaper too.
  # Its own word both times: by the cover's colour the rig waited 90 s for nothing under a theme that has the same one (cmds-planted-panels-ok-1225-231902).
  $cover = Until 90 { ($script:startedBefore -or (Select-String -Path "$Out\shell.txt" -Pattern 'startup-reveal-done' -Quiet)) -and (Ipc shell desktopReady) -match 'true' }; $script:startedBefore = $true
  if ($cover -lt 0) { Check 'the shell says that its desktop is there' $false 'not within 90 s' | Out-Host }
  $bar = Until 30 { (Strip) -gt 0 -or (Bars-Have-Room) }; Pause 2000 'it starts the programs of its widgets, and says nowhere that it is through'
  Require-Timing shell ($env:XDG_STATE_HOME.Replace('/t/', 'C:\t\')) $script:shell.Id
  "shell answers after $ms ms, cover gone $cover ms later, strip $(Strip) px $bar ms after that" | Out-Host; $ms
}
function Shell-Alive { $script:shell -and -not $script:shell.HasExited }
function Shell-Windows { [Desk]::Visible() | Where-Object { $script:shell -and $_.Process -eq $script:shell.Id } }
function Describe($Win) { if ($shell -and $Win.Process -eq $shell.Id) { "the shell's $($Win.W)x$($Win.H) window at $($Win.X),$($Win.Y)" } else { "$((Get-Process -Id $Win.Process).ProcessName) [$($Win.Class)]" } }
# Where the bar is, and what lies over its workspace numbers. It can sink below the shell's own full-screen background,
# which without a wallpaper is invisible and still takes the clicks.
function Bar-Place {
  $w = @(Shell-Windows); $i = 0..($w.Count - 1) | Where-Object { $w[$_].X -eq 0 -and $w[$_].Y -eq 0 -and $w[$_].W -eq (Width) -and $w[$_].H -eq (Strip) } | Select-Object -First 1
  if ($null -eq $i) { return 'no bar across the screen' }
  $over = if ($i -gt 0) { $w[0..($i - 1)] | Where-Object { -not $_.ClickThrough -and $_.X -le 86 -and $_.Y -le 13 -and $_.Y + $_.H -gt 13 } }
  "bar on top: $($w[$i].Topmost), covered by: $(if ($over) { ($over | ForEach-Object { Describe $_ }) -join ' and ' } else { 'nothing' })"
}
function Stop-All {
  Get-Process | Where-Object { [Desk]::PathOf($_.Id) -match '^C:\\(t|git)\\' } | Stop-Process -Force -ErrorAction SilentlyContinue
  Get-Process quickshell, qs, fakehypr, winmakase-hypr, charmap -ErrorAction SilentlyContinue | Stop-Process -Force
  # What an earlier scenario left open can stand in C:\t, and then the folder can't be replaced.
  $open = @([Desk]::Visible() | ForEach-Object { $_.Process }); $me = Get-CimInstance Win32_Process -Filter "ProcessId=$PID"
  Get-Process | Where-Object { $_.Id -notin $PID, $me.ParentProcessId -and $_.ProcessName -notmatch '^(explorer|.*Host|csrss|dwm|LogonUI)$' -and ($_.Id -in $open -or $_.ProcessName -in 'powershell', 'cmd') } | Stop-Process -Force -ErrorAction SilentlyContinue
  try { foreach ($w in @((New-Object -ComObject Shell.Application).Windows())) { $w.Quit() } } catch { }
}
# Explorer too, when a scenario restarted it from a folder in C:\t.
function Restart-Explorer { Set-Location C:\; Get-Process explorer -ErrorAction SilentlyContinue | Stop-Process -Force; if ((Until 6 { Get-Process explorer -ErrorAction SilentlyContinue }) -lt 0) { Start-Process C:\Windows\explorer.exe -WorkingDirectory C:\ }; Start-Sleep 3 }

. C:\kit\rig\load.ps1

# ---- Install, once per kit version ----

$manifest = @{}; $omarchyFiles = New-Object 'Collections.Generic.Dictionary[string,string]'
foreach ($l in [IO.File]::ReadAllLines('C:\kit\manifest.tsv')) { $h, $f = $l.Split([char]9); $manifest[$f] = $h; if ($f.StartsWith('omarchy/')) { $omarchyFiles[$f.Substring(8)] = $h } }
if ($rigPart -eq 1) { Windows-Sounds 'off'; Stop-All } # what runs in part 2 came up with Windows, and that is what the scenario wants to see
"started at $((Get-Date).ToString('HH:mm:ss'))"
# Bash starts three times faster from the guest's own disk than from the mapped folder.
# By itself robocopy waits 30 s for a file that somebody holds, a million times over: a turn on lane1 stood still here until its time was up (noren-hypr-tucked-1225-102157).
# A folder that no scenario of this turn names was not brought in, though the kit's list has it: there is nothing to copy then.
function Rig-Copy([string]$From, [string]$To, [string[]]$Not = @()) {
  if (-not (Test-Path $From)) { return }
  $l = robocopy $From $To /E /MT:8 /R:10 /W:1 @(if ($Not) { '/XD'; $Not }) /NFL /NDL /NJH /NJS /NP; if ($LASTEXITCODE -ge 8) { Finish "copying $From to $To failed ($LASTEXITCODE): $("$(@(@($l | Where-Object { $_ -match ' ERROR \d+ ' }) + 'it does not say why')[0])".Trim())" }
}
# The commands are one program under many names, and an install has them as links. So has C:\t: as 142 files each was read by Defender when it first ran, for 0.4 s (cmds-first-links-1226-040030). Those in $Odd were just put back and are files of their own.
function Link-Commands([string[]]$Odd) {
  foreach ($g in $manifest.Keys | Where-Object { $_ -match '^cmds/[^/]+\.exe$' } | Group-Object { $manifest[$_] }) { $n = [string[]]@($g.Group | Sort-Object { $_ -in $Odd }, { $_ }); if ($n.Count -gt 1 -and (-not $Odd -or $n[-1] -in $Odd)) { [Kit]::Link('C:\kit', 'C:\t', $n) } }
}
if (-not (Test-Path C:\git\ready)) {
  $w = [Diagnostics.Stopwatch]::StartNew()
  foreach ($d in 'usr', 'etc') { Rig-Copy "$desktop\git\$d" "C:\git\$d" 'doc', 'locale', 'man', 'info' }
  New-Item -ItemType Directory -Force C:\git\tmp | Out-Null; Set-Content C:\git\ready 1; "copied Git in $([int]$w.Elapsed.TotalSeconds) s"
}
$tops = [string[]]@($manifest.Keys | ForEach-Object { $_.Split('/')[0] } | Sort-Object -Unique)
if (-not (Test-Path C:\t\version) -or (Get-Content C:\t\version) -ne $Kit.version) {
  $w = [Diagnostics.Stopwatch]::StartNew()
  if (Test-Path C:\t) {
    subst T: /d | Out-Null; $name = "t-$([guid]::NewGuid().ToString('N').Substring(0, 8))"
    $free = { Rename-Item C:\t $name -ErrorAction SilentlyContinue; -not (Test-Path C:\t) }
    if ((Until 5 $free) -lt 0) { 'C:\t is held, restarting Explorer'; Restart-Explorer; if ((Until 10 $free) -lt 0) { Finish "something from an earlier run still holds C:\t, one of: $((Get-Process | Where-Object { $_.SessionId -eq (Get-Process -Id $PID).SessionId } | ForEach-Object ProcessName | Sort-Object -Unique) -join ' ')" } }
  }
  New-Item -ItemType Directory -Force C:\t | Out-Null
  if (Test-Path C:\kit\cmds) { Link-Commands }; foreach ($d in $tops) { $null = New-Item -ItemType Directory -Force "C:\t\$d"; Rig-Copy "C:\kit\$d" "C:\t\$d" }
  # The kit can hold leftovers of an older build; keep only what the manifest lists.
  foreach ($d in $tops) { foreach ($f in [IO.Directory]::GetFiles("C:\t\$d", '*', 'AllDirectories')) { if (-not $manifest.ContainsKey($f.Substring(5).Replace('\', '/'))) { [IO.File]::Delete($f) } } }
  $k = 'HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts'
  foreach ($f in @(Get-ChildItem C:\t\fonts\*.ttf) + @(Get-Item C:\t\omarchy\default\fonts\omarchy\omarchy.ttf)) { if (-not (Test-Path "C:\Windows\Fonts\$($f.Name)")) { Copy-Item $f.FullName C:\Windows\Fonts\; reg add $k /v "$($f.BaseName) (TrueType)" /d $f.Name /f | Out-Null; [Desk]::AddFontResourceW("C:\Windows\Fonts\$($f.Name)") | Out-Null } }
  subst T: C:\t
  Set-Content C:\t\version $Kit.version
  "installed kit $($Kit.version) in $([int]$w.Elapsed.TotalSeconds) s"
} elseif ($rigPart -eq 1) {
  $w = [Diagnostics.Stopwatch]::StartNew(); $odd = [Kit]::PutBack('C:\kit', 'C:\t', 'C:\old\put-back', $tops, [string[]]@($manifest.Keys)); "looked at the kit in $($w.ElapsedMilliseconds) ms"
  if ($odd -match '^cmds/') { try { Link-Commands @($odd) } catch { "the commands are files of their own now: $_" } }
  if ($odd) { Note 'put back as the kit has it' "$($odd.Count) files that an earlier scenario left otherwise (+ is one the kit doesn't have): $(($odd | Select-Object -First 8) -join ', ')" }
}
if ($rigPart -eq 1 -and 'noren' -notin $tops -and (Test-Path C:\t\noren)) { New-Item -ItemType Directory -Force C:\old | Out-Null; Move-Item C:\t\noren "C:\old\noren-$([guid]::NewGuid().ToString('N').Substring(0, 8))"; Note 'a Noren of an earlier run was taken away' 'this run names none' }
if (-not (Test-Path T:\)) { subst T: C:\t }

Mark 'the kit'
# Only laid out, for the checkpoint that a gate's turns go back to (host/box-hyperv.ps1, Keep-Box): no program of the kit has run.
if ($rigLay) { logman.exe stop rig-opens -ets 2>&1 | Out-Null; "laid out: $($rigMarks -join ', ') ms after its start"; Stop-Transcript | Out-Null; [IO.File]::WriteAllText("$Out\done.txt", '1'); exit }
# ---- A fresh session (contract C6) ----

if ($rigPart -eq 1) { foreach ($d in 'home', 'run') { if (Test-Path "C:\t\$d") { New-Item -ItemType Directory -Force C:\old | Out-Null; Move-Item "C:\t\$d" "C:\old\$d-$([guid]::NewGuid().ToString('N').Substring(0, 8))" } } }
# Windows' programs are light or dark before each scenario as this Windows came. A shell that runs without a session makes them as its theme is and nothing puts them back: 39 scenarios left them dark, and session,
# which looks at them before and after, was no result behind one of those (session-1226-033235).
function As-It-Came { $k = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'; $f = 'C:\kit-light.txt'; $is = "$((Get-ItemProperty $k -ErrorAction SilentlyContinue).AppsUseLightTheme)"; if (-not (Test-Path $f)) { [IO.File]::WriteAllText($f, $is) }; $was = [IO.File]::ReadAllText($f); if ($was -and $is -ne $was) { Set-ItemProperty $k AppsUseLightTheme ([int]$was) -Type DWord } }
if ($rigPart -eq 1) { As-It-Came }
$state = 'C:\t\home\.local\state\omarchy\current'; New-Item -ItemType Directory -Force C:\t\run, C:\t\home\.config\omarchy, $state | Out-Null
if ($rigPart -eq 1) { Copy-Item -Recurse C:\t\omarchy\themes\tokyo-night "$state\theme"; [IO.File]::WriteAllText("$state\theme.name", "tokyo-night`n") } # as omarchy-theme-set writes it
# As an installed session has it (crates/winmakase-session, place.rs): one folder that Qt, bash and our programs find by the same path, C:\t as /t. Three places say so together, and each alone is wrong: the word below, bash's
# own list of mounts, and Omarchy's folder in PATH by its path on C:. Without the first a shell that knows drives takes /t for the drive T: and no longer sees that omarchy-shell means itself (port-private-1227-053509). With
# T: alone in PATH the window manager finds Omarchy's scripts before our commands (keys-sound-1227-054618).
# And with C: alone the shell does (cmds-type-this-1227-061727): it takes /t in a program's path for the drive T:. That is this folder's own trouble, as its name is one letter, so it is in PATH by both. No installation has it: nothing is called /Users but the one.
$env:WINMAKASE_MOUNT = 'C:/t'; if (-not (Select-String C:\git\etc\fstab -Pattern '^C:/t /t ' -Quiet)) { [IO.File]::AppendAllText('C:\git\etc\fstab', "`nC:/t /t ntfs binary,posix=0,noacl,user 0 0`n") }
$env:HOME = '/t/home'; $env:USER = 'tester'; $env:OMARCHY_PATH = '/t/omarchy'; $env:XDG_RUNTIME_DIR = '/t/run'; $env:XDG_STATE_HOME = '/t/home/.local/state'; $env:XDG_CONFIG_HOME = '/t/home/.config'
$env:HYPRLAND_INSTANCE_SIGNATURE = 'rig'; $env:WAYLAND_DISPLAY = 'wayland-1'; $env:LANG = 'en_US.UTF-8'
$env:QS_DISABLE_FILE_WATCHER = '1'; $env:QS_NO_RELOAD_POPUP = '1'; $env:QML_IMPORT_PATH = 'C:/t/standins'; $env:OMARCHY_STARTUP_NO_INTRO = '1'
$env:FAKEHYPR_LOG = "$Out\hypr.txt"; $env:WINMAKASE_HYPR_TRACE = '1'; $env:WINMAKASE_PROFILE = '1'; $env:QS_BASH = 'C:/git/usr/bin/bash.exe'; $env:MSYS2_ARG_CONV_EXCL = '*'; $env:MSYS_NO_PATHCONV = '1'; $env:MSYS = 'winsymlinks:sys' # or "ln -s" copies
foreach ($v in @('DumpFolder', 'REG_SZ', $Out), @('DumpType', 'REG_DWORD', '1')) { reg add 'HKLM\SOFTWARE\Microsoft\Windows\Windows Error Reporting\LocalDumps\quickshell.exe' /v $v[0] /t $v[1] /d $v[2] /f | Out-Null } # a crash leaves a dump with the results
# cmds comes first, and the kit's own part of Git before the rig's Git: jq lies there, and it takes its msys-2.0.dll from the rig's.
$env:PATH = 'C:\t\cmds;C:\t\qs\bin;' + $(if (Test-Path C:\t\noren) { 'C:\t\noren;' }) + 'C:\t\hypr;C:\t\fake;C:\t\tools;C:\t\git\usr\bin;C:\git\usr\bin;C:\t\omarchy\bin;T:\omarchy\bin;' + $env:PATH

# ---- The scenario ----

"scenario $Scenario, kit $($Kit.version), omarchy $($Kit.omarchy), screen $(Width)x$(Height)"
[Desk]::WatchScreen(); $screenThen = [Desk]::Size(); $screenSince = Get-Date
$scenarioRan = [Diagnostics.Stopwatch]::StartNew() # a name of its own, as a scenario shares this script's variables
if ($rigPerson) { . C:\kit\rig\person.ps1; if (-not $rigHeSits) { try { Sign-Him-In } catch { $notResult = "NOT A RESULT: $("$_" -replace '^NOT A RESULT: ')"; Finish } } }
# A scenario may take the marker of a test machine away for its own time, to see what a program does on a PC like any other, and be cut off before it brings it back.
$rigMark = 'C:\box\winmakase-test-machine.txt'; if ($rigPart -eq 1 -and (Test-Path "$rigMark.away")) { Move-Item -Force "$rigMark.away" $rigMark; Note 'the marker of a test machine was put back' "$(@(Get-Content C:\kit-keyboard.txt -ErrorAction SilentlyContinue)[1]) had left it away" }
Pace 'at the start'; $slowAtStart = Slowness; Note 'machine' "starting a program takes $slowAtStart times its usual 75 ms$(if ($rankWas -ne $rankIs) { "; its programs were given a user's rank ($rankIs; it came with $rankWas)" })$(if (Test-Path 'C:\box\winmakase-test-machine.txt') { '; it has the marker of a test machine, C:\box\winmakase-test-machine.txt' })"
Until 60 { [Desk]::FindWindowW('Shell_TrayWnd', [NullString]::Value) -ne [IntPtr]::Zero } | Out-Null
# About 31 seconds after sign-in Windows runs rgnupdt.exe, whose hidden console takes the keyboard for a moment, and a menu that
# is open then ignores Enter and Escape. So no scenario starts before 35. It costs next to nothing, as a machine is signed in long before its turn:
# on 25 December 0 of 66 runs on lane2 waited, and 9 of 102 on vm.
# On the rig's own machine the lane signs in as well, with every order, so there it is the sign-in that this program came from.
$signIn = if ($env:COMPUTERNAME -eq 'RIG') { @(Get-CimInstance Win32_Process -Filter "ProcessId=$PID" | Get-CimAssociatedInstance -Association Win32_SessionProcess -ErrorAction SilentlyContinue | Where-Object { $_.StartTime })[0].StartTime } else { (Get-CimInstance Win32_LogonSession | Where-Object { $_.LogonType -in 2, 10, 11 -and $_.StartTime -le (Get-Date) <# a Sandbox of 23H2 has one from before its clock was set, 17 minutes ahead #> } | Sort-Object StartTime | Select-Object -Last 1).StartTime }
# A Windows that has been online for a moment, as the rig's own machine was to be activated, opens OneDrive's sign-in in front of everything.
function Shut-OneDrive { if ($env:COMPUTERNAME -ne 'RIG') { return }; $k = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'; (Get-ItemProperty $k).PSObject.Properties.Name | Where-Object { $_ -like 'OneDrive*' } | ForEach-Object { Remove-ItemProperty $k $_ }; $o = @(Get-Process OneDrive* -ErrorAction SilentlyContinue); $o | Stop-Process -Force -ErrorAction SilentlyContinue; if ($o) { "OneDrive had opened by itself and is ended: $(($o | ForEach-Object { "$($_.ProcessName) $($_.Id)" }) -join ', ')" } }
Shut-OneDrive
if (-not $signIn) { $signIn = @(Get-Process | Where-Object { $_.SessionId -eq (Get-Process -Id $PID).SessionId } | ForEach-Object { $_.StartTime } | Where-Object { $_ } | Sort-Object)[0] } # an ordinary user may not ask that; the first program of the own session is there within a second
$early = if ($rigPart -gt 1) { 0 <# it is there to see what comes up #> } elseif ($signIn) { 35 - ((Get-Date) - $signIn).TotalSeconds } else { 35 }; if ($early -gt 0) { Start-Sleep -Milliseconds ([int]($early * 1000)) }
"signed in at $(if ($signIn) { $signIn.ToString('HH:mm:ss') } else { 'an unknown time' }), scenario starts at $((Get-Date).ToString('HH:mm:ss')), after a wait of $([math]::Max(0, [int]$early)) s for Windows' own start-up programs"
Shut-OneDrive
# The load comes on here, unless the scenario does it at a moment of its own, as the desk's do once his old desktop is up.
$itself = (Get-Content "C:\kit\scenarios\$Scenario.ps1" -Raw) -match '\bStart-Load\b|\bdesk\.ps1'
if ($rigPart -eq 1) { Set-Keyboard; if (-not $rigPerson) { . C:\kit\rig\left.ps1; $rigWas = @{ files = @(Rig-State); desk = Desk-Now; look = ${function:Desk-Now}; behind = ${function:Left-Behind} <# a scenario may have a Desk-Now of its own #> } } }
if ($rigPart -gt 1) { $rigAfter = 'a restart of Windows' }; $rigBegan = Ground (Front); Note 'in front when the scenario began' "$($rigBegan.front), after $rigAfter"
Mark 'the scenario'; Note 'the rig before it' "$($rigMarks -join ', ') ms after its start"
try { if ($rigPerson) { Be-A-Person }; if ($rigPart -eq 1) { Bare-Desktop }; if ($Loaded -and -not $itself) { Start-Load }; $rigAsks = (Get-Content "C:\kit\scenarios\$Scenario.ps1" -Raw) -notmatch '(?m)^# Start is part of it: \S'; . "C:\kit\scenarios\$Scenario.ps1"; $rigAsks = $false } catch { $rigAsks = $false; if (-not $notResult) { if ("$_" -match '^NOT A RESULT\b') { $notResult = "$_" } elseif ("$_" -notmatch '^it ends here, as everything after it needs this: ') { $notResult = "the scenario itself stopped: $_" }; Check 'the scenario ran to its end' $false "$_ $($_.ScriptStackTrace)" }; if (-not $lostDisplay) { try { Shot 'error' } catch {} } }
Pace 'at the end'; $l = @($paces | ForEach-Object { $_.least } | Sort-Object); $m = @($paces | ForEach-Object { $_.mean } | Sort-Object); Note 'pace' "the same arithmetic took from $($l[0]) to $($l[-1]) ms by its least and from $($m[0]) to $($m[-1]) ms on average, in $($paces.Count) looks"
Judge-Missed; Judge-Screen
# A row that nobody asked is not a green one, so a run without -Person says which it left out.
if (-not $rigPerson -and (Get-Content "C:\kit\scenarios\$Scenario.ps1" -Raw) -match '\$boss\b') { Note 'rows not run' "those about an administrator's window, which need -Person" }
if ($notResult -and ($rigLine = Ground-Line $rigBegan $rigAtRed $rigAfter)) { Note 'judge' $rigLine; $notResult = "$notResult. Judge: $rigLine" }
if ($rigPart -eq 1 -and -not $notResult -and (Get-Content "C:\kit\scenarios\$Scenario.ps1" -Raw) -match '(?m)^[^#\n]*\bRestart-Windows\b') { Check 'the scenario went on after a restart of Windows' $false 'it ended in its first part, so half of it was never asked' }
if ($rigLoad) { Stop-Load } elseif ($Loaded -and -not $loads) { Check 'the load held' $false 'it never came on' }
if ($lostDisplay) {
  Get-WinEvent -LogName 'Microsoft-Windows-TerminalServices-LocalSessionManager/Operational', 'Microsoft-Windows-RemoteDesktopServices-RdpCoreTS/Operational' -MaxEvents 60 -ErrorAction SilentlyContinue | Sort-Object TimeCreated | ForEach-Object { "$($_.TimeCreated.ToString('HH:mm:ss.fff')) $($_.Id) $(($_.Message) -replace '\s+', ' ')" } | Out-File "$Out\session.txt" -Width 400 -Encoding utf8
}
# A program that crashed, whether or not a check noticed. A scenario that makes one crash says so in a note that has "process <its id>",
# and has read what it wants from the dump by now, so that goes.
function Say-Crashes([datetime]$Since) {
  $seen = @(); $meant = { param($Id) @($notes | Where-Object { "$($_.value)" -match "\bprocess $Id\b" }).Count }
  foreach ($e in @(Get-WinEvent -FilterHashtable @{ LogName = 'Application'; ProviderName = 'Application Error'; StartTime = $Since } -ErrorAction SilentlyContinue)) {
    $x = @($e.Properties | ForEach-Object { $_.Value }); if ("$($x[10])" -match '^C:\\(Windows|Program Files)') { continue }
    $id = if ($x[8] -is [string]) { [Convert]::ToInt32(($x[8] -replace '^0x'), 16) } else { [int]$x[8] }; $seen += $id; $dump = "$($x[0]).$id.dmp"
    $why = "process $id at $($e.TimeCreated.ToString('HH:mm:ss')), code 0x$($x[6]) in $($x[3]) at 0x$($x[7])"
    if (& $meant $id) { [IO.File]::Delete("$Out\$dump"); Note "$($x[0]) crashed, as this scenario meant it to" "$why. Its dump is deleted" }
    else { Check "$($x[0]) didn't crash" $false "$why, dump: $(if (Test-Path "$Out\$dump") { $dump } else { 'none' })" }
  }
  foreach ($d in Get-ChildItem "$Out\*.dmp") { if ($d.Name -match '^(.+?)\.(\d+)\.dmp$' -and [int]$Matches[2] -notin $seen) { Check "$($Matches[1]) didn't crash" $false "process $($Matches[2]), dump: $($d.Name). Windows logged nothing about it" } }
}
Say-Crashes (Get-Date).AddSeconds(-$scenarioRan.Elapsed.TotalSeconds)
if ($shell) { "shell memory $([int]($shell.PrivateMemorySize64 / 1MB)) MB, exited: $($shell.HasExited)" }
if ($shell -and $shell.HasExited) {
  $e = Get-WinEvent -FilterHashtable @{ LogName = 'Application'; ProviderName = 'Application Error'; StartTime = $shell.StartTime } -MaxEvents 1 -ErrorAction SilentlyContinue
  Note 'the shell had ended before the scenario did' "exit code 0x$($shell.ExitCode.ToString('X8')) at $($shell.ExitTime.ToString('HH:mm:ss')), $(if ($e) { "a crash in $($e.Properties[3].Value) at 0x$($e.Properties[7].Value), code 0x$($e.Properties[6].Value)" } else { 'Windows logged no crash' }), dumps: $(@(Get-ChildItem "$Out\*.dmp").Name -join ' ')"
}
"scenario took $([int]$scenarioRan.Elapsed.TotalSeconds) s"
$w = [Diagnostics.Stopwatch]::StartNew(); try { $ground = Say-Ground } catch { $ground = [ordered]@{ wrong = @(); trouble = "$_" } }
# Which programs a scenario is about, by its head: "# Must have run: quickshell, winmakase-hypr". One that never ran is a red, as the kit may have failed to start it.
if ($rigSees -and (Get-Content "C:\kit\scenarios\$Scenario.ps1" -Raw) -match '(?m)^# Must have run: (?!nothing\b)(.+)$') { $l = @($Matches[1].Trim() -split '[, ]+' | Where-Object { $n = $_; -not @($ground.programs | Where-Object { $_ -match "\\$([regex]::Escape($n))\.exe \w+ x\d+ (as in the kit|a copy of the kit's)" }) }); if (-not $notResult) { Check 'the programs it is about ran, and they are the kit''s' (-not $l) "not among them: $($l -join ', ')" } }
Note 'ground' "$(if ($rigPerson) { 'a person''s desk, with one administrator''s window; ' })rank $($ground.rank); the rig is $(if (-not $ground.elevated) { 'not ' })elevated; Defender $($ground.defender); $(@($ground.programs).Count) programs of ours and of the scenario's ran$(if ($ground.wrong) { ". WRONG: $($ground.wrong -join '; ')" })$(if ($null -eq $ground.readers) { '. Who opened whom to read its memory: not seen' } elseif (@($ground.readers).Count) { ". OPENED ANOTHER WITH THE RIGHT TO READ ITS MEMORY: $(@($ground.readers) -join '; ')" } else { ". No program of ours opened another with the right to read its memory, of $($ground.openings) openings" })$(if (@($ground.testers).Count) { ". THE TESTS THEMSELVES DID: $(@($ground.testers) -join '; ')" })$(if ($ground.trouble) { ". Not read: $($ground.trouble)" }) (read in $($w.ElapsedMilliseconds) ms, of it $([Started]::Took), Windows' own list was $($ground.late) ms behind)"
Finish $lostDisplay
