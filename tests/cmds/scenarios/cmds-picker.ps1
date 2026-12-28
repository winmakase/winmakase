# How long the picker of themes and the one of wallpapers take until they stand there whole: from the start of their command until nothing on the screen changes any more.
# Red means: somebody waits for it. It is given whole pictures to read and not small ones, which are made once, when the shell starts and after a change of theme.
# Runs once: the first opening of each is timed by itself, as it was the slowest, and then three more. The two take turns, as the picker keeps what it has read for a minute, and has to read again for the other.
# Must have run: omarchy-theme-switcher, omarchy-theme-bg-switcher, omarchy-theme-set
Add-Type @'
using System; using System.Diagnostics; using System.Runtime.InteropServices; using System.Threading;
// The screen as 96 x 54 dots, again and again, without its upper edge, where the clock is.
public static class Still {
  [DllImport("user32")] static extern IntPtr GetDC(IntPtr h); [DllImport("user32")] static extern int ReleaseDC(IntPtr h, IntPtr dc);
  [DllImport("gdi32")] static extern IntPtr CreateCompatibleDC(IntPtr dc); [DllImport("gdi32")] static extern IntPtr CreateCompatibleBitmap(IntPtr dc, int w, int h);
  [DllImport("gdi32")] static extern IntPtr SelectObject(IntPtr dc, IntPtr o); [DllImport("gdi32")] static extern bool DeleteDC(IntPtr dc); [DllImport("gdi32")] static extern bool DeleteObject(IntPtr o);
  [DllImport("gdi32")] static extern int SetStretchBltMode(IntPtr dc, int mode); [DllImport("gdi32")] static extern bool StretchBlt(IntPtr to, int x, int y, int w, int h, IntPtr from, int fx, int fy, int fw, int fh, uint how);
  [DllImport("gdi32")] static extern int GetBitmapBits(IntPtr bitmap, int bytes, byte[] into);
  static byte[] Look(int width, int height) {
    IntPtr screen = GetDC(IntPtr.Zero), dc = CreateCompatibleDC(screen), bitmap = CreateCompatibleBitmap(screen, 96, 54), old = SelectObject(dc, bitmap); var dots = new byte[96 * 54 * 4];
    SetStretchBltMode(dc, 3); StretchBlt(dc, 0, 0, 96, 54, screen, 0, 60, width, height - 60, 0x00CC0020); SelectObject(dc, old); GetBitmapBits(bitmap, dots.Length, dots); DeleteObject(bitmap); DeleteDC(dc); ReleaseDC(IntPtr.Zero, screen); return dots;
  }
  static bool Same(byte[] a, byte[] b) { int n = 0; for (int i = 0; i < a.Length; i++) if (Math.Abs(a[i] - b[i]) > 6) n++; return n < 12; }
  static Thread looks; public static int First, Last, Looks;
  public static void Watch(int width, int height, int ms) {
    var ready = new ManualResetEvent(false); First = Last = -1; Looks = 0;
    looks = new Thread(() => { var was = Look(width, height); var c = Stopwatch.StartNew(); ready.Set(); while (c.ElapsedMilliseconds < ms) { int at = (int)c.ElapsedMilliseconds; var now = Look(width, height); Looks++; if (!Same(was, now)) { if (First < 0) First = at; Last = (int)c.ElapsedMilliseconds; was = now; } Thread.Sleep(2); } });
    looks.Start(); ready.WaitOne();
  }
  public static void Done() { looks.Join(); }
}
'@
$said = New-Object Collections.ArrayList
function Opens([string]$Command, [string]$What) {
  [Still]::Watch((Width), (Height), 4000); & "C:\t\cmds\$Command.exe" | Out-Null; [Still]::Done()
  if ([Still]::First -lt 0) { throw "NOT A RESULT: $Command changed nothing on the screen within 4 s" }
  [void]$said.Add("$($What): from $([Still]::First) to $([Still]::Last) ms, $([Still]::Looks) looks"); if ($What -match 'first|new') { Shot ($What -replace '\W+', '-') | Out-Null }
  [Still]::Watch((Width), (Height), 1500); Keys '{ESC}'; [Still]::Done(); if ([Still]::First -lt 0) { throw "NOT A RESULT: Escape does not close what $Command opened" }
}
function Ends { [int][regex]::Match($said[$said.Count - 1], 'to (\d+) ms').Groups[1].Value }
Limit 'the shell answers' (Start-Shell) 30000
$themes = @(Get-ChildItem C:\t\omarchy\themes -Directory).Count; Pause 3000 'what the shell starts with is over, as it is for somebody who opens a picker'
$t = @(); $w = @(); foreach ($n in 'the first time', 'the second time', 'the third time', 'the fourth time') { Opens 'omarchy-theme-switcher' "themes, $n"; $t += Ends; Opens 'omarchy-theme-bg-switcher' "wallpapers, $n"; $w += Ends }
& C:\t\cmds\omarchy-theme-set.exe nord | Out-Null; Pause 4000 'the change of theme is over for the eye'; Opens 'omarchy-theme-bg-switcher' 'wallpapers, the first time under a new theme'; $n = Ends
$said | Set-Content "$Out\picker.txt"; Note 'each opening' ($said -join '; ')
$small = @(Get-ChildItem C:\t\home\.cache\omarchy\image-selector -Filter *.jpg -ErrorAction SilentlyContinue); Note 'small pictures' "$($small.Count), $([math]::Round(($small | Measure-Object Length -Sum).Sum / 1MB, 1)) MB"
Check 'each theme has its small picture' ($small.Count -ge $themes) "$($small.Count) for $themes themes and the wallpapers of two"
# In a test machine, 27 December: 376 and 285 ms for the themes and 299 and 252 for the wallpapers. With whole pictures 664, 408, 917 and 874.
# The first opening is the first time that this Windows reads any of it: one and the same kit took from 345 to 534 ms, seven runs on 27 December. The later ones say how fast a kit is.
Limit "the picker of $themes themes stands there, the first time" $t[0] 700 -There 700
Limit 'and later' $t[1..3] 450 -There 450 # the best of three was 265 to 378 on the good kits of that day, and 408 and 440 with whole pictures: too near to tell them apart. The wallpapers do, and the count
# Most wallpapers are WebP. Windows 11 reads that with a part from its Store, which a Sandbox has not got and anybody can remove. Without it there are no small ones of those, and the picker reads them whole.
Add-Type -AssemblyName PresentationCore; $webp = @(Get-ChildItem C:\t\omarchy\themes -Recurse -Filter *.webp)[0]; if (-not $webp) { throw 'NOT A RESULT: no theme has a wallpaper in WebP' }
$reads = try { $null = [Windows.Media.Imaging.BitmapDecoder]::Create([uri]$webp.FullName, 'None', 'OnLoad'); $true } catch { $false }; Note 'Windows reads WebP here' "$reads"; $paper = if ($reads) { 500 } else { 1000 }
Limit 'the picker of wallpapers stands there, the first time' $w[0] $paper -There $paper
Limit 'and later too' $w[1..3] $paper -There $paper
Note 'the wallpapers, the first time under a new theme, ms' $n
