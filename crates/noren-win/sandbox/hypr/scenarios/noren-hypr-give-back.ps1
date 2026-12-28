# The checks of the stand-in's hypr-give-back that say something about Noren, copied.
# All of ours is killed at once, and nobody is left who could put anything right. Noren hides nothing that would need it, but a window
# the stand-in made see-through stays so, until --give-back or the next start reads the note it left. Without Explorer, too.
. C:\t\tiler\behind.ps1
. C:\t\hypr\tools.ps1; . $asNoren
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Gone {
  [StructLayout(LayoutKind.Sequential)] struct RECT { public int L, T, R, B; }
  [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h); [DllImport("user32")] public static extern bool IsIconic(IntPtr h); [DllImport("user32")] static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32")] public static extern bool ShowWindow(IntPtr h, int how); [DllImport("dwmapi")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int n); [DllImport("user32")] static extern int GetSystemMetrics(int i);
  [DllImport("user32", EntryPoint = "GetWindowLongPtrW")] static extern IntPtr Style(IntPtr h, int i); [DllImport("user32")] static extern bool GetLayeredWindowAttributes(IntPtr h, out uint key, out byte alpha, out uint flags);
  public static int Alpha(long h) { uint k, f; byte a; var w = new IntPtr(h); if ((Style(w, -20).ToInt64() & 0x80000) == 0 || !GetLayeredWindowAttributes(w, out k, out a, out f)) return 255; return a; }
  // What keeps somebody from seeing this window, or nothing.
  public static string Wrong(long window) {
    var h = new IntPtr(window); RECT r; int c; if (!GetWindowRect(h, out r)) return "gone"; if (!IsWindowVisible(h)) return "invisible"; if (IsIconic(h)) return "minimised"; DwmGetWindowAttribute(h, 14, out c, 4); if (c != 0) return "cloaked " + c;
    int x = GetSystemMetrics(76), y = GetSystemMetrics(77), w = Math.Min(r.R, x + GetSystemMetrics(78)) - Math.Max(r.L, x), t = Math.Min(r.B, y + GetSystemMetrics(79)) - Math.Max(r.T, y); return w < 200 || t < 200 ? "off the screen at " + r.L + "," + r.T : "";
  }
}
'@
# A window that hides itself, before any of ours is there. It is nobody's business but its own.
Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing -OutputAssembly C:\t\private.exe -OutputType WindowsApplication -TypeDefinition 'using System; using System.Runtime.InteropServices; using System.Windows.Forms; class P : Form { [DllImport("dwmapi")] static extern int DwmSetWindowAttribute(IntPtr h, int a, ref int v, int n); protected override void OnHandleCreated(EventArgs e) { base.OnHandleCreated(e); int on = 1; DwmSetWindowAttribute(Handle, 13, ref on, 4); } [STAThread] static void Main() { Application.Run(new P { Text = "private" }); } }'
$at = @{}; function Keep([string]$Title) { $at[$Title] = [long](Place $Title).Handle }; $all = 'before', 'later', 'here'
function Trouble { @($all | ForEach-Object { $w = [Gone]::Wrong($at[$_]); if ($w) { "$_ $w" } }) }
# Killed by its number, and gone by its number.
function Kill-Ours { $id = (Get-Process winmakase-hypr).Id; Stop-Process -Id $id -Force; if ((Until 5 { -not (Get-Process -Id $id -ErrorAction SilentlyContinue) }) -lt 0) { throw "process $id does not end" }; $script:last = $id; "process $id ended, as it was meant to" }
function Give-Back { $w = [Diagnostics.Stopwatch]::StartNew(); $t = (& $hypr --give-back 2>&1 | Out-String).Trim(); [pscustomobject]@{ code = $LASTEXITCODE; said = "exit $LASTEXITCODE after $($w.ElapsedMilliseconds) ms: $t" } }
# "opacity" is that of a window in front.
function Glass([string]$Title) { Hypr-Do "hl.dsp.focus({ window = 'address:0x$('{0:x}' -f $at[$Title])' })"; Until 3 { (Foreground) -eq $Title } | Out-Null; Hypr-Do "hl.dsp.window.set_prop({ prop = 'opacity', value = '0.5', window = 'address:0x$('{0:x}' -f $at[$Title])' })"; Until 5 { [Gone]::Alpha($at[$Title]) -lt 200 } | Out-Null; [Gone]::Alpha($at[$Title]) }

