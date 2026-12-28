# Who has the keyboard after a click.
#
# The first click on a window that has never been in front since it opened, and Super+W after it (clicked.ps1): with the keyboard following the mouse, as Omarchy has it,
# and without. Then a click is all there is, and Windows doesn't always tell of the window that it brings to the front.
#
# A box or a list that closes because the user has gone elsewhere: every drop-down list, every picker. It closes and another window comes to the front in one
# moment, and whom the user went to keeps the keyboard. Noren asks for nobody else then, and for them only if Windows tells of the mouse coming there. When a box closes by a key it is the other way round: Windows gives the
# keyboard to whoever had it before (noren-probe-closes), and Noren gives it to the box's own window. The two look much the same from outside.
# Two rounds of each. The clicks of the first two come without the mouse having moved there, as from a finger: with a mouse that moves the focus follows it,
# and Noren itself asks for the neighbour before the click. That is done too, and there the keyboard has to be with the neighbour before the click already. rounds.txt has who was in front in each round, by the millisecond.
# In the last kind the mouse goes from the box onto the box's own window. It has to come from there: a window gets the keyboard only when the mouse comes onto it from another one, as in Hyprland
# (tests/hyprkey, sheet focus), and Noren puts the mouse on the box's own window itself as the round begins. While it only moved about on that one, Noren asked for nobody, and rightly (noren-hypr-clicked-1226-000542).
# Red means: Super+W behind a click closes another window than the one that was clicked, or a box or a list that closes takes the keyboard from the window the user went to.
# Must have run: winmakase-hypr
# Takes long: 16 windows are opened for one click each, as one that has been in front before is no longer what this is about
. C:\t\tiler\behind.ps1
. C:\t\hypr\tools.ps1; . $asNoren
. C:\t\tiler\apps.ps1
. C:\t\tiler\clicked.ps1

# ---- A box or a list that closes because the user has gone elsewhere ----

