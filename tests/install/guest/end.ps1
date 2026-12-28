# Restarting Windows with an app in the way that says no, so that it is called off. Dot-sourced after session.ps1.
# If that app doesn't hold, the Sandbox goes down with everything in it. And if it does, the Sandbox has no display afterwards and takes
# no second restart. So whatever restarts that way does it once, at its very end.
Add-Type -Namespace Win -Name Metric -MemberDefinition '[DllImport("user32.dll")] public static extern int GetSystemMetrics(int i); [DllImport("kernel32.dll", SetLastError = true)] public static extern bool SetProcessShutdownParameters(uint level, uint flags);'
function Ending { [Win.Metric]::GetSystemMetrics(0x2000) -ne 0 }
# It writes down when it was asked, and what became of it. A program with a lower level is asked later.
function Make-No {
  Add-Type -OutputAssembly C:\old\no.exe -OutputType WindowsApplication -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition @'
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
  [STAThread] static void Main(string[] a) { file = a[0]; SetProcessShutdownParameters(Convert.ToUInt32(a[1], 16), 0); Application.Run(new No { Text = "Not saved", Width = 400, Height = 200 }); }
}
'@
}
# When an app says no, Windows still ends every other one that it asked together with it. So the windows to look at belong to programs
# that are asked after the one that says no, which is never.
function Open-Lasting([int]$Count) {
  $first = @($mine | Where-Object { $_ }).Count; if (-not $first) { $script:mine = @() }
  foreach ($i in 1..$Count) { $p = Start-Process C:\old\no.exe "C:\old\lasts-$($first + $i).txt 0x101" -PassThru; Until 15 { $p.Refresh(); $p.MainWindowHandle -ne 0 } | Out-Null; $script:mine += [long]$p.MainWindowHandle }
  Check "windows that outlast an app's no are open: $($first + $Count)" (@($mine | Where-Object { $_ }).Count -eq $first + $Count) "$mine"
  if (-not $edges) { $script:edges = Edges; $script:bar = [Outside]::Taskbar(); Shot 'before' }
}
function Start-No([string]$Level) { $script:said = "C:\old\no-$Level.txt"; $p = Start-Process C:\old\no.exe "$said $Level" -PassThru; if ((Until 15 { Test-Path $said }) -lt 0) { Check "the app that says no is up, at $Level" $false | Out-Host }; $p }
function Named-Ids([string]$Names) { Ids (@(Ours) | Where-Object { $_.Name -match "^($Names)$" }) }
# As from Omarchy's own menu.
function Restart-It { [Desk]::Request($hyprPipe, 'dispatch hl.dsp.exec_cmd(''omarchy-system reboot'')') | Out-Null; Watch-End }
# Who of ours is there, by name and id, whenever that changes, from now until Windows has called it off and a while longer.
function Watch-End([int]$Seconds = 150, [int]$After = 20) {
  $began = [DateTime]::UtcNow; $last = ''; $log = @(); $seen = $false; $over = $null
  while (([DateTime]::UtcNow - $began).TotalSeconds -lt $Seconds) {
    $e = Ending; $seen = $seen -or $e; $now = "$(if ($e) { 'ending' } else { 'staying' }): $(Main-Ids)"; if ($now -ne $last) { $log += "$([int]([DateTime]::UtcNow - $began).TotalMilliseconds) ms $now"; $last = $now }
    if ($seen -and -not $e) { if (-not $over) { $over = [DateTime]::UtcNow }; if (([DateTime]::UtcNow - $over).TotalSeconds -gt $After -or ((Phase) -eq 'running' -and ([DateTime]::UtcNow - $over).TotalSeconds -gt 8)) { break } }; Pause 40 'it looks this often'
  }
  [IO.File]::AppendAllLines("$Out\end.txt", [string[]]$log); $heard = @(Get-Content $said | ForEach-Object { $t, $w = $_ -split ' ', 2; [pscustomobject]@{ ms = [int](([long]$t - $began.Ticks) / 10000); what = $w } })
  Note 'what became of ours' ($log -join '; ') | Out-Host; Note 'what the app heard' (($heard | ForEach-Object { "$($_.ms) ms $($_.what)" }) -join '; ') | Out-Host
  [pscustomobject]@{ seen = $seen; over = [bool]$over; log = $log; heard = $heard; began = $began }
}
