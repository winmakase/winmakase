# Windows that were snapped, as with Win+Left. Windows holds such a window to its edge through all our ordinary calls, and moves it by itself whenever the free
# area of the monitor changes. The other tiles it moves only when they stick out of what is free. So the tiles of one workspace went different ways when a bar
# came or went, and at the next start they no longer agreed on where the bar had been (noren-probe-refit-1224-202456). Noren ends it with the call that gives
# such a window its place. That call counts from the corner of what is free and not from the corner of the screen. So there is a strip at the top and one at the
# left here, and each place is read back from the screen.
. C:\t\tiler\behind.ps1
. C:\t\hypr\tools.ps1; . $asNoren
. C:\t\tiler\apps.ps1
Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing @'
using System; using System.Runtime.InteropServices; using System.Windows.Forms;
public static class Strip {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [StructLayout(LayoutKind.Sequential)] struct APPBARDATA { public int cb; public IntPtr h; public uint cbm, edge; public RECT r; public IntPtr l; }
  [DllImport("shell32")] static extern UIntPtr SHAppBarMessage(uint m, ref APPBARDATA d); [DllImport("user32")] static extern bool SystemParametersInfoW(uint a, uint b, ref RECT r, uint c);
  [DllImport("dwmapi")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out RECT r, int n); [DllImport("user32")] static extern bool IsWindowArranged(IntPtr h);
  static Form[] bars = new Form[2]; static APPBARDATA Data(IntPtr h, int edge) { var d = new APPBARDATA(); d.cb = Marshal.SizeOf(d); d.h = h; d.cbm = 0x8001; d.edge = (uint)edge; return d; }
  // At the left (0) or the top (1), as a bar takes it.
  public static void Take(int edge, int wide) { bars[edge] = new Form(); var d = Data(bars[edge].Handle, edge); SHAppBarMessage(0, ref d); var s = Screen.PrimaryScreen.Bounds; d.r = new RECT { R = edge == 0 ? wide : s.Width, B = edge == 0 ? s.Height : wide }; SHAppBarMessage(3, ref d); }
  public static void Give(int edge) { if (bars[edge] == null) return; var d = Data(bars[edge].Handle, edge); SHAppBarMessage(1, ref d); bars[edge].Dispose(); bars[edge] = null; }
  public static string Free() { var r = new RECT(); SystemParametersInfoW(0x30, 0, ref r, 0); return r.L + " " + r.T; }
  public static int[] Seen(long at) { RECT s; DwmGetWindowAttribute((IntPtr)at, 9, out s, 16); return new int[] { s.L, s.T, s.R - s.L, s.B - s.T }; }
  public static bool Arranged(long at) { return IsWindowArranged((IntPtr)at); }
}
'@
$env:WINMAKASE_PROFILE = '1'; $env:WINMAKASE_HYPR_TRACE = ''; $apps = @()
function Snapped { ($apps | ForEach-Object { [Strip]::Arranged($_.Handle) }) -join ' ' }
function Watched { foreach ($a in $apps) { Tell $a 'trace on' } }
function Moves { $script:trace = @(Traces $apps); ($trace | ForEach-Object { $_.Moves }) -join ' ' }
# What is wrong with where they are: Noren says one thing and the screen shows another, or a tile is not under the bar and beside the other strip.
function Wrong([int]$Left, [int]$Top) {
  $told = @{}; Hyprctl clients | ForEach-Object { $_ } | ForEach-Object { $told[[Convert]::ToInt64($_.address, 16)] = "$($_.at[0]) $($_.at[1]) $($_.size[0]) $($_.size[1])" }
  $seen = @(foreach ($a in $apps) { $s = [Strip]::Seen($a.Handle); if ("$s" -ne $told[$a.Handle]) { "$($a.Name) is at $s, told at $($told[$a.Handle])" }; , $s })
  $places = @($seen | Where-Object { $_ -isnot [string] }); $x = ($places | ForEach-Object { $_[0] } | Measure-Object -Minimum).Minimum; $y = ($places | ForEach-Object { $_[1] } | Measure-Object -Minimum).Minimum
  @($seen | Where-Object { $_ -is [string] }) + @(if ($x -ne $Left -or $y -ne $Top) { "the first tile begins at $x,$y and not at $Left,$Top" })
}
function Say-Where { ($apps | ForEach-Object { "$($_.Name) $([Strip]::Seen($_.Handle))" }) -join '; ' }
try {
  [Strip]::Take(1, 26); [Strip]::Take(0, 50); $free = Until 5 { [Strip]::Free() -eq '50 26' }; Check 'set-up: a strip at the top and one at the left are taken' ($free -ge 0) ([Strip]::Free())
  foreach ($s in ('s1', 'Win+Left'), ('s2', 'Win+Right'), ('s3', '')) {
    $name = "noren-try $($s[0])"; $a = Open-App $s[0] 'at=300,200,800,600'; $apps += $a
    Bring-Up $name; Start-Sleep -Milliseconds 400
    if ($s[1]) { Press $s[1]; if ((Until 5 { [Strip]::Arranged($a.Handle) }) -lt 0) { throw "NOT A RESULT: '$name' was in front and $($s[1]) did not snap it" }; Start-Sleep -Milliseconds 700; Press 'Esc'; Start-Sleep -Milliseconds 300 }
  }
  Check 'set-up: two are snapped and one is not' ((Snapped) -eq 'True True False') "$(Snapped); $(Say-Where)"
  Watched; Start-Hypr | Out-Null; Until 10 { @(Hyprctl clients | ForEach-Object { $_ }).Count -eq 3 } | Out-Null; Start-Sleep 3; $moves = Moves; $wrong = @(Wrong 60 36)
  Check 'at the start each goes to its tile, by the corner of the screen' (-not $wrong) "$(Say-Where)$(if ($wrong) { ": $($wrong -join ', ')" })"
  Check 'and is seen nowhere else on the way' ((Most $trace 'Moves') -le 1) "moved $moves times"
  Check 'and none is snapped any more' ((Snapped) -eq 'False False False') (Snapped)
  Watched; [Strip]::Give(1); Until 5 { [Strip]::Free() -eq '50 0' } | Out-Null; Start-Sleep 2; $moves = Moves; $wrong = @(Wrong 60 10)
  Check 'the bar goes, and each tile takes its room once' (-not $wrong -and $moves -eq '1 1 1') "moved $moves times; $(Say-Where) $($wrong -join ', ')"
  # Windows pushes a window in that sticks out of the new free area, before anybody hears of it. So such a tile may move twice, and the last place is ours.
  $sticks = @($apps | ForEach-Object { [Strip]::Seen($_.Handle)[1] -lt 26 }); Watched; [Strip]::Take(1, 26); Until 5 { [Strip]::Free() -eq '50 26' } | Out-Null; Start-Sleep 2; $moves = Moves; $wrong = @(Wrong 60 36)
  foreach ($n in 0..2) { $m = $trace[$n].Moves; if ($m -lt 1 -or $m -gt 1 + [int]$sticks[$n]) { $wrong += "$($trace[$n].Name) moved $m times" } }
  Check 'the bar comes: a tile clear of it moves once, one that sticks out at most twice' (-not $wrong -and $sticks -contains $true -and $sticks -contains $false) "sticks out: $($sticks -join ' '); moved $moves times; $(Say-Where) $($wrong -join ', ')"
  Note 'what each heard as the bar came' (($trace | ForEach-Object { "$($_.Name): $($_.Line)" }) -join '; ')
  $line = Get-ChildItem C:\t\home\.local\state\winmakase\logs\hypr-*.log | Sort-Object Name | Get-Content | Where-Object { $_ -match ' noren-monitors ' } | Select-Object -Last 1
  Check 'and Noren gave them their places at the first word of it' ($line -match ' settled_ms=0 sets=0 places=1 ') "$line"
  Hypr-Do "hl.dsp.focus({ window = 'title:^noren-try s3$' })"; Until 5 { (Foreground) -eq 'noren-try s3' } | Out-Null; $was = Say-Where; Watched; Press 'Win+Left'; Start-Sleep 1; Press 'Esc'; Start-Sleep 2; $moves = Moves; $wrong = @(Wrong 60 36)
  Check 'set-up: Windows snaps one while Noren runs' ([int]$moves.Split(' ')[2] -ge 2) "moved $moves times"
  Check 'it is in its tile again, and not snapped' (-not $wrong -and (Say-Where) -eq $was -and (Snapped) -eq 'False False False') "$(Say-Where); snapped $(Snapped) $($wrong -join ', ')"
  Watched; Hypr-Do 'hl.dsp.exit()'; Until 8 { -not (Get-Process winmakase-hypr -ErrorAction SilentlyContinue) } | Out-Null; Start-Sleep 1; [Strip]::Give(1); Until 5 { [Strip]::Free() -eq '50 0' } | Out-Null; Start-Sleep 2; $moves = Moves
  Check 'Noren ends and the bar goes, and none of them moves' ($moves -eq '0 0 0') "moved $moves times; $(Say-Where)"
} finally { [Strip]::Give(1); [Strip]::Give(0); Copy-Item C:\t\run\hypr\rig\hyprland.log, C:\t\home\.local\state\winmakase\logs\hypr-*.log $Out -ErrorAction SilentlyContinue; Close-Apps $apps }
