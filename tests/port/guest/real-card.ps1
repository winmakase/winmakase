# No scenario of the gate, as no lane has a graphics card. Run by the tab that minds lane1, -Do wake, on her desktop once for each kit before it goes on lane3.
# What only a PC with a graphics card can show, on a real desktop with an installed kit that runs. It asks the shell and Hyprland's stand-in by their pipes,
# sends no key and clicks nothing. Windows PowerShell 5.1, as the user whose desktop it is.
#   -Do wake   the shell was started while the screen was off: the screen comes on, the clock goes on for two minutes, a workspace change and the menu show.
#              Before the mend (3cdeac2) all of it stood still on lane1, 25 December 2026 (LAB/laptop/lane1/frozen-0727).
#   -Do pace   how even the frames of Omarchy's own animations come: the menu, the light of the workspaces, a toast. The shell must have been started with
#              QT_LOGGING_RULES=qt.scenegraph.time.renderloop=true, and for the old way with QT_D3D_NO_VBLANK_THREAD=0 as well. winmakase-session passes neither, so there it takes
#              the measuring build (branch measure-frames, never shipped), which reads such lines from measure.txt beside quickshell.exe.
#   -Do eyes   is the screen on, and does a copy of it show what is on it? Exit 3 if not. Needs no shell.
#   -Do waits  asks each monitor of each graphics card five times to wait for its next refresh, as Qt's thread does, and says what comes back and after how long. Needs no shell.
param([ValidateSet('wake', 'pace', 'waits', 'eyes')][string]$Do = 'wake', [string]$Out, [string]$Cmds, [string]$Data = "$env:LOCALAPPDATA\Winmakase", [string]$Pipe, [string]$Log, [int]$Times = 10, [string]$Label = '')
$ErrorActionPreference = 'Stop'; New-Item -ItemType Directory -Force $Out | Out-Null
# Without -Cmds it is the kit whose shell runs, and our commands get what its session gives them. A lane says -Cmds and has all of it already.
if (-not $Cmds -and $Do -notin 'waits', 'eyes') {
  # Desk.cs has the same question, and this file goes to a PC alone. A process's own Path opens it with the right to read its memory.
  Add-Type 'using System; using System.Runtime.InteropServices; using System.Text; public static class Exe { [DllImport("kernel32")] static extern IntPtr OpenProcess(uint rights, bool inherit, int id); [DllImport("kernel32")] static extern bool CloseHandle(IntPtr h); [DllImport("kernel32", CharSet = CharSet.Unicode)] static extern bool QueryFullProcessImageNameW(IntPtr h, uint how, StringBuilder to, ref int size); public static string Of(int id) { var h = OpenProcess(0x1000, false, id); if (h == IntPtr.Zero) return ""; try { var n = 1024; var s = new StringBuilder(n); return QueryFullProcessImageNameW(h, 0, s, ref n) ? s.ToString() : ""; } finally { CloseHandle(h); } } }'
  $kit = @(Get-Process quickshell -ErrorAction SilentlyContinue | ForEach-Object { [Exe]::Of($_.Id) } | Where-Object { $_ -like '*\qs\bin\quickshell.exe' } | ForEach-Object { $_ -replace '\\qs\\bin\\quickshell\.exe$', '' } | Where-Object { Test-Path "$_\cmds\omarchy-shell.exe" } | Select-Object -Unique)
  if ($kit.Count -ne 1) { "NOT A RESULT: the shells of $($kit.Count) installed kits run here, and it takes one$(if ($kit) { ': ' + ($kit -join ', ') })"; exit 3 }
  $unix = { param($p) $p.Substring(2) -replace '\\', '/' }; $data1 = & $unix $Data; $Cmds = "$kit\cmds"; $env:PATH = "$kit\cmds;$kit\qs\bin;$env:PATH"; $env:USER = $env:USERNAME; $env:HOME = "$data1/home"
  $env:OMARCHY_PATH = "$(& $unix "$kit")/omarchy"; $env:XDG_RUNTIME_DIR = "$data1/run"; $env:XDG_STATE_HOME = "$data1/home/.local/state"; $env:XDG_CONFIG_HOME = "$data1/home/.config"; $env:WAYLAND_DISPLAY = 'wayland-1'; $env:HYPRLAND_INSTANCE_SIGNATURE = 'winmakase'
  Set-Location "$($Data.Substring(0, 2))\"
}
if (-not $Pipe) { $Pipe = $Data.Substring(3) + '\run\hypr\winmakase\.socket.sock' }; $Pipe = $Pipe -replace '^\\\\\.\\pipe\\', ''
Add-Type -ReferencedAssemblies System.Drawing @'
using System; using System.Drawing; using System.Runtime.InteropServices; using System.Threading;
public static class Card {
  delegate uint Told(IntPtr c, uint type, IntPtr setting); [StructLayout(LayoutKind.Sequential)] struct P { public Told Call; public IntPtr Ctx; }
  [DllImport("powrprof")] static extern uint PowerSettingRegisterNotification(ref Guid g, uint flags, ref P p, out IntPtr h);
  [DllImport("user32")] static extern bool SetProcessDPIAware(); [DllImport("user32")] public static extern int GetSystemMetrics(int i);
  [DllImport("user32")] static extern void mouse_event(uint f, int x, int y, uint d, UIntPtr e); [DllImport("kernel32")] static extern uint SetThreadExecutionState(uint f);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern bool EnumDisplaySettingsW(string d, int m, byte[] o);
  // The screen of this session as Windows says it: 0 off, 1 on, 2 dimmed.
  public static volatile int State = -1; static Told told; static P held;
  public static void Hear() { SetProcessDPIAware(); told = delegate(IntPtr c, uint t, IntPtr s) { if (s != IntPtr.Zero) State = Marshal.ReadInt32(s, 20); return 0; }; held = new P { Call = told }; var g = new Guid("2b84c20e-ad23-4ddf-93db-05ffbd7efca5"); IntPtr h; PowerSettingRegisterNotification(ref g, 2, ref held, out h); }
  public static void Wake() { SetThreadExecutionState(0x80000002); mouse_event(1, 1, 0, 0, UIntPtr.Zero); mouse_event(1, -1, 0, 0, UIntPtr.Zero); }
  public static int Rate() { var o = new byte[220]; BitConverter.GetBytes((short)220).CopyTo(o, 68); return EnumDisplaySettingsW(null, -1, o) ? BitConverter.ToInt32(o, 184) : 0; }
  public static Color[] Take(int x, int y, int w, int h, int step) {
    using (var b = new Bitmap(w, h)) { using (var g = Graphics.FromImage(b)) g.CopyFromScreen(x, y, 0, 0, b.Size); var all = new System.Collections.Generic.List<Color>(); for (var j = 0; j < h; j += step) for (var i = 0; i < w; i += step) all.Add(b.GetPixel(i, j)); return all.ToArray(); }
  }
  [DllImport("dxgi")] static extern int CreateDXGIFactory1(ref Guid id, out IntPtr f);
  delegate int Enum(IntPtr me, uint i, out IntPtr o); delegate int Desc(IntPtr me, byte[] d); delegate int Wait(IntPtr me); delegate uint Let(IntPtr me);
  static T Of<T>(IntPtr me, int slot) { return (T)(object)Marshal.GetDelegateForFunctionPointer(Marshal.ReadIntPtr(Marshal.ReadIntPtr(me), slot * IntPtr.Size), typeof(T)); }
  // The slots are those of dxgi.h: EnumAdapters1 12 of the factory, EnumOutputs 7 and GetDesc 8 of an adapter, GetDesc 7 and WaitForVBlank 10 of an output.
  public static string[] Waits() {
    var said = new System.Collections.Generic.List<string>(); var id = new Guid("770aae78-f26f-4dba-a829-253c83d1b387"); IntPtr f, a, o; var hr = CreateDXGIFactory1(ref id, out f); if (hr < 0) return new[] { "no factory: 0x" + hr.ToString("X8") };
    for (uint i = 0; Of<Enum>(f, 12)(f, i, out a) >= 0; i++) {
      var d = new byte[512]; Of<Desc>(a, 8)(a, d); var name = System.Text.Encoding.Unicode.GetString(d, 0, 256).TrimEnd('\0'); var outs = 0;
      for (uint j = 0; Of<Enum>(a, 7)(a, j, out o) >= 0; j++, outs++) {
        var p = new byte[256]; Of<Desc>(o, 7)(o, p); var line = name + ", " + System.Text.Encoding.Unicode.GetString(p, 0, 64).TrimEnd('\0') + " " + (BitConverter.ToInt32(p, 72) - BitConverter.ToInt32(p, 64)) + "x" + (BitConverter.ToInt32(p, 76) - BitConverter.ToInt32(p, 68)) + ":";
        for (var k = 0; k < 5; k++) { var c = System.Diagnostics.Stopwatch.StartNew(); hr = Of<Wait>(o, 10)(o); line += " 0x" + hr.ToString("X8") + " after " + c.Elapsed.TotalMilliseconds.ToString("0.00") + " ms;"; }
        said.Add(line); Of<Let>(o, 2)(o);
      }
      if (outs == 0) said.Add(name + ": no monitor"); Of<Let>(a, 2)(a);
    }
    Of<Let>(f, 2)(f); return said.ToArray();
  }
  // A small window of our own in the lower right corner, red and then green, and what a copy of the screen shows there. On a screen with no monitor behind it copies are black at times, whatever is drawn.
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr CreateWindowExW(uint ex, string c, string t, uint s, int x, int y, int w, int h, IntPtr p, IntPtr m, IntPtr i, IntPtr l);
  [DllImport("user32")] static extern bool DestroyWindow(IntPtr h); [DllImport("user32")] static extern IntPtr GetDC(IntPtr h); [DllImport("user32")] static extern int ReleaseDC(IntPtr h, IntPtr d); [DllImport("dwmapi")] static extern int DwmFlush();
  [DllImport("gdi32")] static extern IntPtr CreateSolidBrush(int c); [DllImport("gdi32")] static extern bool DeleteObject(IntPtr o); [DllImport("user32")] static extern int FillRect(IntPtr d, int[] r, IntPtr b);
  public static string Sees() {
    int x = GetSystemMetrics(0) - 48, y = GetSystemMetrics(1) - 48; var said = ""; var all = true;
    var h = CreateWindowExW(0x080000A8, "STATIC", "", 0x90000000, x, y, 24, 24, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero); if (h == IntPtr.Zero) return "no square of our own could be made";
    foreach (var c in new[] { Color.FromArgb(230, 20, 20), Color.FromArgb(20, 200, 20) }) {
      var clock = System.Diagnostics.Stopwatch.StartNew(); var got = Color.Black; var ok = false;
      do { var d = GetDC(h); var b = CreateSolidBrush(ColorTranslator.ToWin32(c)); FillRect(d, new[] { 0, 0, 24, 24 }, b); DeleteObject(b); ReleaseDC(h, d); DwmFlush(); got = Take(x + 12, y + 12, 1, 1, 1)[0]; ok = Unlike(new[] { got }, new[] { c }) == 0; } while (!ok && clock.ElapsedMilliseconds < 1000);
      all &= ok; said += (c.R > c.G ? "red" : "green") + " came out as " + got.R + "," + got.G + "," + got.B + " after " + clock.ElapsedMilliseconds + " ms; ";
    }
    DestroyWindow(h); return all ? "" : said;
  }
  // How many points are clearly not alike, and how many of them are not of the commonest colour.
  public static int Unlike(Color[] a, Color[] b) { var n = 0; for (var i = 0; i < Math.Min(a.Length, b.Length); i++) if (Math.Abs(a[i].R - b[i].R) > 24 || Math.Abs(a[i].G - b[i].G) > 24 || Math.Abs(a[i].B - b[i].B) > 24) n++; return n; }
}
'@
$lines = New-Object Collections.Generic.List[string]; $script:red = 0
function Say([string]$Text) { $t = "$((Get-Date).ToString('HH:mm:ss.fff')) $Text"; $lines.Add($t); $t; [IO.File]::WriteAllLines("$Out\$Do$Label.txt", $lines) }
function Judge([string]$Name, [bool]$Ok, [string]$Value) { if (-not $Ok) { $script:red++ }; Say "$(if ($Ok) { 'PASS' } else { 'FAIL' }) $Name$(": $Value")" }
# A question about the screen: asked while a copy shows our own square and Windows says the screen is on, and it counts only if both still hold afterwards. A black copy would else be "nothing drawn" or
# "it changed". Both are needed: on lane1 a copy went on showing the square with the screen off (LAB/laptop/lane1/eyes-1225).
function Blind { if ([Card]::State -ne 1) { "the screen is not on (display $([Card]::State))" } else { $no = [Card]::Sees(); if ($no) { "a copy of the screen doesn't show our own square: $no" } } }
function Seen([string]$Name, [scriptblock]$Question) {
  foreach ($try in 1..3) {
    [Card]::Wake(); $null = Wait-For 30 { -not (Blind) }; $answer = & $Question; $blind = Blind; if (-not $blind) { Judge $Name $answer[0] $answer[1]; return }
    Say "not counted, ${Name}: $($answer[1]), but $blind"
  }
  Say "NOT A RESULT: '$Name' could not be asked: $blind"; exit 3
}
function Wait-For([double]$Seconds, [scriptblock]$Is) { $clock = [Diagnostics.Stopwatch]::StartNew(); do { if (& $Is) { return [int]$clock.ElapsedMilliseconds }; Start-Sleep -Milliseconds 20 } while ($clock.Elapsed.TotalSeconds -lt $Seconds); -1 }
function Ask([string]$What) { $p = New-Object IO.Pipes.NamedPipeClientStream '.', $Pipe, 'InOut'; try { $p.Connect(3000); $b = [Text.Encoding]::UTF8.GetBytes($What); $p.Write($b, 0, $b.Length); $p.Flush(); (New-Object IO.StreamReader $p).ReadToEnd() } finally { $p.Dispose() } }
function Shell { & "$Cmds\omarchy-shell.exe" @args 2>&1 | Out-String }
function Active { [int](Ask 'j/activeworkspace' | ConvertFrom-Json).id }
function Go([int]$Id) { Ask "dispatch o.workspaces.focus($Id)" | Out-Null; if ((Active) -ne $Id) { Ask "dispatch workspace $Id" | Out-Null } }
function Menu { Ask 'dispatch hl.dsp.global("omarchy:menu.root")' | Out-Null }
[Card]::Hear(); $null = Wait-For 3 { [Card]::State -ge 0 }; $w = [Card]::GetSystemMetrics(0); $h = [Card]::GetSystemMetrics(1); $third = [int]($w / 3)
function Shot([string]$Name) { Add-Type -AssemblyName System.Drawing; $b = New-Object Drawing.Bitmap $w, $h; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $b.Save("$Out\$Name.png"); $g.Dispose(); $b.Dispose() }
function Clock { , [Card]::Take($third, 0, $third, 26, 1) }
function Spaces { , [Card]::Take(0, 0, [Math]::Min(400, $third), 26, 1) }
function Middle { , [Card]::Take([int]($w / 4), [int]($h / 4), [int]($w / 2), [int]($h / 2), 8) }
if ($Do -eq 'eyes') { $blind = Blind; Say "$(if ($blind) { $blind } else { 'the screen is on and a copy shows our own square, red and green' })"; exit $(if ($blind) { 3 } else { 0 }) }
if ($Do -eq 'waits') { Say "screen $w x $h at $([Card]::Rate()) Hz, display $([Card]::State) (0 off, 1 on)"; foreach ($l in [Card]::Waits()) { Say $l }; exit 0 }
Say "screen $w x $h at $([Card]::Rate()) Hz, display $([Card]::State) (0 off, 1 on); shell: $((Shell shell ping).Trim())"