$dir = 'C:\t\run\dropdown'; New-Item -ItemType Directory -Force $dir | Out-Null
# F2 opens a box that closes itself when it is no longer in front, F3 one that stays until Escape, F6 the list of a combo box, which is a window of its own.
Add-Type -OutputAssembly "$dir\left.exe" -OutputType WindowsApplication -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition @'
using System; using System.Drawing; using System.IO; using System.Windows.Forms;
class Drop : Form {
  static string file; ComboBox list = new ComboBox { Dock = DockStyle.Top, DropDownStyle = ComboBoxStyle.DropDownList };
  static void Say(string s) { File.AppendAllText(file, s + "\r\n"); }
  static void Hears(Form f) { f.KeyPreview = true; f.KeyPress += (s, e) => { if (char.IsLetter(e.KeyChar)) Say(f.Text + ": " + e.KeyChar); }; }
  Drop(string title, string colour) {
    Text = title; BackColor = Color.FromName(colour); Width = 700; Height = 500; Controls.Add(new TextBox { Dock = DockStyle.Bottom }); Controls.Add(list); Hears(this);
    for (int i = 1; i <= 8; i++) list.Items.Add("line " + i);
    list.DropDown += (s, e) => Say("list opens"); list.DropDownClosed += (s, e) => Say("list closes");
    KeyDown += (s, e) => { if (e.KeyCode == Keys.F2) Box(true); if (e.KeyCode == Keys.F3) Box(false); if (e.KeyCode == Keys.F6) { list.Focus(); list.DroppedDown = true; } };
  }
  void Box(bool shy) {
    var b = new Form { Text = Text + " box", Width = 320, Height = 220, FormBorderStyle = FormBorderStyle.FixedDialog, MinimizeBox = false, MaximizeBox = false, ShowInTaskbar = false, StartPosition = FormStartPosition.Manual, Location = new Point(Left + 80, Top + 160), BackColor = Color.Khaki };
    b.Controls.Add(new TextBox { Dock = DockStyle.Bottom }); Hears(b); b.FormClosed += (s, e) => Say("box closes"); b.KeyDown += (s, e) => { if (e.KeyCode == Keys.Escape) b.Close(); };
    if (shy) b.Deactivate += (s, e) => b.Close(); b.Show(this); Say("box opens");
  }
  [STAThread] static void Main(string[] a) { file = a[2]; Application.EnableVisualStyles(); Application.Run(new Drop(a[0], a[1])); }
}
'@
# The stand-in names a window's class after its program, and so its log says which of the two it asked for.
Copy-Item "$dir\left.exe" "$dir\right.exe"
Add-Type -ReferencedAssemblies System.Windows.Forms @'
using System; using System.Collections.Generic; using System.Diagnostics; using System.Runtime.InteropServices; using System.Text; using System.Threading;
public static class Lists {
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowExW(IntPtr of, IntPtr after, string c, string t); [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h); [DllImport("user32")] static extern bool IsWindow(IntPtr h);
  [DllImport("user32")] static extern IntPtr GetForegroundWindow(); [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n); [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  // How many lists of combo boxes can be seen.
  public static int Open() { int n = 0; for (var h = FindWindowExW(IntPtr.Zero, IntPtr.Zero, "ComboLBox", null); h != IntPtr.Zero; h = FindWindowExW(IntPtr.Zero, h, "ComboLBox", null)) if (IsWindowVisible(h)) n++; return n; }
  [StructLayout(LayoutKind.Sequential)] struct P { public int x, y; } [DllImport("user32")] static extern bool GetCursorPos(out P p); [DllImport("user32")] static extern IntPtr WindowFromPoint(P p); [DllImport("user32")] static extern IntPtr GetAncestor(IntPtr h, uint what);
  // The window that the mouse is on.
  public static string Under() { P p; GetCursorPos(out p); return Name(GetAncestor(WindowFromPoint(p), 2)); }
  static string Front() { return Name(GetForegroundWindow()); }
  static string Name(IntPtr h) { if (h == IntPtr.Zero) return "nobody"; var s = new StringBuilder(200); GetWindowTextW(h, s, 200); if (s.Length == 0) { GetClassNameW(h, s, 200); return s.Length > 0 ? "[" + s + "]" : IsWindow(h) ? "a window without a name" : "one that is gone"; } return s.ToString(); }
  // Whether Windows tells of the mouse going anywhere (raw input), which is all that Noren hears of it. A click alone is no movement, nor is what the stand-in makes up.
  [StructLayout(LayoutKind.Sequential)] struct Hears { public ushort page, usage; public uint flags; public IntPtr window; } [DllImport("user32")] static extern bool RegisterRawInputDevices(ref Hears d, uint n, uint size); [DllImport("user32")] static extern uint GetRawInputData(IntPtr h, uint what, byte[] to, ref uint size, uint head);
  static readonly List<string> told = new List<string>(); static Stopwatch clock = Stopwatch.StartNew(); static Thread ear; static Ear held; // or the garbage collector takes it, and its window with it
  class Ear : System.Windows.Forms.NativeWindow {
    protected override void WndProc(ref System.Windows.Forms.Message m) {
      if (m.Msg == 0xFF) { int head = 8 + 2 * IntPtr.Size; var b = new byte[256]; uint size = 256;
        if (GetRawInputData(m.LParam, 0x10000003, b, ref size, (uint)head) != uint.MaxValue && BitConverter.ToInt32(b, 0) == 0) {
          bool placed = (BitConverter.ToUInt16(b, head) & 1) != 0; int x = BitConverter.ToInt32(b, head + 12), y = BitConverter.ToInt32(b, head + 16); uint extra = BitConverter.ToUInt32(b, head + 20);
          if ((placed || x != 0 || y != 0) && extra != 6379) lock (told) told.Add("after " + clock.ElapsedMilliseconds + " ms " + (placed ? "to " : "by ") + x + ", " + y); } }
      base.WndProc(ref m); }
  }
  public static string Listen() { string why = ""; var up = new ManualResetEvent(false); ear = new Thread(delegate() { var e = held = new Ear(); e.CreateHandle(new System.Windows.Forms.CreateParams()); var d = new Hears { page = 1, usage = 2, flags = 0x100, window = e.Handle }; if (!RegisterRawInputDevices(ref d, 1, (uint)Marshal.SizeOf(typeof(Hears)))) why = "Windows does not let it"; up.Set(); System.Windows.Forms.Application.Run(); }); ear.IsBackground = true; ear.SetApartmentState(ApartmentState.STA); ear.Start(); up.WaitOne(); return why; }
  public static string[] Told() { lock (told) return told.ToArray(); }
  static volatile bool on; static Thread watcher; static List<string> said;
  public static void Begin() { lock (told) { told.Clear(); clock = Stopwatch.StartNew(); } said = new List<string>(); on = true; var up = new ManualResetEvent(false); watcher = new Thread(delegate() { var w = Stopwatch.StartNew(); var last = ""; while (on) { var now = Front(); if (now != last) { said.Add(w.ElapsedMilliseconds + " " + now); last = now; up.Set(); } Thread.Sleep(0); } }); watcher.IsBackground = true; watcher.Priority = ThreadPriority.AboveNormal; watcher.Start(); up.WaitOne(); }
  public static string End() { on = false; watcher.Join(); return string.Join(", ", said.ToArray()); }
}
'@
function Key([int]$Code) { [Hyp]::Key($Code, $true); [Hyp]::Key($Code, $false) }
function Said([string]$Who) { @(Get-Content "$dir\$Who.txt" -ErrorAction SilentlyContinue) }
function Press-Here([int]$X, [int]$Y) { [Desk]::SetCursorPos($X, $Y) | Out-Null; [Desk]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [Desk]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero) }
function In-Front([string]$Title, [double]$Seconds = 2) { (Until $Seconds { (Foreground) -eq $Title }) -ge 0 }
# One round. What went wrong before the moment it is about, and what after it. From and To are the clock's, for the log.
function Try-Round($Kind) {
  $r = [pscustomobject]@{ Kind = $Kind.Name; Before = ''; After = ''; From = $null; To = $null; Story = ''; Asked = @(); Alone = ''; Way = ''; Told = @() }
  Hypr-Do "hl.dsp.focus({ window = 'title:^left$' })"; if (-not (In-Front 'left' 3)) { $r.Before = "the window did not come: '$(Foreground)' is in front"; return $r }; Start-Sleep -Milliseconds 150
  $left = (Said 'left').Count; $right = (Said 'right').Count; Key $Kind.Key
  $open = if ($Kind.List) { (Until 2 { [Lists]::Open() -eq 1 }) -ge 0 -and (Foreground) -eq 'left' } else { In-Front 'left box' }
  if (-not $open) { $r.Before = "it did not open: '$(Foreground)' is in front, $([Lists]::Open()) lists"; return $r }
  $r.Way = "the mouse was on '$([Lists]::Under())' as it opened"; $there = Place 'right'; $x = $there.X + $there.W - 90; $y = $there.Y + $there.H - 90; Start-Sleep -Milliseconds 400
  if ([Desk]::At($x, $y).Title -ne 'right') { $r.Before = "'$([Desk]::At($x, $y).Title)' lies where the neighbour is to be clicked"; return $r }
  if ($Kind.Escape) {
    # The neighbour had the keyboard before the box has it again.
    Press-Here $x $y; if (-not (In-Front 'right')) { $r.Before = 'the click on the neighbour did not take'; return $r }; Start-Sleep -Milliseconds 200
    $box = Place 'left box'; if (-not $box) { $r.Before = 'the box did not stay'; return $r }; Press-Here ($box.X + 60) ($box.Y + 12); if (-not (In-Front 'left box')) { $r.Before = 'the click on the box did not take'; return $r }; Start-Sleep -Milliseconds 300
  } elseif (-not $(if ($Kind.List) { [Lists]::Open() -eq 1 } else { (Foreground) -eq 'left box' })) { $r.Before = 'it closed before anybody had gone elsewhere'; return $r }
  if ($Kind.Moves) {
    # From the box onto its own window, or from that one onto the neighbour: 200 pixels, of which the first lie on the window that it comes from. Noren has seen it there before it goes on, as it looks every 8 ms while the mouse moves.
    $from, $onto = if ($Kind.Rests) { 'left box', 'left' } else { 'left', 'right' }; $box = Place 'left box'; if ($Kind.Rests) { [Desk]::SetCursorPos($box.X + 160, $box.Y + $box.H - 30) | Out-Null } else { [Desk]::SetCursorPos($there.X - 60, $y) | Out-Null }
    [Desk]::mouse_event(1, 1, 1, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 100; $r.Way += ", on '$([Lists]::Under())' before it went"; if ([Lists]::Under() -ne $from) { $r.Before = "the mouse was to come from '$from': $($r.Way)"; return $r }
  }
  $goal = if ($Kind.Escape) { 'left' } else { 'right' }; [Lists]::Begin(); $r.From = Get-Date
  if ($Kind.Escape) { Key 0x1B } else {
    # The mouse goes there and rests. That alone brings the keyboard, so there is a letter before the click as well.
    if ($Kind.Moves) {
      foreach ($i in 1..10) { if ($Kind.Rests) { [Desk]::mouse_event(1, 0, 20, 0, [UIntPtr]::Zero) } else { [Desk]::mouse_event(1, 20, 0, 0, [UIntPtr]::Zero) }; Start-Sleep -Milliseconds 15 }
      Start-Sleep -Milliseconds 1000; $rests = [Lists]::Under(); $r.Way += ", and rested on '$rests'"; if ($rests -ne $onto) { [Lists]::End() | Out-Null; $r.Before = "the mouse was to rest on '$onto': $($r.Way)"; return $r }
      $front = Foreground; Key 0x5A; Start-Sleep -Milliseconds 150; $r.Alone = "$(if ($front) { $front } else { 'nobody' }), and the letter went to $(@(Said 'left' | Select-Object -Skip $left; Said 'right' | Select-Object -Skip $right) -like '*: z' -join ', ')"
    }
    Press-Here $x $y
  }
  $came = In-Front $goal; Key 0x58; Start-Sleep -Milliseconds 700; Key 0x59; Start-Sleep -Milliseconds 150; $r.To = Get-Date; $r.Story = [Lists]::End(); $r.Told = @([Lists]::Told())
  $l = @(Said 'left' | Select-Object -Skip $left); $heard = @($l | Where-Object { $_ -like '*: *' }) + @(Said 'right' | Select-Object -Skip $right); $bad = @()
  $heard = @($heard -notlike '*: z')
  if (-not $came) { $bad += 'it did not come to the front' }
  if (($heard -join ', ') -ne "$($goal): x, $($goal): y") { $bad += "the letters x and y went to '$($heard -join ', ')'" }
  if ((Foreground) -ne $goal -or (Active) -ne $goal) { $bad += "in the end '$(Foreground)' is in front and '$(Active)' is active for the stand-in" }
  if (@($l | Where-Object { $_ -like '* closes' }).Count -ne 1 -or [Lists]::Open()) { $bad += "it did not close: $($l -join ', ')" }
  $r.After = $bad -join '; '
  $r
}
$kinds = @(
  @{ Name = 'a box that closes as it loses the front, and a click on the neighbour'; Key = 0x71 }
  @{ Name = 'an open list, and a click on the neighbour'; Key = 0x75; List = $true }
  @{ Name = 'a box closed by Escape, with the neighbour the last in front before'; Key = 0x72; Escape = $true }
  @{ Name = 'a box that closes as it loses the front, and the mouse moves to the neighbour and clicks'; Key = 0x71; Moves = $true }
  @{ Name = 'an open list, and the mouse moves to the neighbour and clicks'; Key = 0x75; List = $true; Moves = $true }
  @{ Name = "a box that closes as it loses the front, and the mouse rests on the box's own window before the click"; Key = 0x71; Moves = $true; Rests = $true }
)
$times = 2; $env:WINMAKASE_PROFILE = '1'; Start-Hypr; $deaf = [Lists]::Listen(); if ($deaf) { throw "NOT A RESULT: nobody hears the mouse: $deaf" }
foreach ($t in @('left', 'SteelBlue'), @('right', 'DarkOrange')) { Start-Process "$dir\$($t[0]).exe" -ArgumentList $t[0], $t[1], "$dir\$($t[0]).txt" | Out-Null; Come-Up $t[0] }; Start-Sleep 1
$rounds = @(foreach ($kind in $kinds) { foreach ($i in 1..$times) { Try-Round $kind }; Shot "after-$($kinds.IndexOf($kind) + 1)" | Out-Null })
# A request that Windows does not agree to is written 900 ms after it was made. The line has the time at which it was made, and how long it stood.
Start-Sleep 2; $asked = @(Get-ChildItem C:\t\home\.local\state\winmakase\logs\hypr-*.log | Sort-Object CreationTime | Get-Content | Where-Object { $_ -match ' noren-focus ' } | ForEach-Object {
    if ($_ -match '^(\S{23})\S* .* us=(\d+) .*class=(\S+)') { $from = [datetime]::ParseExact($Matches[1], 'yyyy-MM-ddTHH:mm:ss.fff', $null); [pscustomobject]@{ From = $from; To = $from.AddMilliseconds([int]$Matches[2] / 1000); Who = $Matches[3] } } })
# Every round begins with a request for the first window. The look that finds nobody asked for has to find those.
$first = @($asked | Where-Object { $_.Who -eq 'left' }).Count; Must 'set-up: the log has the requests that the rounds begin with' ($first -ge $times) "$first of $($asked.Count) are for the first window"
foreach ($r in $rounds) { if ($r.From) { $r.Asked = @($asked | Where-Object { $_.To -ge $r.From -and $_.From -le $r.To } | ForEach-Object { $_.Who }) } }
$rounds | ForEach-Object { "$($_.Kind): $(if ($_.Before) { "NOT DONE, $($_.Before)" } elseif ($_.After) { "WRONG, $($_.After)" } else { 'right' }); asked for: $(if ($_.Asked) { $_.Asked -join ', ' } else { 'nobody' }); $($_.Way); $(if ($_.Alone) { "after a second of the mouse alone: $($_.Alone); " })in front: $($_.Story); Windows told of the mouse $($_.Told.Count) times$(if ($_.Told) { ", first $($_.Told[0])" })" } | Set-Content "$Out\rounds.txt"
# Or a round in which nobody hears of the mouse would mean nothing.
$moved = @($rounds | Where-Object { $_.Alone }); $heard = @($moved | Where-Object { $_.Told.Count }); Must 'set-up: when the mouse moves, Windows tells of it' ($moved.Count -and $heard.Count -eq $moved.Count) "in $($heard.Count) of $($moved.Count) rounds"
function Sum-Up($Of) { ($Of | Group-Object | ForEach-Object { "$($_.Count) times $($_.Name)" }) -join '; ' }
foreach ($kind in $kinds) {
  $of = @($rounds | Where-Object { $_.Kind -eq $kind.Name }); $done = @($of | Where-Object { -not $_.Before }); $wrong = @($done | Where-Object { $_.After }); $who = if ($kind.Escape) { "the box's own window" } else { 'the neighbour' }
  Check "$($kind.Name): set up as meant" ($done.Count -eq $times) "$($done.Count) of $times. $(Sum-Up @($of | Where-Object { $_.Before } | ForEach-Object { $_.Before }))"
  Check "$($kind.Name): $who has the keyboard and hears what is typed" ($done.Count -and -not $wrong) "$($done.Count - $wrong.Count) of $($done.Count). $(Sum-Up @($wrong | ForEach-Object { $_.After }))"
  $names = @($done | ForEach-Object { if ($_.Asked) { $_.Asked -join ' and ' } else { 'nobody' } }); $not = @($done | Where-Object { $a = $_.Asked; if ($kind.Escape) { $a -contains 'right' } else { @($a -ne 'right').Count -or ($a -contains 'right' -and -not $_.Told.Count) } })
  # On its way the mouse is over the box's own window first, and Noren may well ask for that. What counts is who has the keyboard when the mouse rests.
  if ($kind.Moves) { $rest = if ($kind.Rests) { 'left' } else { 'right' }; $not = @($done | Where-Object { $_.Alone -ne "$rest, and the letter went to $($rest): z" }); Check "$($kind.Name): the mouse alone has brought the keyboard, a second later" ($done.Count -and -not $not) "$(Sum-Up @($done | ForEach-Object { $_.Alone })). Noren asked for: $(Sum-Up $names)" }
  elseif ($kind.Escape) { Check "$($kind.Name): Noren asks for nobody else" ($done.Count -and -not $not) (Sum-Up $names) }
  # Windows brings the clicked window to the front by itself. But when it tells of the mouse coming onto that window, before it has done so, the keyboard follows the mouse there and Noren is right to ask (noren-hypr-clicked-1226-022257, noren-hypr-dropdown-1226-043525).
  else { Check "$($kind.Name): Noren asks for nobody, or for the neighbour if Windows told of the mouse, and never for anybody else" ($done.Count -and -not $not) "for the neighbour in $(@($done | Where-Object { $_.Asked -contains 'right' }).Count) of $($done.Count) rounds. Windows told of the mouse in $(@($done | Where-Object { $_.Told.Count }).Count). $(Sum-Up $names)" }
  Note "  a round, $($kind.Name)" $(if ($wrong) { $wrong[0].Story } elseif ($done) { $done[0].Story } else { 'none' })
}
Copy-Item "$dir\*.txt" $Out; Copy-Item C:\t\run\hypr\rig\hyprland.log $Out -ErrorAction SilentlyContinue; Copy-Item C:\t\home\.local\state\winmakase\logs\hypr-*.log $Out -ErrorAction SilentlyContinue
Get-Process left, right -ErrorAction SilentlyContinue | Stop-Process -Force; Until 5 { -not @(Hyprctl clients | ForEach-Object { $_ }).Count } | Out-Null

# ---- The first click on a window that has never been in front ----

$script:apps = @()
# Without the mouse that is followed a click is all there is, and "quiet" is the kind that Windows tells nobody of. That fault came now and then, so there are six of it.
foreach ($mode in 1, 0) {
  [Desk]::Request($hyprPipe, "eval hl.config({ input = { follow_mouse = $mode } })") | Out-Null; Start-Sleep -Milliseconds 500
  $waits, $hurries, $rounds = if ($mode) { ('quiet', 'focuses', 'calls'), ('quiet', 'calls'), 2 } else { @(), 'quiet', 6 }
  First-Clicks "follow-$mode" $waits $hurries $rounds { param($Name, $More) $a = Open-App $Name $More; $script:apps += $a; $address = '0x{0:x}' -f $a.Handle; Until 5 { @(Hyprctl clients | ForEach-Object { $_ } | Where-Object { $_.address -eq $address }).Count } | Out-Null; $a.Handle } {
    $a = (Hyprctl activewindow).address; if ($a) { [Convert]::ToInt64($a, 16) } else { 0 } } { Press 'Super+W' } { Start-Sleep -Milliseconds 150 } -Quick "$(Code 'Super') 87"
}
Copy-Item C:\t\run\hypr\rig\hyprland.log, C:\t\home\.local\state\winmakase\logs\hypr-*.log $Out -Force; Hypr-Do 'hl.dsp.exit()'; Until 8 { -not (Get-Process winmakase-hypr -ErrorAction SilentlyContinue) } | Out-Null; Close-Apps $script:apps
