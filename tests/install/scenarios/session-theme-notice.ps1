# A slow neighbour must not strand the user's Windows colours on stop.
# The gate checks both settings and a mode-only change against twelve slow windows.
# Wants a new Windows: a known accent and no settings sync.
# Must have run: winmakase-session, winmakase-hypr, quickshell, winmakase-omarchy
if (!(Test-Path C:\box\winmakase-test-machine.txt)) { throw 'NOT A RESULT: guest only' }
. C:\kit\rig\session-tools.ps1
. C:\t\install\session.ps1

# One responsive top-level window reads the settings *inside* the notice.
# Separate message loops let each slow recipient use its own timeout.
Add-Type -ReferencedAssemblies System.Windows.Forms @'
using System;
using Microsoft.Win32;
using System.Runtime.InteropServices;
using System.Threading;
using System.Windows.Forms;
public class ThemeNeighbour : NativeWindow {
  const string Windows = @"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\";
  static readonly ManualResetEvent release = new ManualResetEvent(false);
  static int ready, blocked, notices, expired;
  static string last;
  readonly bool slow;
  ThemeNeighbour(bool slow) { this.slow = slow; }
  public static int Ready { get { return Volatile.Read(ref ready); } }
  public static int Blocked { get { return Volatile.Read(ref blocked); } }
  public static int Notices { get { return Volatile.Read(ref notices); } }
  public static string Last { get { return Volatile.Read(ref last); } }
  public static int Expired { get { return Volatile.Read(ref expired); } }
  public static void Reset() { last = null; notices = 0; }
  public static void Hold() { Reset(); blocked = expired = 0; release.Reset(); }
  public static void Release() { release.Set(); }
  public static string Colours() {
    var key = Windows + @"Explorer\Accent";
    var palette = (byte[])Registry.GetValue(key, "AccentPalette", null);
    return Registry.GetValue(Windows + @"Themes\Personalize", "AppsUseLightTheme", null)
      + "/" + Registry.GetValue(key, "AccentColorMenu", null)
      + "/" + (palette == null ? "" : Convert.ToBase64String(palette));
  }
  public static void Open(bool slow) {
    var t = new Thread(() => {
      var window = new ThemeNeighbour(slow);
      window.CreateHandle(new CreateParams());
      Interlocked.Increment(ref ready);
      Application.Run();
      GC.KeepAlive(window);
    });
    t.IsBackground = true; t.SetApartmentState(ApartmentState.STA); t.Start();
  }
  protected override void WndProc(ref Message m) {
    if (m.Msg == 0x1A && m.LParam != IntPtr.Zero && Marshal.PtrToStringUni(m.LParam) == "ImmersiveColorSet") {
      if (slow) {
        Interlocked.Increment(ref blocked);
        if (!release.WaitOne(5000)) Interlocked.Increment(ref expired);
      } else {
        Volatile.Write(ref last, Colours());
        Interlocked.Increment(ref notices);
      }
    }
    base.WndProc(ref m);
  }
}
'@
# Windows itself sent two to four notices on an accent write in
# session-colour-witness-1230-071852, even with none of our programs running.
function Heard-Colours([string]$When, [string]$Expected) {
  $ms = Until 2 { [ThemeNeighbour]::Last -ceq $Expected }
  Check "a window heard both colours $When" ($ms -ge 0) "$([ThemeNeighbour]::Notices) notices"
}
function Check-Free([string]$What) {
  # The temporary copy of winmakase.exe does this before reinstalling
  # the same version. No such wait belongs to an ordinary stop.
  $wait = Say-To ('wait-for-colours "' + $app + '"')
  $free = $false
  try {
    $file = [IO.File]::Open("$app\cmds\winmakase-omarchy.exe", 'Open', 'Write', 'None')
    $file.Dispose()
    $free = $true
  } catch {}
  Check "setup can replace the commands after the notice ends ($What)" ($wait.code -eq 0 -and $free)
}
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
try {
  Lay-Out
  if (!(Test-Path $key)) { New-Item $key | Out-Null }
  Set-ItemProperty $key AppsUseLightTheme 1 -Type DWord
  $before = [ThemeNeighbour]::Colours()
  [ThemeNeighbour]::Open($false)
  Must 'set-up: the listener is there' ((Until 5 { [ThemeNeighbour]::Ready -eq 1 }) -ge 0)
  Start-It 'with light programs and a dark theme'
  $during = [ThemeNeighbour]::Colours()
  $accent = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Accent'
  $desk = Get-ItemProperty $accent
  Must 'set-up: both mode and accent changed' ((Look) -eq '0' -and $before.Substring(2) -cne $during.Substring(2))
  Heard-Colours 'on start' $during

  foreach ($i in 1..12) { [ThemeNeighbour]::Open($true) }
  Must 'set-up: twelve independent slow windows' ((Until 5 { [ThemeNeighbour]::Ready -eq 13 }) -ge 0)
  [ThemeNeighbour]::Reset()
  $r = Say-To 'stop'
  $expired = [ThemeNeighbour]::Expired
  [ThemeNeighbour]::Release()
  Check-Free 'both settings'
  $line = @(Logged 'give-back-mode:') | Select-Object -Last 1
  Must 'set-up: slow recipients got the message' ((Until 2 { [ThemeNeighbour]::Blocked -gt 0 }) -ge 0) "$([ThemeNeighbour]::Blocked) slow calls"
  Check 'stop returned before the slow windows answered' ($expired -eq 0) "$expired calls ran out of time"
  Check 'the keeper did not have to end give-back-mode' ($r.code -eq 0 -and $line -match 'give-back-mode: exit 0') "$line"
  Check 'both Windows settings are back after stop' ([ThemeNeighbour]::Colours() -ceq $before)
  Heard-Colours 'on stop' $before
  $left = @(Ours)
  Check 'no program of ours remains after stop' ($left.Count -eq 0 -and (Phase) -eq 'stopped') "$(Ids $left)"

  # On a desktop that already has the accent, Windows sends no colour notice.
  Set-ItemProperty $accent AccentPalette $desk.AccentPalette -Type Binary
  Set-ItemProperty $accent AccentColorMenu $desk.AccentColorMenu -Type DWord
  $light = [ThemeNeighbour]::Colours()
  Must 'set-up: just the mode differs' ($light.Substring(2) -ceq $during.Substring(2) -and (Look) -eq '1')
  [ThemeNeighbour]::Reset()
  Start-It 'with the same accent'
  Heard-Colours 'on a mode-only start' $during
  [ThemeNeighbour]::Hold()
  $r = Say-To 'stop'
  $expired = [ThemeNeighbour]::Expired
  Check-Free 'mode only'
  [ThemeNeighbour]::Release()
  Must 'set-up: slow recipients got the mode-only message' ((Until 2 { [ThemeNeighbour]::Blocked -gt 0 }) -ge 0)
  Check 'mode alone came back before the slow windows answered' ($r.code -eq 0 -and $expired -eq 0 -and [ThemeNeighbour]::Colours() -ceq $light)
  Heard-Colours 'on a mode-only stop' $light
  Check 'no helper remains after restoring mode alone' (@(Ours).Count -eq 0)
} finally {
  [ThemeNeighbour]::Release()
  Clean-Up
  if ($look -eq '') { Remove-ItemProperty $key AppsUseLightTheme -ErrorAction SilentlyContinue }
}
