# A hidden window that brings itself up again and again, by a clock of its own or as its answer to being put under. It is put under every time and never let go,
# at once the first few times and then no more than about three times a second. noren-hypr-rises has it come up once in a while; there one that came up every
# 400 ms was let go once, and lay over the workspace that was shown from then on (noren-hypr-rises-1224-232115). Here a thread looks every few ms at who is to
# be seen in the middle of the screen, as a person would.
. C:\t\tiler\behind.ps1
. C:\t\hypr\tools.ps1; . $asNoren
$dir = 'C:\t\run\riser'; New-Item -ItemType Directory -Force $dir | Out-Null
Add-Type -OutputAssembly "$dir\riser.exe" -OutputType WindowsApplication -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition @'
using System; using System.Drawing; using System.IO; using System.Runtime.InteropServices; using System.Windows.Forms;
// riser <title> <color> <file it reads what to do from: "clock 400", "answer 30" or "rest">
class Riser : Form {
  [DllImport("user32")] static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int t, uint flags);
  string file, does = "rest"; int ms, ups; bool own; Timer beat = new Timer(), late = new Timer();
  void Up() { own = true; SetWindowPos(Handle, new IntPtr(-1), 0, 0, 0, 0, 0x13); SetWindowPos(Handle, new IntPtr(-2), 0, 0, 0, 0, 0x13); own = false; File.WriteAllText(file + ".ups", (++ups).ToString()); }
  Riser(string[] a) {
    Text = a[0]; BackColor = Color.FromName(a[1]); Size = new Size(700, 500); if (a.Length < 3) return; file = a[2]; beat.Tick += delegate { Up(); }; late.Tick += delegate { late.Stop(); if (does == "answer") Up(); };
    var read = new Timer { Interval = 20 }; read.Tick += delegate { string s; try { s = File.ReadAllText(file).Trim(); } catch (IOException) { return; } if (s == does + " " + ms || s == "rest" && does == "rest") return; var p = s.Split(' '); does = p[0]; ms = p.Length > 1 ? int.Parse(p[1]) : 0; ups = 0; beat.Stop(); late.Stop(); if (does == "clock") { beat.Interval = ms; beat.Start(); } if (does != "rest") Up(); }; read.Start();
  }
  [StructLayout(LayoutKind.Sequential)] struct Pos { public IntPtr h, after; public int x, y, w, t; public uint flags; }
  // Somebody else has put it somewhere else in the order.
  protected override void WndProc(ref Message m) { base.WndProc(ref m); if (m.Msg == 0x47 && does == "answer" && !own && (((Pos)Marshal.PtrToStructure(m.LParam, typeof(Pos))).flags & 4) == 0) { if (ms == 0) BeginInvoke(new MethodInvoker(Up)); else { late.Stop(); late.Interval = ms; late.Start(); } } }
  [STAThread] static void Main(string[] a) { Application.Run(new Riser(a)); }
}
'@
Add-Type @'
using System; using System.Collections.Generic; using System.Diagnostics; using System.Runtime.InteropServices; using System.Threading;
public static class Seen {
  [StructLayout(LayoutKind.Sequential)] struct P { public int x, y; } [DllImport("user32")] static extern IntPtr WindowFromPoint(P p); [DllImport("user32")] static extern IntPtr GetAncestor(IntPtr h, uint what);
  static volatile bool on; static Thread t; static double up, all; static int times;
  public static void Begin(IntPtr who, int x, int y) { up = all = 0; times = 0; on = true; t = new Thread(delegate() { var c = Stopwatch.StartNew(); double last = 0; bool was = false; while (on) { Thread.Sleep(2); var now = c.Elapsed.TotalMilliseconds; bool it = GetAncestor(WindowFromPoint(new P { x = x, y = y }), 2) == who; if (it) up += now - last; if (it && !was) times++; was = it; all += now - last; last = now; } }); t.Priority = ThreadPriority.Highest; t.Start(); }
  public static double[] End() { on = false; t.Join(); return new double[] { up, all, times }; }
}
'@
function Client-Of([string]$Title) { Hyprctl clients | ForEach-Object { $_ } | Where-Object { $_.title -eq $Title } }
function Where-Is([string]$Title) { $c = Client-Of $Title; "workspace $($c.workspace.name), pinned $($c.pinned), floating $($c.floating), at $($c.at -join ',') $($c.size -join 'x')" }
function Log-Lines { @(Get-ChildItem C:\t\home\.local\state\winmakase\logs\hypr-*.log | Sort-Object Name | Get-Content) }
# A new one for each arm: one that has been let go in an arm would make no more calls in the next.
function New-Riser {
  if ($script:one) { Stop-Process -Id $script:one.Id -Force; if ((Until 5 { -not (Client-Of 'riser') }) -lt 0) { throw 'NOT A RESULT: the last riser is still there' } }; Set-Content "$dir\do.txt" 'rest'; $script:one = Start-Process "$dir\riser.exe" -ArgumentList 'riser', 'DarkOrange', "$dir\do.txt" -PassThru; if ((Until 15 { (Active) -eq 'riser' }) -lt 0) { throw 'NOT A RESULT: the riser did not open' }
  Hypr-Do "hl.dsp.window.move({ workspace = '2', follow = false, window = 'title:^riser$' })"; if ((Until 5 { (Client-Of 'riser').workspace.name -eq '2' }) -lt 0) { throw "NOT A RESULT: the riser is not on workspace 2 but: $(Where-Is 'riser')" }
  Start-Sleep 1; $script:was = Where-Is 'riser'; $script:riser = [IntPtr][Convert]::ToInt64((Client-Of 'riser').address, 16)
}
$env:WINMAKASE_PROFILE = '1'; Start-Hypr; Start-Process "$dir\riser.exe" -ArgumentList 'shown', 'SteelBlue' | Out-Null; if ((Until 15 { (Active) -eq 'shown' }) -lt 0) { throw "NOT A RESULT: 'shown' did not open" }
New-Riser; $shown = Where-Is 'shown'; $p = Place 'shown'; $x = $p.X + [int]($p.W / 2); $y = $p.Y + [int]($p.H / 2)
Check 'set-up: the one is shown and the riser is hidden behind it' ([Desk]::At($x, $y).Title -eq 'shown') "$shown; $was"
foreach ($does in 'clock 90', 'clock 400', 'clock 1700', 'answer 0', 'answer 30', 'answer 700') {
  New-Riser; if ((Until 3 { [Desk]::At($x, $y).Title -eq 'shown' }) -lt 0) { throw "NOT A RESULT: before '$does' there is $([Desk]::At($x, $y).Title)" }
  $seconds = 10; $skip = (Log-Lines).Count; [Seen]::Begin($riser, $x, $y); Set-Content "$dir\do.txt" $does; Start-Sleep $seconds; $ups = "$(Get-Content "$dir\do.txt.ups" -ErrorAction SilentlyContinue)"; Set-Content "$dir\do.txt" 'rest'; $s = [Seen]::End()
  # Whatever it did last, it has to be under again when it is through, and soon.
  $under = Until 3 { [Desk]::At($x, $y).Title -eq 'shown' }; Start-Sleep 1; $still = [Desk]::At($x, $y).Title; $lines = @(Log-Lines | Select-Object -Skip $skip)
  $calls = @($lines | Where-Object { $_ -match ' noren-place ' } | ForEach-Object { [datetime]::ParseExact($_.Substring(0, 23), 'yyyy-MM-ddTHH:mm:ss.fff', $null) }); $most = 0; foreach ($c in $calls) { $n = @($calls | Where-Object { $_ -ge $c -and $_ -lt $c.AddSeconds(1) }).Count; if ($n -gt $most) { $most = $n } }
  $odd = @($lines | Where-Object { $_ -match ' what=(\S+)' } | ForEach-Object { $Matches[1] }); $now = Where-Is 'riser'
  $told = "$ups times up in $seconds s, seen $([int]$s[2]) times, for $([int](100 * $s[0] / $s[1])) of 100 parts of the time; $($calls.Count) calls, $most at most in one second; the log says: $(if ($odd) { $odd -join ', ' } else { 'nothing odd' })"
  Check "$($does): it is under again when it is through, and stays so" ($under -ge 0 -and $still -eq 'shown') "after $under ms; '$still' is to be seen a second later; $told"
  Check "$($does): it is where it was, and nobody lets it go" ($now -eq $was -and -not ($odd -match 'let-go|gave-up|covered|refused')) "$now; the log says: $($odd -join ', ')"
  Check "$($does): no more than three calls a second, but for the first few" ($calls.Count -le 5 + 3 * ($seconds + 1)) "$($calls.Count) calls, $most at most in one second"
  Shot "after-$($does -replace ' ', '-')" | Out-Null
}
$skip = (Log-Lines).Count; Start-Sleep 10; $after = @(Log-Lines | Select-Object -Skip $skip | Where-Object { $_ -match ' noren-(place|focus) ' }); Check 'and when it rests, Noren asks nothing of any window: 10 s' (-not $after) "$($after.Count) calls; $($after | Select-Object -First 2)"
Check 'the one that is shown has not moved for it' ((Where-Is 'shown') -eq $shown) (Where-Is 'shown')
Copy-Item C:\t\home\.local\state\winmakase\logs\hypr-*.log $Out -ErrorAction SilentlyContinue; Stop-Process -Name riser -Force -ErrorAction SilentlyContinue
