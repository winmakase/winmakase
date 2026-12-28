# Reads Windows' own Alt+Tab off the screen: its panel in the middle, how many cards are in it, and which of the scenario's
# windows they show, by colour. Windows answers a screen reader's question about it only the first time it is asked.
Add-Type -ReferencedAssemblies System.Drawing @'
using System; using System.Collections.Generic; using System.Drawing; using System.Drawing.Imaging; using System.Runtime.InteropServices;
public static class Switcher {
  // The number of cards, then those of the colours that are in the panel. Nothing when there is no panel.
  public static int[] Read(Bitmap b, int[] colours) {
    int W = b.Width, H = b.Height; var l = b.LockBits(new Rectangle(0, 0, W, H), ImageLockMode.ReadOnly, PixelFormat.Format32bppRgb); var p = new int[W * H]; Marshal.Copy(l.Scan0, p, 0, p.Length); b.UnlockBits(l);
    const int Panel = 0xF3F3F3; Func<int, int, int> at = delegate(int x, int y) { return p[y * W + x] & 0xFFFFFF; };
    int c = W / 2, top = -1; for (int y = 0, run = 0; y < H && top < 0; y++) { run = at(c, y) == Panel ? run + 1 : 0; if (run == 40) top = y - 39; } // a title bar is lower than that
    if (top < 0) return new int[0];
    int left = c, right = c, bottom = top; while (left > 0 && at(left - 1, top + 12) == Panel) left--; while (right < W - 1 && at(right + 1, top + 12) == Panel) right++; while (bottom < H - 1 && at(left + 12, bottom + 1) == Panel) bottom++;
    var found = new List<int> { 0 }; var count = new Dictionary<int, int>(); foreach (var k in colours) count[k] = 0;
    for (int y = top; y <= bottom; y++) for (int x = left; x <= right; x++) { int n; if (count.TryGetValue(at(x, y), out n)) count[at(x, y)] = n + 1; }
    foreach (var k in colours) if (count[k] > 1500) found.Add(k);
    // Each card has a title over its picture: a long stretch that is not the panel's colour, under the frame of the chosen one.
    var start = top; while (start < bottom && Longest(p, W, left, right, start) < 100) start++;
    for (int x = left, run = 0; x <= right; x++) { run = at(x, start + 20) == Panel ? 0 : run + 1; if (run == 100) found[0]++; }
    return found.ToArray();
  }
  static int Longest(int[] p, int W, int left, int right, int y) { int best = 0, run = 0; for (int x = left; x <= right; x++) { run = (p[y * W + x] & 0xFFFFFF) == 0xF3F3F3 ? 0 : run + 1; best = Math.Max(best, run); } return best; }
}
'@
$paint = [ordered]@{ one = 'SteelBlue'; two = 'DarkOrange'; three = 'SeaGreen'; agents = 'Crimson'; codex = 'Gold' }
function Read-Switcher($Image) {
  $by = @{}; foreach ($n in $paint.Keys) { $by[[Drawing.Color]::FromName($paint[$n]).ToArgb() -band 0xFFFFFF] = $n }
  $got = [Switcher]::Read($Image, [int[]]@($by.Keys)); if (-not $got.Count) { return @('no panel') }
  @("$($got[0]) cards"; $got | Select-Object -Skip 1 | ForEach-Object { $by[$_] })
}
function Alt-Tab([string]$Picture) {
  [Hyp]::Key(0xA4, $true); Start-Sleep -Milliseconds 40; [Hyp]::Key(9, $true); [Hyp]::Key(9, $false); Start-Sleep -Milliseconds 1200
  try { $script:switcher = [Desk]::Describe([Desk]::GetForegroundWindow()).Class; Shot $Picture } finally { [Hyp]::Key(0x1B, $true); [Hyp]::Key(0x1B, $false); Start-Sleep -Milliseconds 40; [Hyp]::Key(0xA4, $false); Start-Sleep -Milliseconds 400 }
  $i = [Drawing.Image]::FromFile("$Out\$Picture.png"); try { , @(Read-Switcher $i) } finally { $i.Dispose() }
}
# Checks that it lists these windows and nothing else.
function Lists([string]$When, [string[]]$Want, [string]$Picture) {
  $got = Alt-Tab $Picture; $seen = @($got | Select-Object -Skip 1 | Sort-Object)
  Check "Alt+Tab $When lists $($Want -join ', ')" ($switcher -eq 'XamlExplorerHostIslandWindow' -and $got[0] -eq "$($Want.Count) cards" -and ($seen -join '|') -eq (($Want | Sort-Object) -join '|')) "$($got -join ', ') [$switcher]"
}
