# Omarchy's keys that do not work here yet: each says so on a card. Those that start something of Windows' are in cmds-windows-has. Alt+Print Screen records, unless another program has it. Alt, Alt+Shift and Shift with the play key, and the menu's row that closes all windows.
# Red means: a key of Omarchy's does nothing and says nothing (fourteen and before), two programs answer to one press of Alt+Print Screen, or a play key reaches the wrong player.
# Runs once: each step waits for what the card, the player or the command itself says.
# Must have run: quickshell, winmakase-hypr
. C:\t\hypr\tools.ps1
. C:\kit\rig\ledger.ps1
$super = 0x5B; $ctrl = 0xA2; $alt = 0xA4; $shift = 0xA0; $work = 'C:\work'; $null = New-Item -ItemType Directory -Force $work
$meta = "$env:SystemRoot\System32\WinMetadata"; $net = "$env:SystemRoot\Microsoft.NET\Framework64\v4.0.30319"
# Two players, as Windows knows them from Spotify or a browser. Each writes down what Windows tells it.
[IO.File]::WriteAllText("$work\player.cs", @'
using System; using System.IO; using System.Threading; using Windows.Media; using Windows.Media.Playback;
static class Player {
  static void Main(string[] a) {
    var p = new MediaPlayer(); p.CommandManager.IsEnabled = false; var s = p.SystemMediaTransportControls; int track = 1; object one = new object();
    s.IsEnabled = s.IsPlayEnabled = s.IsPauseEnabled = s.IsNextEnabled = s.IsPreviousEnabled = true;
    Action say = delegate { var d = s.DisplayUpdater; d.Type = MediaPlaybackType.Music; d.MusicProperties.Title = a[0] + " " + track; d.MusicProperties.Artist = "Nobody"; d.Update(); };
    s.ButtonPressed += (o, e) => { lock (one) {
      if (e.Button == SystemMediaTransportControlsButton.Next) { track++; say(); } if (e.Button == SystemMediaTransportControlsButton.Previous) { track--; say(); }
      if (e.Button == SystemMediaTransportControlsButton.Play) s.PlaybackStatus = MediaPlaybackStatus.Playing; if (e.Button == SystemMediaTransportControlsButton.Pause) s.PlaybackStatus = MediaPlaybackStatus.Paused;
      File.AppendAllText(@"C:\work\" + a[0] + ".txt", e.Button + "\n"); } };
    say(); s.PlaybackStatus = a[1] == "plays" ? MediaPlaybackStatus.Playing : MediaPlaybackStatus.Paused;
    File.WriteAllText(@"C:\work\" + a[0] + ".txt", "ready\n"); Thread.Sleep(Timeout.Infinite);
  }
}
'@)
$said = & "$net\csc.exe" /nologo /target:winexe /out:$work\alpha.exe /r:$meta\Windows.Media.winmd /r:$meta\Windows.Foundation.winmd /r:$net\System.Runtime.dll /r:$net\System.Runtime.WindowsRuntime.dll /r:$net\System.Runtime.InteropServices.WindowsRuntime.dll $work\player.cs 2>&1 | Out-String
Must 'set-up: the player is made' (Test-Path "$work\alpha.exe") $said; Copy-Item "$work\alpha.exe" "$work\beta.exe"
# A screenshot program, as far as Windows can tell: it has asked for Alt+Print Screen, and counts how often it is told of it.
Add-Type @'
using System; using System.Runtime.InteropServices; using System.Threading;
public static class Shooter {
  [DllImport("user32", SetLastError = true)] static extern bool RegisterHotKey(IntPtr h, int id, uint mods, uint vk);
  [DllImport("user32")] static extern int GetMessageW(byte[] m, IntPtr h, uint from, uint to);
  public static int Heard; public static string Has = "";
  public static void Start() { var t = new Thread(() => { Has = RegisterHotKey(IntPtr.Zero, 1, 1, 0x2C) ? "yes" : "no, error " + Marshal.GetLastWin32Error(); var m = new byte[64]; while (GetMessageW(m, IntPtr.Zero, 0, 0) > 0) if (BitConverter.ToUInt32(m, 8) == 0x312) Heard++; }); t.IsBackground = true; t.Start(); }
}
'@
function Shows([string]$Text) { @(Texts (See).windows) -contains $Text }
function Said { "$(@(Texts (See).windows | Select-Object -First 6) -join ' | ')" }
function Heard([string]$Who) { @("$(Still "$work\$Who.txt")".Trim() -split '\r?\n' | Select-Object -Skip 1) }
# What the test has Windows open is the test's to end.
$tools = 'SnippingTool', 'ScreenClippingHost', 'SystemSettings'
function Recorder { @(Get-Process SnippingTool, ScreenClippingHost -ErrorAction Ignore | ForEach-Object { $_.Id }) }
function End-Tools { Get-Process $tools -ErrorAction Ignore | Where-Object { $_.Id -notin $before } | Stop-Process -Force -ErrorAction Ignore; $null = Until 5 { -not @(Get-Process $tools -ErrorAction Ignore | Where-Object { $_.Id -notin $before }) } }

Check-Omarchy 'before'; Open-Ledger; Remove-Item Env:WINMAKASE_OMARCHY_DRY_RUN # it is for reading the shell's texts here, and what is asked for is to happen
$before = @(Get-Process $tools -ErrorAction Ignore | ForEach-Object { $_.Id }); Plain-Wallpaper; Limit 'the shell answers' (Start-Shell) 30000
$made = @()
try {
  # ---- The cards ----
  foreach ($k in @('Super+Ctrl+F', @($super, $ctrl, 0x46), 'The window stays as it is'), @('Super+Ctrl+Period', @($super, $ctrl, 0xBE), 'Nothing was converted'), @('Super+Alt+[', @($super, $alt, 0xDB), 'There is no webcam picture'), @('Super+Alt+]', @($super, $alt, 0xDD), 'There is no webcam picture')) {
    Chord ([int[]]$k[1]); $ms = Until 6 { Shows $k[2] }; Check "$($k[0]) says it on a card" ($ms -ge 0) "$(if ($ms -ge 0) { "'$($k[2])' after $ms ms" } else { "nothing; the shell shows: $(Said)" })"
    if ($k[0] -eq 'Super+Ctrl+F') { Shot "card-$($k[1][2])" }
    & C:\t\cmds\omarchy-notification-dismiss.exe $k[2] | Out-Null; $null = Until 5 { -not (Shows $k[2]) }
  }

  # ---- Alt+Print Screen ----
  Chord ([int[]]@($alt, 0x2C)); $ms = Until 20 { Recorder | Where-Object { $_ -notin $before } }; Pause 1500 'it has drawn itself, for the picture'; Shot 'recorder'
  Check 'Alt+Print Screen opens Windows'' recorder' ($ms -ge 0) "Snipping Tool runs after $ms ms"; End-Tools
  [Shooter]::Start(); $null = Until 5 { [Shooter]::Has }; Must 'set-up: a screenshot program has the key' ([Shooter]::Has -eq 'yes') ([Shooter]::Has)
  $from = Get-Date; Chord ([int[]]@($alt, 0x2C)); $ms = Until 6 { [Shooter]::Heard }
  $done = Until 6 { @(Starts $from | Where-Object { $_.line -match 'winmakase-omarchy(\.exe)?"? record' -and $null -ne $_.code }) }; $opens = @(Starts $from | Where-Object { $_.exe -match 'SnippingTool|ScreenClipping' })
  Check 'a screenshot program that has the key hears it, once' ([Shooter]::Heard -eq 1) "$([Shooter]::Heard) times, after $ms ms"
  Check 'and then ours opens nothing' ($done -ge 0 -and -not $opens) "our command $(if ($done -ge 0) { "ended, seen after $done ms" } else { 'was not seen to run' }), and $($opens.Count) starts of Snipping Tool"

  # ---- The play key ----
  $made += Start-Process "$work\alpha.exe" 'alpha', 'plays' -PassThru; $ms = Until 20 { Test-Path "$work\alpha.txt" }; Must 'set-up: the first player runs' ($ms -ge 0) "after $ms ms"
  $made += Start-Process "$work\beta.exe" 'beta', 'waits' -PassThru; $ms = Until 20 { Test-Path "$work\beta.txt" }; Must 'set-up: and the second' ($ms -ge 0) "after $ms ms"
  $ms = Until 15 { "$(Ipc media status)" -match 'alpha' }; Check 'set-up: the shell knows who plays' ($ms -ge 0) "after $ms ms: $("$(Ipc media status)".Trim())"
  foreach ($k in @('Alt+Play goes to the next track', @($alt, 0xB3), 'Next', ''), @('Alt+Shift+Play to the one before', @($alt, $shift, 0xB3), 'Previous', ''), @('Shift+Play has the other player play', @($shift, 0xB3), 'Pause', 'Play'), @('and once more the first', @($shift, 0xB3), 'Play', 'Pause')) {
    $a = @(Heard 'alpha').Count; $b = @(Heard 'beta').Count; Chord ([int[]]$k[1]); $want = $k[2] + '/' + $k[3]
    $ms = Until 5 { $script:got = "$(@(Heard 'alpha' | Select-Object -Skip $a) -join ' ')/$(@(Heard 'beta' | Select-Object -Skip $b) -join ' ')"; $got -eq $want }
    if ($ms -ge 0) { Pause 500 'a second answer to the same press would come now'; $script:got = "$(@(Heard 'alpha' | Select-Object -Skip $a) -join ' ')/$(@(Heard 'beta' | Select-Object -Skip $b) -join ' ')" }
    Check $k[0] ($got -eq $want) "the first heard '$($got.Split('/')[0])', the second '$($got.Split('/')[1])', after $ms ms"
  }

  # ---- Close all windows ----
  Open-Demo 'one' 'SteelBlue'; Hypr-Do 'hl.dsp.focus({ workspace = "2" })'; Open-Demo 'two' 'IndianRed'; $n = @(Get-Process demo -ErrorAction Ignore).Count; Must 'set-up: two windows on two workspaces' ($n -eq 2) "$n"
  Chord ([int[]]@($super, 0x1B)); $ms = Until 6 { Shows 'Close All Windows' }; Check 'the System menu has the row' ($ms -ge 0) "after $ms ms: $(Said)"; Shot 'system-menu'
  if ($ms -ge 0) { Keys 'close all'; Pause 400 'the menu has found it'; Shot 'found'; Chord ([int[]]@(, 13)); $ms = Until 10 { -not (Get-Process demo -ErrorAction Ignore) }; Check 'and it closes every window, on the other workspace too' ($ms -ge 0) "$(@(Get-Process demo -ErrorAction Ignore).Count) of 2 left after $ms ms" }
} finally { $made | Stop-Process -Force -ErrorAction SilentlyContinue; Close-Demos; End-Tools }
Check 'the shell still runs' (Shell-Alive); Check-Omarchy 'after'
