# What the hypr scenarios share: real key events, a listener on the event socket, windows to move about.
Add-Type @'
using System; using System.Collections.Generic; using System.IO; using System.Runtime.InteropServices; using System.Text; using System.Threading; using Microsoft.Win32.SafeHandles;
public static class Hyp {
  [StructLayout(LayoutKind.Sequential)] struct KI { public ushort vk, scan; public uint flags, time; public UIntPtr extra; }
  [StructLayout(LayoutKind.Explicit, Size = 40)] struct IN { [FieldOffset(0)] public uint type; [FieldOffset(8)] public KI k; }
  [DllImport("user32", SetLastError = true)] static extern uint SendInput(uint n, IN[] i, int size);
  [DllImport("user32")] static extern uint MapVirtualKeyW(uint c, uint t);
  [DllImport("user32")] public static extern short GetAsyncKeyState(int k);
  [DllImport("user32")] public static extern short GetKeyState(int k);
  [DllImport("dwmapi")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int n);
  [DllImport("kernel32", CharSet = CharSet.Unicode, SetLastError = true)] static extern SafeFileHandle CreateFileW(string n, uint a, uint s, IntPtr p, uint d, uint f, IntPtr t);
  // As a keyboard sends it: a scan code with its key, through every hook on the machine.
  public static void Key(int vk, bool down) { Send(Make(vk, down)); }
  static IN Make(int vk, bool down) {
    bool ext = (vk >= 0x21 && vk <= 0x28) || vk == 0x2E || vk == 0x5B || vk == 0x5C || vk == 0xA3 || vk == 0xA5;
    return new IN { type = 1, k = new KI { vk = (ushort)vk, scan = (ushort)MapVirtualKeyW((uint)vk, 0), flags = (down ? 0u : 2u) | (ext ? 1u : 0u) } };
  }
  static void Send(params IN[] i) { if (SendInput((uint)i.Length, i, 40) != i.Length) throw new Exception("SendInput " + Marshal.GetLastWin32Error()); }
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr SendMessageW(IntPtr h, uint m, IntPtr w, StringBuilder s);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32")] static extern IntPtr GetWindow(IntPtr h, uint c);
  // What stands in a window's text box.
  public static string Text(long window) {
    for (var h = GetWindow(new IntPtr(window), 5); h != IntPtr.Zero; h = GetWindow(h, 2)) {
      var c = new StringBuilder(200); GetClassNameW(h, c, 200); if (c.ToString().IndexOf("EDIT", StringComparison.OrdinalIgnoreCase) < 0) continue;
      var t = new StringBuilder(500); SendMessageW(h, 13, new IntPtr(500), t); return t.ToString();
    }
    return "(no text box)";
  }
  [DllImport("user32")] static extern IntPtr GetForegroundWindow();
  // Super and a key, let go at once, then a letter this many ms after the key went down. Meanwhile another thread watches
  // which windows come to the front. With 0 all of it is one piece of input, so that the letter is typed before anyone can act
  // on the chord. The letter's time, then pairs of window and time, in microseconds from the key.
  public static long[] ChordThenLetter(int[] mods, int key, int letter, double after, int watch) {
    var seen = new List<long>(); var last = GetForegroundWindow(); var w = new System.Diagnostics.Stopwatch(); var us = 1e6 / System.Diagnostics.Stopwatch.Frequency;
    var t = new Thread(delegate() {
      Thread.VolatileWrite(ref go, 1);
      while (w.ElapsedMilliseconds < watch) { var now = GetForegroundWindow(); if (now != last) { last = now; lock (seen) { seen.Add(now.ToInt64()); seen.Add((long)(w.ElapsedTicks * us)); } } if (w.ElapsedMilliseconds > 60) Thread.Sleep(1); else Thread.SpinWait(200); }
    });
    go = 0; t.Start(); while (Thread.VolatileRead(ref go) == 0) Thread.Sleep(0);
    foreach (var m in mods) { Key(m, true); Thread.Sleep(15); }
    var chord = new List<IN> { Make(key, true), Make(key, false) }; for (int i = mods.Length; i-- > 0; ) chord.Add(Make(mods[i], false));
    if (after == 0) { chord.Add(Make(letter, true)); chord.Add(Make(letter, false)); }
    var all = chord.ToArray(); w.Start(); Send(all); while (w.Elapsed.TotalMilliseconds < after) Thread.SpinWait(20);
    var typed = after == 0 ? 0 : (long)(w.ElapsedTicks * us); if (after > 0) { Key(letter, true); Key(letter, false); } t.Join();
    seen.Insert(0, typed); return seen.ToArray();
  }
  static int go;
  public static bool Cloaked(long h) { int v; DwmGetWindowAttribute(new IntPtr(h), 14, out v, 4); return v != 0; }
  static List<string> lines = new List<string>();
  public static bool Listen(string pipe) {
    var h = CreateFileW("\\\\.\\pipe\\" + pipe, 0x80000000u, 0, IntPtr.Zero, 3, 0, IntPtr.Zero); if (h.IsInvalid) return false;
    var t = new Thread(delegate() { try { using (var r = new StreamReader(new FileStream(h, FileAccess.Read, 1))) { string l; while ((l = r.ReadLine()) != null) lock (lines) lines.Add(DateTime.Now.ToString("HH:mm:ss.fff ") + l); } } catch (IOException) { } lock (lines) lines.Add("closed"); });
    t.IsBackground = true; t.Start(); return true;
  }
  public static int Count() { lock (lines) return lines.Count; }
  public static string[] Since(int n) { lock (lines) return lines.GetRange(n, lines.Count - n).ToArray(); }
}
'@
# Which key Super is, this line knows and no test.
$vk = @{ Super = 0x5B; Win = 0x5B; Shift = 0xA0; Ctrl = 0xA2; Alt = 0xA4; Left = 0x25; Up = 0x26; Right = 0x27; Down = 0x28; Space = 0x20; Esc = 0x1B; Tab = 9; Enter = 13; Minus = 0xBD }
# One letter or digit, F1 to F24, or a name from there. Any other name typed its first letter until 27 December, so 'Escape' was an E and 'Win+F8' was Win+F.
function Code([string]$Name) { if ($vk.ContainsKey($Name)) { $vk[$Name] } elseif ($Name -match '^F(\d{1,2})$') { 0x6F + [int]$Matches[1] } elseif ($Name.Length -eq 1) { [int][char]$Name.ToUpper()[0] } else { throw "NOT A RESULT: nobody here knows a key '$Name'" } }
# Press 'Super+Shift+2': down in order, up in reverse, at a fast typist's pace.
$pressed = @{} # Every chord, as the profile log names it, and how often.
function Pressed([string]$Chord) {
  $parts = $Chord.ToUpper().Split('+'); if ($parts.Count -lt 2 -or $parts[0] -ne 'SUPER') { return }
  $name = (@('SUPER', 'CTRL', 'ALT', 'SHIFT' | Where-Object { $_ -in $parts }) + $parts[-1]) -join '+'; $pressed[$name] = 1 + $pressed[$name]
}
function Press([string]$Chord) {
  if ($Chord -eq 'Super+L') { throw 'Windows locks this machine at Super+L whatever we do, and nobody can sign in here again' }
  Pressed $Chord
  $keys = @($Chord.Split('+') | ForEach-Object { Code $_ })
  foreach ($k in $keys) { [Hyp]::Key($k, $true); Start-Sleep -Milliseconds 15 }
  [array]::Reverse($keys); foreach ($k in $keys) { [Hyp]::Key($k, $false); Start-Sleep -Milliseconds 15 }
}
function Active { (Hyprctl activewindow).title }
function Workspace { (Hyprctl activeworkspace).id }
function Client([string]$Title) { Hyprctl clients | ForEach-Object { $_ } | Where-Object { $_.title -eq $Title } }
# A window's place as Windows has it, not as we say it is.
function Place([string]$Title) { [Desk]::Visible() | Where-Object { $_.Title -eq $Title } | Select-Object -First 1 }
function Foreground { [Desk]::Describe([Desk]::GetForegroundWindow()).Title }
# The workspace the bar marks as the one on screen, read off the pixels: a filled square in its text colour. 0 when none is.
function Pill {
  $i = New-Object Drawing.Bitmap 110, 26; $g = [Drawing.Graphics]::FromImage($i); $found = 0
  try {
    $g.CopyFromScreen(35, 0, 0, 0, $i.Size)
    foreach ($n in 1..5) {
      $x = 10 + 21 * ($n - 1)
      $miss = @(@(-4, -4), @(0, 0), @(-4, 4), @(4, -4), @(4, 4) | Where-Object { $p = $i.GetPixel($x + $_[0], 13 + $_[1]); [math]::Abs($p.R - 169) -gt 12 -or [math]::Abs($p.G - 177) -gt 12 -or $p.B -lt 180 })
      if ($miss.Count -eq 0) { $found = $n }
    }
  } finally { $g.Dispose(); $i.Dispose() }
  $found
}
function Hidden([string]$Title) { [Hyp]::Cloaked((Place $Title).Handle) }
# Plain windows with a name and a colour.
function Make-Demo {
  if (-not (Test-Path C:\t\demo.exe)) {
    Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing -OutputAssembly C:\t\demo.exe -OutputType WindowsApplication -TypeDefinition 'using System.Drawing; using System.Windows.Forms; static class D { [System.STAThread] static void Main(string[] a) { Application.EnableVisualStyles(); var f = new Form { Text = a[0], BackColor = Color.FromName(a[1]), Width = 700, Height = 500 }; f.Controls.Add(new TextBox { Font = new Font("Segoe UI", 30), Dock = DockStyle.Top }); f.Controls.Add(new Label { Text = a[0], Font = new Font("Segoe UI", 40), AutoSize = true, Top = 90 }); f.FormClosing += delegate(object s, FormClosingEventArgs e) { if (a[0] == "asks" && MessageBox.Show(f, "Save it?", "asks first", MessageBoxButtons.YesNo) == DialogResult.No) e.Cancel = true; }; Application.Run(f); } }'
  }
}
function Open-Demo([string]$Title, [string]$Colour) {
  Make-Demo
  Start-Process C:\t\demo.exe -ArgumentList $Title, $Colour | Out-Null
  $ms = Until 15 { (Active) -eq $Title }
  "opened $Title, active after $ms ms" | Out-Host
}
# One of these chords, a letter 0 to 20 ms behind it, and which window the letter came out in. Over and over.
function Typing([string]$Name, [string[]]$Chords, [int]$Tries = 50, [scriptblock]$Before) {
  $count = [ordered]@{ new = 0; old = 0; nowhere = 0; elsewhere = 0 }; $refused = 0; $still = 0; $times = @(); $by = [ordered]@{}
  $lines = @(foreach ($i in 0..($Tries - 1)) {
    if ($Before) { & $Before }
    $windows = @([Desk]::Visible() | Where-Object { $_.Class -like 'WindowsForms*' -and $_.Title -notlike 'asks*' })
    $names = @{}; $text = @{}; foreach ($w in $windows) { $names[[long]$w.Handle] = $w.Title; $text[[long]$w.Handle] = [Hyp]::Text($w.Handle) }
    $after = @(0, 5, 10, 15, 20)[$i % 5]; $keys = @($Chords[$i % $Chords.Count].Split('+') | ForEach-Object { Code $_ }); $from = [long][Desk]::GetForegroundWindow()
    Pressed $Chords[$i % $Chords.Count]
    $saw = [Hyp]::ChordThenLetter([int[]]@($keys[0..($keys.Count - 2)]), $keys[-1], 97 - 32 + $i % 26, $after, 300)
    $front = [long][Desk]::GetForegroundWindow(); $address = (Hyprctl activewindow).address; $want = if ($address) { [Convert]::ToInt64($address, 16) } else { 0 }
    $hit = @($windows | Where-Object { $now = [Hyp]::Text($_.Handle); $now -ne $text[[long]$_.Handle] -and $now -ne '(no text box)' -and $now } | ForEach-Object { [long]$_.Handle })
    $where = if (-not $hit) { 'nowhere' } elseif ($hit[0] -eq $from) { 'old' } elseif ($hit[0] -eq $want) { 'new' } else { 'elsewhere' }
    if ($want -eq $from) { $still++ }; if ($want -and $front -ne $want) { $refused++ }
    $count[$where]++; if (-not $by.Contains("$after")) { $by["$after"] = @(0, 0) }; $by["$after"][1]++; if ($where -eq 'new') { $by["$after"][0]++ }
    $path = @(for ($k = 1; $k -lt $saw.Count; $k += 2) { "$(if ($saw[$k] -eq 0) { 'nobody' } elseif ($names[$saw[$k]]) { $names[$saw[$k]] } else { [Desk]::Describe([IntPtr]$saw[$k]).Class })$(if ($saw[$k] -and [Hyp]::Cloaked($saw[$k])) { ' (hidden)' }) at $([math]::Round($saw[$k + 1] / 1000, 1))" })
    if ($want -ne $from) { for ($k = 1; $k -lt $saw.Count; $k += 2) { if ($saw[$k] -eq $want) { $times += $saw[$k + 1] / 1000; break } } }
    "$($Chords[$i % $Chords.Count]) letter at $([math]::Round($saw[0] / 1000, 1)) ms: from $($names[$from]) to $($names[$want]), letter $where$(if ($hit) { " ($($names[$hit[0]]))" }); in front: $($path -join ', ')"
  })
  $lines | Set-Content "$Out\typing-$Name.txt"; $times = @($times | Sort-Object)
  $middle = if ($times.Count) { "new window in front after $([math]::Round($times[[int][math]::Floor($times.Count / 2)], 1)) ms, worst $([math]::Round($times[-1], 1))" } else { 'new window never seen in front' }
  $said = "$($count.new) in the new window, $($count.old) in the old, $($count.nowhere) nowhere, $($count.elsewhere) elsewhere; by delay $(($by.Keys | ForEach-Object { "$_ ms $($by[$_][0])/$($by[$_][1])" }) -join ', '); $middle; Windows kept another window in front $refused times, focus did not move $still times"
  [pscustomobject]@{ Count = $count; By = $by; Said = $said; Tries = $Tries }
}
function Hypr-Do([string]$What) { [Desk]::Request($hyprPipe, "dispatch $What") | Out-Null }
function Close-Demos { Get-Process demo -ErrorAction SilentlyContinue | Stop-Process -Force }
