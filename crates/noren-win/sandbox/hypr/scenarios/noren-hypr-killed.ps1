# The stand-in with Noren in it is killed outright in the middle of a workspace switch, at twelve different moments, with windows on three
# workspaces. Nobody is left to put anything right, so everything has to be on screen by itself. Then it starts again over the same windows, and each is where it was.
. C:\t\tiler\behind.ps1
. C:\t\hypr\tools.ps1; . $asNoren
. C:\t\tiler\apps.ps1
Add-Type @'
using System; using System.Diagnostics; using System.Runtime.InteropServices; using System.Threading;
public static class Hard {
  [StructLayout(LayoutKind.Sequential)] struct RECT { public int L, T, R, B; }
  [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32")] static extern bool IsIconic(IntPtr h);
  [DllImport("user32")] static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32")] static extern int GetSystemMetrics(int i);
  [DllImport("dwmapi")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int n);
  [StructLayout(LayoutKind.Sequential)] struct KI { public ushort vk, scan; public uint flags, time; public UIntPtr extra; }
  [StructLayout(LayoutKind.Explicit, Size = 40)] struct IN { [FieldOffset(0)] public uint type; [FieldOffset(8)] public KI k; }
  [DllImport("user32", SetLastError = true)] static extern uint SendInput(uint n, IN[] i, int size);
  [DllImport("user32")] static extern uint MapVirtualKeyW(uint c, uint t);
  static void Key(int vk, bool down) { SendInput(1, new[] { new IN { type = 1, k = new KI { vk = (ushort)vk, scan = (ushort)MapVirtualKeyW((uint)vk, 0), flags = down ? 0u : 2u } } }, 40); }
  static volatile bool ready, go;
  // Caps Lock and a key, and this many ms after the key the end of this process. The key has a thread of its own, as it comes back
  // only when the stand-in lets go of it. How long it was.
  public static double Kill(int key, int id, double after) {
    var p = Process.GetProcessById(id); var h = p.Handle; ready = go = false; Key(0x14, true); Thread.Sleep(15);
    var t = new Thread(delegate() { ready = true; while (!go) { } Key(key, true); }); t.Start(); while (!ready) Thread.Sleep(0);
    var w = Stopwatch.StartNew(); go = true; while (w.Elapsed.TotalMilliseconds < after) { } p.Kill(); var at = w.Elapsed.TotalMilliseconds; p.WaitForExit(5000); t.Join(3000); Key(key, false); Key(0x14, false); return at;
  }
  // What keeps somebody from seeing this window, or nothing.
  public static string Wrong(long window) {
    var h = new IntPtr(window); RECT r; int c; if (!GetWindowRect(h, out r)) return "gone"; if (!IsWindowVisible(h)) return "invisible"; if (IsIconic(h)) return "minimised"; DwmGetWindowAttribute(h, 14, out c, 4); if (c != 0) return "cloaked " + c;
    int x = GetSystemMetrics(76), y = GetSystemMetrics(77), w = Math.Min(r.R, x + GetSystemMetrics(78)) - Math.Max(r.L, x), t = Math.Min(r.B, y + GetSystemMetrics(79)) - Math.Max(r.T, y); return w < 200 || t < 200 ? "off the screen at " + r.L + "," + r.T : "";
  }
}
'@
$apps = @(foreach ($n in 1..6) { Open-App "k$n" "at=$(100 + 60 * $n),$(80 + 50 * $n),800,600" }); [Desk]::SetCursorPos((Width) - 2, (Height) - 2) | Out-Null
# Top first, those of ours in between.
function Order { @([Desk]::Visible() | Where-Object { $_.Class -eq 'noren-try-app' -or $_.Class -like 'noren-*' } | ForEach-Object { if ($_.Class -eq 'noren-try-app') { $_.Title.Substring(10) } else { $_.Class.Substring(6) } }) -join ' ' }
function Homes { @(Hyprctl clients | ForEach-Object { $_ } | Sort-Object title | ForEach-Object { "$($_.title.Substring(10)):$($_.workspace.name)" }) -join ' ' }
# The workspace that is shown and the windows one can see.
function Seen { "$(Workspace): $(($apps | Where-Object { -not (Covered $_.Handle) } | ForEach-Object Name) -join ' ')" }
function To([int]$Number) { Hypr-Do "hl.dsp.focus({ workspace = $Number })"; Until 5 { (Workspace) -eq $Number } | Out-Null; Start-Sleep -Milliseconds 400 }
Start-Hypr; Until 10 { (Homes).Split(' ').Count -eq 6 } | Out-Null; Start-Sleep 1; $wrong = @(); $left = @(); $twice = @(); $lost = @(); $shows = @(); $rows = @(); $meant = 'k1:1 k2:1 k3:2 k4:2 k5:3 k6:3'
foreach ($after in 0, 2, 4, 6, 8, 11, 15, 20, 25, 30, 45, 60) {
  foreach ($n in 2, 3) { Sent $apps[$n] '2'; Sent $apps[$n + 2] '3' }; Start-Sleep -Milliseconds 500; To 2; To 3; To 1; $was = Order; $homes = Homes
  if ($homes -ne $meant) { $lost += "before $after ms: $homes" }
  $at = [Hard]::Kill(50, (Get-Process winmakase-hypr).Id, $after); $now = Order; Start-Sleep 1; if ($after -eq 8) { Shot 'killed' }
  $wrong += @($apps | ForEach-Object { $w = [Hard]::Wrong($_.Handle); if ($w) { "$($_.Name) $w at $after ms" } })
  $left += @([Desk]::Visible() | Where-Object { $_.Class -like 'noren-*' -and $_.Class -ne 'noren-try-app' } | ForEach-Object { "$($_.Class) at $after ms" }); if (Get-Process winmakase-hypr -ErrorAction SilentlyContinue) { $left += "a process at $after ms" }
  foreach ($a in $apps) { Tell $a 'trace on' }; $from = @($apps | ForEach-Object { Spot $_ }); Start-Hypr | Out-Null; Until 10 { (Homes).Split(' ').Count -eq 6 } | Out-Null; Start-Sleep 3; $t = @(Traces $apps); if ((Homes) -ne $meant) { $lost += "after $after ms: $(Homes)" }
  # The kill came before the switch or after it, which the window on top says.
  $see = Seen; $top = if ($now.Split(' ')[0] -in 'k1', 'k2') { '1: k1 k2' } else { '2: k3 k4' }; if ($see -ne $top) { $shows += "after $after ms: $see and not $top" }
  $twice += @(foreach ($two in 0, 2, 4) { $both = $two..($two + 1); Strays $apps[$both] $from[$both] $t[$both] | ForEach-Object { "at $after ms: $_" } }) + @($t | Where-Object { $_.Moves } | ForEach-Object { "at $after ms: $($_.Name) was moved" })
  $rows += "killed $([math]::Round($at, 1)) ms after the key. Before, top first: $was. Right after: $now. Adopted: $(Homes), $see, moved $(($t | ForEach-Object { $_.Moves }) -join ' ') times, calls $(($t | ForEach-Object { $_.Calls }) -join ' ')"
}
$rows | Set-Content "$Out\killed.txt"; $rows | ForEach-Object { Note 'round' $_ }; Shot 'adopted'
Check 'killed at any moment of a switch, every window can be seen' ($wrong.Count -eq 0) ($wrong -join '; ')
Check 'and nothing of ours is left' ($left.Count -eq 0) ($left -join '; ')
Check 'started again it has each of them on its own workspace' ($lost.Count -eq 0) ($lost -join '; ')
Check 'and shows the workspace that was seen' ($shows.Count -eq 0) ($shows -join '; ')
Check 'and moves none of them' ($twice.Count -eq 0) ($twice -join '; ')
Press 'Caps+3'; $ms = Until 3 { (Workspace) -eq 3 }; Check 'chords work after all that' ($ms -ge 0) "$ms ms"
Copy-Item C:\t\run\hypr\rig\hyprland.log $Out; Hypr-Do 'hl.dsp.exit()'; Until 8 { -not (Get-Process winmakase-hypr -ErrorAction SilentlyContinue) } | Out-Null; Close-Apps $apps