if ($Do -eq 'wake') {
  if ([Card]::State -ne 0) { Say 'NOT A RESULT: the screen is on already, so nothing here is a start in the dark'; exit 3 }
  Shot 'dark'; [Card]::Wake(); $on = Wait-For 15 { [Card]::State -eq 1 }; if ($on -lt 0) { Say 'NOT A RESULT: the screen did not come on'; exit 3 }
  Start-Sleep -Milliseconds 1000; Shot 'on'; Say "the screen came on after $on ms"
  foreach ($round in 1, 2) {
    # From just after a minute's turn to just after the next: only the clock changes there.
    Seen "the clock goes on, minute $round" {
      $null = Wait-For 61 { (Get-Date).Second -eq 5 }; [Card]::Wake(); $was = Clock; $null = Wait-For 58 { (Get-Date).Second -eq 58 }; $null = Wait-For 5 { (Get-Date).Second -lt 5 }
      $ms = Wait-For 3 { [Card]::Unlike($was, (Clock)) -gt 4 }; @(($ms -ge 0), "$([Card]::Unlike($was, (Clock))) points changed, display $([Card]::State)")
    }
  }
  Seen 'the bar shows a change of the workspace' {
    $first = Active; $to = if ($first -eq 2) { 1 } else { 2 }; $was = Spaces; Go $to; $ms = Wait-For 3 { [Card]::Unlike($was, (Spaces)) -gt 4 }
    $now = Active; Go $first; @(($ms -ge 0 -and $now -eq $to), "from $first to $now, after $ms ms")
  }
  Start-Sleep -Milliseconds 700; $script:shown = $false; $script:before = $null
  Seen 'the menu shows' {
    $null = Shell shell hideAll; Start-Sleep -Milliseconds 700; $script:before = Middle; Menu; $ms = Wait-For 3 { [Card]::Unlike($script:before, (Middle)) -gt 200 }; Start-Sleep -Milliseconds 700; Shot 'menu'
    $script:shown = $ms -ge 0; @($script:shown, "after $ms ms, $([Card]::Unlike($script:before, (Middle))) of $($script:before.Length) points changed")
  }
  if (-not $script:shown) { $null = Shell shell hideAll; Say 'NOT ASKED and goes again: the menu never showed' }
  else { Seen 'and goes again' { $null = Shell shell hideAll; $ms = Wait-For 3 { [Card]::Unlike($script:before, (Middle)) -lt 200 }; @(($ms -ge 0), "after $ms ms") } }
  Shot 'end'; Say "$(if ($script:red) { "$script:red RED" } else { 'ALL GREEN' })"; exit [int]($script:red -gt 0)
}

