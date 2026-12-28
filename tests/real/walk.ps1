<#
.SYNOPSIS
A window goes from monitor to monitor on a real PC, by our chords and by hand, while our session comes and goes twice. In a kit's gate it is the line "port: walk from lane1-desk".
.DESCRIPTION
Whoever looks after that PC starts it there, in Windows PowerShell on that desktop, without an administrator's rights, when nobody sits at it. The kit has to be installed there. This installs nothing and sets nothing.
It ends our session if one runs, by the kit's own command, and opens one window of its own on the monitor on the left. The session comes, and Super+Shift+Ctrl with an arrow takes the window along to the last monitor and
back. The session ends, the window is put on the last monitor as a hand would, and the session comes and ends once more. At last it is started again if it ran before.
It alone catches a start that takes a window away from the monitor where somebody has put it, and a window that our chords lose between two real monitors: in every lane the monitors are parts of one screen.
The first real key, click or movement of the mouse ends it, and that is NO RESULT and no red. Of somebody's own windows it says the class, and only of one that is not as it was.
.EXAMPLE
powershell.exe -ExecutionPolicy Bypass -File tests/real/walk.ps1 -Zip <the kit> -Out <LAB>/out/real/<the first 16 of its SHA-256>/walk/1225-0830 -Place lane1-desk -By 'the laptop tab'
#>
param([Parameter(Mandatory)][string]$Zip, [Parameter(Mandatory)][string]$Out, [Parameter(Mandatory)][string]$Place, [Parameter(Mandatory)][string]$By, [string]$Local = $env:LOCALAPPDATA) # where it is installed. Another place only to try this in a Sandbox
$ErrorActionPreference = 'Stop'; . "$PSScriptRoot/result.ps1"; . "$PSScriptRoot/ground.ps1"; . "$PSScriptRoot/left.ps1"; if (Test-Path "$Out/result.json") { throw "$Out has a result already: every run gets a new folder" }
$began = [Diagnostics.Stopwatch]::StartNew(); $none = ''; $mouse = $null; $own = $false; $ran = $null
Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing @'
using System; using System.Drawing; using System.Runtime.InteropServices; using System.Threading; using System.Windows.Forms;
// The window that is taken along, on a thread of its own.
public static class Mine {
  [DllImport("user32")] static extern bool ShowWindow(IntPtr h, int how); [DllImport("user32")] static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int hh, uint how);
  static Form f; public static long Handle;
  public static void Open(Rectangle on) {
    var ready = new ManualResetEvent(false);
    var t = new Thread(delegate() { f = new Form { Text = "A test of Winmakase", Size = new Size(640, 400), StartPosition = FormStartPosition.Manual, Location = new Point(on.X + on.Width / 4, on.Y + on.Height / 4), BackColor = Color.SteelBlue, TopMost = true };
      f.MouseDown += delegate { f.TopMost = false; }; // Windows hides the first window of a program that was started hidden. The second time it is shown.
      f.Shown += delegate { Handle = f.Handle.ToInt64(); ShowWindow(f.Handle, 1); ready.Set(); }; Application.Run(f); });
    t.IsBackground = true; t.SetApartmentState(ApartmentState.STA); t.Start(); ready.WaitOne(10000);
  }
  public static bool Put(Rectangle on) { return SetWindowPos(new IntPtr(Handle), IntPtr.Zero, on.X + on.Width / 4, on.Y + on.Height / 4, 640, 400, 0x14); }
  public static void Close() { if (f != null && !f.IsDisposed) f.Invoke(new Action(f.Close)); }
}
'@
function In-Front { $w = [Desk]::Describe([Desk]::GetForegroundWindow()); if ($w.Process -eq $PID) { 'mine' } elseif ($w.Process -in (Ours) -or $w.Class -in 'Progman', 'WorkerW', 'Shell_TrayWnd', '') { 'nobody' } else { 'another' } }
# On which monitor the middle of its window is, counted from the left.
function On-Which { $w = [Desk]::Describe([IntPtr][Mine]::Handle); $x = [int]($w.X + $w.W / 2); $y = [int]($w.Y + $w.H / 2); 1 + [array]::IndexOf(@($all | ForEach-Object { $_.Contains($x, $y) }), $true) }
function At { $w = [Desk]::Describe([IntPtr][Mine]::Handle); "$($w.W)x$($w.H) at $($w.X),$($w.Y), monitor $(On-Which) of $($all.Count)" }
# An arrow, and the monitor where the window has to be then. Nothing is pressed while a window of somebody's is in front.
function Take([int]$Key, [int]$To) { Untouched; if ((In-Front) -ne 'mine') { throw "STOPPED: its own window is not in front, but $(In-Front), so nothing was pressed" }; [Desk]::Chord(@(0x5B, 0xA0, 0xA2, $Key)); $ms = Until 5 { (On-Which) -eq $To -and (In-Front) -eq 'mine' }; [pscustomobject]@{ Good = $ms -ge 0; Said = "$To after $ms ms" }; $null = Until 0.5 { $false } }
function Come { Kit 'start'; $ms = Until 100 { (Phase) -eq 'running' }; Check "the session comes$again" ($ms -ge 0) "$ms ms, $(Phase)"; if ($ms -lt 0) { throw 'it ends here' }; $null = Until 3 { $false } }
# Beside it our programs run, our bar takes its space, and Windows' own taskbars are hidden. After it all has to be as it was.
function Same([string]$When) { $not = @($PID) + $(if ($When -eq 'beside it') { Ours }); $behind = @(Left-Behind $desk (Desk-Now $not) | Where-Object { $When -ne 'beside it' -or $_ -notmatch '^(monitors:|programs:|windows: Shell_(Secondary)?TrayWnd )' }); Check "all else is as it was, $When$again" ($behind.Count -eq 0) ($behind -join ' | ') }