$private = Start-Process C:\t\private.exe -PassThru; Until 10 { $private.Refresh(); $private.MainWindowHandle -ne 0 } | Out-Null; $at['private'] = [long]$private.MainWindowHandle
Make-Demo; Start-Process C:\t\demo.exe -ArgumentList 'before', 'SteelBlue'; Until 10 { Place 'before' } | Out-Null; Keep 'before'
Start-Hypr | Out-Host; Start-Sleep 1; Check 'the window that hides itself is none of ours' ([Hyp]::Cloaked($at['private']) -and -not (Client 'private'))
Open-Demo 'later' 'DarkOrange'; Keep 'later'; Press 'Caps+2'; Until 3 { (Workspace) -eq 2 } | Out-Null; Open-Demo 'here' 'SeaGreen'; Keep 'here'; $glass = Glass 'here'
$under = @($all | Where-Object { Hidden $_ })
$how = Kill-Ours; Start-Sleep 1; $wrong = Trouble; $left = [Gone]::Alpha($at['here']); Shot 'killed'
Check 'killed outright, it leaves no window hidden' ($under.Count -eq 2 -and $wrong.Count -eq 0) "$how; under the backdrop before: $under; now: $($wrong -join '; ')"
$r = Give-Back; Check 'and --give-back makes the see-through one solid' ($glass -lt 200 -and $left -lt 200 -and $r.code -eq 0 -and [Gone]::Alpha($at['here']) -eq 255 -and -not (Get-Process winmakase-hypr -ErrorAction SilentlyContinue)) "$glass, $left after the kill, then $([Gone]::Alpha($at['here'])); $($r.said)"; Shot 'given-back'
Check 'it leaves the one that hides itself alone' ([Hyp]::Cloaked($at['private']))
$r = Give-Back; Check 'a second time there is nothing to do' ($r.code -eq 0) $r.said
$state0 = $env:XDG_STATE_HOME; $env:XDG_STATE_HOME = 'C:\t\nowhere'; $r = Give-Back; $env:XDG_STATE_HOME = $state0; Check 'with the wrong folder it says so' ($r.code -eq 2 -and $r.said -match 'nowhere') $r.said

# ---- The next start, instead ----
Start-Hypr | Out-Null; Until 8 { @($all | Where-Object { Client $_ }).Count -eq 3 } | Out-Null; $glass = Glass 'here'; $how = Kill-Ours; $left = [Gone]::Alpha($at['here'])
Start-Hypr | Out-Null; $ms = Until 8 { [Gone]::Alpha($at['here']) -eq 255 }; $known = Until 8 { @($all | Where-Object { Client $_ }).Count -eq 3 }
Check 'a new start makes it solid as well, and knows all three' ($glass -lt 200 -and $left -lt 200 -and $ms -ge 0 -and $known -ge 0) "$how; $glass, $left after the kill, then $([Gone]::Alpha($at['here'])) after $ms ms"

# ---- Killed right after a key hid something ----
$misses = @(); $said = @(foreach ($wait in 0, 3, 10, 30, 100) {
  Hypr-Do 'hl.dsp.focus({ workspace = 2 })'; Hypr-Do 'hl.dsp.focus({ workspace = 1 })'; Start-Sleep 1; Press 'Caps+2'; Start-Sleep -Milliseconds $wait
  $null = Kill-Ours; Start-Sleep -Milliseconds 500; $wrong = Trouble; $r = Give-Back; if ($r.code -or $wrong) { $misses += $wait }; "$wait ms: $(if ($wrong) { $wrong -join ' ' } else { 'all can be seen' })"
  Start-Hypr | Out-Null; Until 8 { @($all | Where-Object { Client $_ }).Count -eq 3 } | Out-Null
}); Check 'also when the kill comes right after a key' ($misses.Count -eq 0) ($said -join '; ')

# ---- One that was minimised ----
$null = [Gone]::ShowWindow([IntPtr]$at['later'], 6); Until 5 { (Client 'later').workspace.name -eq 'special:minimized' } | Out-Null; $where = (Client 'later').workspace.name; $how = Kill-Ours; $r = Give-Back; $low = [Gone]::IsIconic([IntPtr]$at['later'])
$null = [Gone]::ShowWindow([IntPtr]$at['later'], 9); Start-Sleep 1; $wrong = Trouble; Check 'one that was minimised stays so, and can be seen when it is brought back' ($where -eq 'special:minimized' -and $low -and $r.code -eq 0 -and $wrong.Count -eq 0) "it was on $where; $how; $($r.said); then: $($wrong -join '; ')"

# ---- And without Explorer ----
Start-Hypr | Out-Null; Until 8 { @($all | Where-Object { Client $_ }).Count -eq 3 } | Out-Null; $glass = Glass 'here'
$k = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon'; Set-ItemProperty $k AutoRestartShell 0 -Type DWord; $how = Kill-Ours; Stop-Process -Name explorer -Force; Start-Sleep 2; $wrong = Trouble; $r = Give-Back
Check 'without Explorer the same' ($glass -lt 200 -and $wrong.Count -eq 0 -and $r.code -eq 0 -and [Gone]::Alpha($at['here']) -eq 255) "$how; $($wrong -join '; '); $($r.said); opacity $glass, then $([Gone]::Alpha($at['here']))"
Set-ItemProperty $k AutoRestartShell 1 -Type DWord; Start-Process explorer.exe; Until 20 { [Desk]::FindWindowW('Shell_TrayWnd', [NullString]::Value) -ne [IntPtr]::Zero } | Out-Null
Copy-Item C:\t\run\hypr\rig\hyprland.log $Out -ErrorAction SilentlyContinue; Stop-Process -Name private -Force -ErrorAction SilentlyContinue; Close-Demos