# ---- pace ----
if (-not $Log) { $Log = (Get-ChildItem "$Data\run\quickshell\by-id" -Recurse -Filter log.log | Sort-Object LastWriteTime | Select-Object -Last 1).FullName }
if ([Card]::State -eq 0) { Say 'NOT A RESULT: the screen is off'; exit 3 }
$rate = [Card]::Rate(); if ($rate -lt 24) { $rate = 60 }; $period = 1000 / $rate; $script:at = 0
function New-Lines { $f = New-Object IO.FileStream $Log, 'Open', 'Read', 'ReadWrite, Delete'; try { $null = $f.Seek($script:at, 'Begin'); $r = New-Object IO.StreamReader $f; $t = $r.ReadToEnd(); $script:at = $f.Position; $t -split "`r?`n" } finally { $f.Dispose() } }
# Of the window that drew most in an animation: the times between its frames, without the first, which is the rest before it.
function Frames([string]$Name, [scriptblock]$Begin, [scriptblock]$End) {
  $all = @(); $count = @(); $stops = @(); foreach ($i in 1..$Times) {
    $null = New-Lines; & $Begin $i; Start-Sleep -Milliseconds 900; $per = @{}
    foreach ($l in New-Lines) { if ($l -match '\[window (\w+)\](?:\[render thread \w+\] syncAndRender: start, elapsed since last call: |\[gui thread\] syncAndRender: frame rendered in .*perWindowFrameDelta=)(\d+)') { if (-not $per[$Matches[1]]) { $per[$Matches[1]] = New-Object Collections.Generic.List[int] }; $per[$Matches[1]].Add([int]$Matches[2]) } }
    & $End $i; Start-Sleep -Milliseconds 700
    $most = $per.Values | Sort-Object Count | Select-Object -Last 1; if ($most) { $these = @($most | Select-Object -Skip 1); $all += @($these | Where-Object { $_ -lt 200 }); $stops += @($these | Where-Object { $_ -ge 200 }); $count += $these.Count } else { $count += 0 }
  }
  if ($all.Count -lt 3) { Say "NOT A RESULT: ${Name}: $($all.Count) frames in the log; was the shell started with the rule?"; $script:red++; return }
  if ($stops) { Say "${Name}: stood still for 200 ms or more $($stops.Count) times within 0.9 s: $($stops -join ', ') ms. Not in the numbers below: something else may have drawn in the same window later" }
  $s = @($all | Sort-Object); $lost = 0; foreach ($t in $all) { $lost += [Math]::Max(0, [Math]::Round($t / $period) - 1) }
  Say ("{0}: {1} times, {2} frames each in the middle; between two frames {3} ms in the middle, 95 of 100 within {4}, worst {5}; {6} of {7} refreshes missed ({8:0.0} %)" -f $Name, $Times, (@($count | Sort-Object)[[int]($count.Count / 2)]), $s[[int]($s.Count / 2)], $s[[int][Math]::Floor(($s.Count - 1) * 0.95)], $s[-1], $lost, ($all.Count + $lost), (100 * $lost / ($all.Count + $lost)))
  [IO.File]::WriteAllText("$Out\pace$Label-$($Name -replace '\W+', '-').txt", ($all -join ' '))
}
Say "one refresh is $([Math]::Round($period, 2)) ms; log $Log"
$first = Active
Frames 'the menu opens' { Menu } { $null = Shell shell hideAll }
Frames 'the light of the workspaces moves' { param($i) Go (1 + $i % 2) } { }
Go $first
Frames 'a toast slides in' { param($i) & "$Cmds\notify-send.exe" "Pace $i" 'a test' | Out-Null } { }
Shot "pace$Label"; exit [int]($script:red -gt 0)