try {
  # ---- The ground ----
  $app = Installed; if (-not [Somebody]::Watch()) { throw "STOPPED: it can't see whether somebody touches the PC" }; $null = Until 2 { $false }
  $ran = (Phase) -eq 'running'; if ((End-Session) -lt 0) { Check 'the session that ran ends' $false (Phase); throw 'it ends here' }; $null = Until 2 { $false }
  $left = @(Let-Go); $all = @([Behind]::Monitors() | ForEach-Object { $_[0] }); $desk = Desk-Now @($PID); $again = ''
  Check 'the PC has more than one monitor' ($all.Count -gt 1) "$($desk.Monitors)$(if ($left.Count) { ". The keys $($left -join ' and ') were down from a session before, and have been let go" })"
  $mouse = [Windows.Forms.Cursor]::Position; [Mine]::Open($all[0]); $own = $true

  # ---- By our chords ----
  Come; Same 'beside it'; $w = [Desk]::Describe([IntPtr][Mine]::Handle); $x = [int]($w.X + $w.W / 2); $y = [int]($w.Y + $w.H / 2); $null = [Desk]::SetCursorPos($x, $y); $null = Until 0.4 { $false }
  $at = [Desk]::At($x, $y); if ($at.Process -ne $PID) { throw "STOPPED: its own window is not what a click there would reach, but one of $($at.Class)" }
  [Desk]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [Desk]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); if ((Until 3 { (In-Front) -eq 'mine' }) -lt 0) { throw "STOPPED: its own window does not come to the front by a click, but $(In-Front)" }
  $went = @(for ($i = 2; $i -le $all.Count; $i++) { Take 0x27 $i }) + @(for ($i = $all.Count - 1; $i -ge 1; $i--) { Take 0x25 $i })
  Check 'Super+Shift+Ctrl and an arrow takes the window from monitor to monitor, to the last and back' (@($went | Where-Object { -not $_.Good }).Count -eq 0) "$(@($went | ForEach-Object Said) -join ', '); $(At)"
  Same 'beside it'; $ms = End-Session; Check 'the session ends' ($ms -ge 0) "$ms ms, $(Phase)"; $null = Until 3 { $false }; Same 'after it'

  # ---- By hand, while nothing of ours runs ----
  $again = ', the second time'; $null = [Mine]::Put($all[-1]); $null = Until 0.5 { $false }; $to = At; Come; Check 'a start leaves the window on the monitor where a hand has put it' ((On-Which) -eq $all.Count) "$(At), was $to"
  Same 'beside it'; $ms = End-Session; Check 'the session ends, the second time' ($ms -ge 0) "$ms ms, $(Phase)"; $null = Until 3 { $false }; Same 'after it'
} catch {
  if ("$_" -match '^STOPPED') { $none = "$_" } elseif ("$_" -ne 'it ends here') { $none = "the script itself stopped: $_, line $($_.InvocationInfo.ScriptLineNumber)" }
} finally {
  if ($own) { try { [Mine]::Close() } catch { } }; if ($mouse -and -not [Somebody]::Did) { $null = [Desk]::SetCursorPos($mouse.X, $mouse.Y) }
  if ($null -ne $ran) { $end = End-Session; if ($ran) { Kit 'start' }; "our session: $(if ($end -lt 0) { 'DID NOT END; ' })$(if ($ran) { 'started again, as it ran before' } else { 'ended, as it did not run before' })" | Out-Host }
}
$code = Write-Real $Out $Zip $Place $checks '' $none ([int]$began.Elapsed.TotalSeconds) $PSCommandPath $By; "$(@('green', 'RED', '', "NOT A RESULT: $none")[$code]), $Out"; exit $code
