# Whether Noren's own windows lie over the shell's wallpaper, as they should, or under it. Under it, what is hidden is behind the wallpaper when Noren ends.
#   . C:\t\tiler\over-under.ps1; $u = Over-Under; Note 'before the end' $u.Text; $u.State
# State is 'over', 'under', or 'no answer' when the shell has marked no window or Noren has none; Text has the order, top first, without what nobody sees.
Add-Type @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text;
public static class OverUnder {
  delegate bool Each(IntPtr h, IntPtr x);
  [StructLayout(LayoutKind.Sequential)] struct R { public int L, T, Right, B; }
  [DllImport("user32")] static extern bool EnumWindows(Each e, IntPtr x); [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h); [DllImport("user32")] static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n); [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr GetPropW(IntPtr h, string s);
  public static string[] Look() {
    var all = new List<string>(); int n = 0, wallpaper = -1, first = -1, last = -1;
    EnumWindows((h, x) => {
      n++; var s = new StringBuilder(80); GetClassNameW(h, s, 80); var c = s.ToString(); var seen = IsWindowVisible(h); var ours = c == "noren-backdrop" || c == "noren-sheet"; var marked = GetPropW(h, "winmakase-wallpaper") != IntPtr.Zero;
      if (marked && seen && wallpaper < 0) wallpaper = n; if (ours && seen) { if (first < 0) first = n; last = n; }
      R r; GetWindowRect(h, out r); if (seen && r.Right - r.L > 60 && r.B - r.T > 60) all.Add(n + " " + (marked ? "THE WALLPAPER " : "") + c);
      return true; }, IntPtr.Zero);
    var state = wallpaper < 0 || first < 0 ? "no answer" : wallpaper > last ? "over" : "under";
    return new[] { state, state + " (the wallpaper at " + wallpaper + ", Noren's backdrop and sheet from " + first + " to " + last + "): " + string.Join(" > ", all.ToArray()) };
  }
}
'@
function Over-Under { $l = [OverUnder]::Look(); [pscustomobject]@{ State = $l[0]; Text = $l[1] } }
