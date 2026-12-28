# A box or a list that closes because the user has gone elsewhere: every drop-down list, every picker. It closes and another window comes to the front in one
# moment, and whom the user went to keeps the keyboard. Noren asks for nobody then. When a box closes by a key it is the other way round: Windows gives the
# keyboard to whoever had it before (noren-probe-closes), and Noren gives it to the box's own window. The two look much the same from outside.
# Twenty rounds of each. The clicks of the first two come without the mouse having moved there, as from a finger: with a mouse that moves the focus follows it,
# and Noren itself asks for the neighbour before the click. That is done too, and there the keyboard has to be with the neighbour before the click already. rounds.txt has who was in front in each round, by the millisecond.
. C:\t\tiler\behind.ps1
. C:\t\hypr\tools.ps1; . $asNoren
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
Add-Type @'
using System; using System.Collections.Generic; using System.Diagnostics; using System.Runtime.InteropServices; using System.Text; using System.Threading;
public static class Lists {
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowExW(IntPtr of, IntPtr after, string c, string t); [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h); [DllImport("user32")] static extern bool IsWindow(IntPtr h);
  [DllImport("user32")] static extern IntPtr GetForegroundWindow(); [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n); [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  // How many lists of combo boxes can be seen.
  public static int Open() { int n = 0; for (var h = FindWindowExW(IntPtr.Zero, IntPtr.Zero, "ComboLBox", null); h != IntPtr.Zero; h = FindWindowExW(IntPtr.Zero, h, "ComboLBox", null)) if (IsWindowVisible(h)) n++; return n; }
  static string Front() { var h = GetForegroundWindow(); if (h == IntPtr.Zero) return "nobody"; var s = new StringBuilder(200); GetWindowTextW(h, s, 200); if (s.Length == 0) { GetClassNameW(h, s, 200); return s.Length > 0 ? "[" + s + "]" : IsWindow(h) ? "a window without a name" : "one that is gone"; } return s.ToString(); }
  static volatile bool on; static Thread watcher; static List<string> said;
  public static void Begin() { said = new List<string>(); on = true; var up = new ManualResetEvent(false); watcher = new Thread(delegate() { var w = Stopwatch.StartNew(); var last = ""; while (on) { var now = Front(); if (now != last) { said.Add(w.ElapsedMilliseconds + " " + now); last = now; up.Set(); } Thread.Sleep(0); } }); watcher.IsBackground = true; watcher.Priority = ThreadPriority.AboveNormal; watcher.Start(); up.WaitOne(); }
  public static string End() { on = false; watcher.Join(); return string.Join(", ", said.ToArray()); }
}
'@
function Key([int]$Code) { [Hyp]::Key($Code, $true); [Hyp]::Key($Code, $false) }
function Said([string]$Who) { @(Get-Content "$dir\$Who.txt" -ErrorAction SilentlyContinue) }
function Press-Here([int]$X, [int]$Y) { [Desk]::SetCursorPos($X, $Y) | Out-Null; [Desk]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [Desk]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero) }
function In-Front([string]$Title, [double]$Seconds = 2) { (Until $Seconds { (Foreground) -eq $Title }) -ge 0 }
# One round. What went wrong before the moment it is about, and what after it. From and To are the clock's, for the log.
function Try-Round($Kind) {
  $r = [pscustomobject]@{ Kind = $Kind.Name; Before = ''; After = ''; From = $null; To = $null; Story = ''; Asked = @(); Alone = '' }
  Hypr-Do "hl.dsp.focus({ window = 'title:^left$' })"; if (-not (In-Front 'left' 3)) { $r.Before = "the window did not come: '$(Foreground)' is in front"; return $r }; Start-Sleep -Milliseconds 150
  $left = (Said 'left').Count; $right = (Said 'right').Count; Key $Kind.Key
  $open = if ($Kind.List) { (Until 2 { [Lists]::Open() -eq 1 }) -ge 0 -and (Foreground) -eq 'left' } else { In-Front 'left box' }
  if (-not $open) { $r.Before = "it did not open: '$(Foreground)' is in front, $([Lists]::Open()) lists"; return $r }
  $there = Place 'right'; $x = $there.X + $there.W - 90; $y = $there.Y + $there.H - 90; Start-Sleep -Milliseconds 400
  if ([Desk]::At($x, $y).Title -ne 'right') { $r.Before = "'$([Desk]::At($x, $y).Title)' lies where the neighbour is to be clicked"; return $r }
  if ($Kind.Escape) {
    # The neighbour had the keyboard before the box has it again.
    Press-Here $x $y; if (-not (In-Front 'right')) { $r.Before = 'the click on the neighbour did not take'; return $r }; Start-Sleep -Milliseconds 200
    $box = Place 'left box'; if (-not $box) { $r.Before = 'the box did not stay'; return $r }; Press-Here ($box.X + 60) ($box.Y + 12); if (-not (In-Front 'left box')) { $r.Before = 'the click on the box did not take'; return $r }; Start-Sleep -Milliseconds 300
  } elseif (-not $(if ($Kind.List) { [Lists]::Open() -eq 1 } else { (Foreground) -eq 'left box' })) { $r.Before = 'it closed before anybody had gone elsewhere'; return $r }
  $goal = if ($Kind.Escape) { 'left' } else { 'right' }; [Lists]::Begin(); $r.From = Get-Date
  if ($Kind.Escape) { Key 0x1B } else {
    # The mouse goes from the box's own window to the neighbour and rests there. That alone brings the keyboard, so there is a letter before the click as well.
    if ($Kind.Moves) { [Desk]::SetCursorPos($there.X - $(if ($Kind.Rests) { 500 } else { 60 }), $y) | Out-Null; foreach ($i in 1..10) { [Desk]::mouse_event(1, 20, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 15 }; Start-Sleep -Milliseconds 1000; $front = Foreground; Key 0x5A; Start-Sleep -Milliseconds 150; $r.Alone = "$(if ($front) { $front } else { 'nobody' }), and the letter went to $(@(Said 'left' | Select-Object -Skip $left; Said 'right' | Select-Object -Skip $right) -like '*: z' -join ', ')" }
    Press-Here $x $y
  }
  $came = In-Front $goal; Key 0x58; Start-Sleep -Milliseconds 700; Key 0x59; Start-Sleep -Milliseconds 150; $r.To = Get-Date; $r.Story = [Lists]::End()
  $l = @(Said 'left' | Select-Object -Skip $left); $heard = @($l | Where-Object { $_ -like '*: *' }) + @(Said 'right' | Select-Object -Skip $right); $bad = @()
  $heard = @($heard -notlike '*: z')
  if (-not $came) { $bad += 'it did not come to the front' }
  if (($heard -join ', ') -ne "$($goal): x, $($goal): y") { $bad += "the letters x and y went to '$($heard -join ', ')'" }
  if ((Foreground) -ne $goal -or (Active) -ne $goal) { $bad += "in the end '$(Foreground)' is in front and '$(Active)' is active for the stand-in" }
  if (@($l | Where-Object { $_ -like '* closes' }).Count -ne 1 -or [Lists]::Open()) { $bad += "it did not close: $($l -join ', ')" }
  $r.After = $bad -join '; '; $r
}
$kinds = @(
  @{ Name = 'a box that closes as it loses the front, and a click on the neighbour'; Key = 0x71 }
  @{ Name = 'an open list, and a click on the neighbour'; Key = 0x75; List = $true }
  @{ Name = 'a box closed by Escape, with the neighbour the last in front before'; Key = 0x72; Escape = $true }
  @{ Name = 'a box that closes as it loses the front, and the mouse moves to the neighbour and clicks'; Key = 0x71; Moves = $true }
  @{ Name = 'an open list, and the mouse moves to the neighbour and clicks'; Key = 0x75; List = $true; Moves = $true }
  @{ Name = "a box that closes as it loses the front, and the mouse rests on the box's own window before the click"; Key = 0x71; Moves = $true; Rests = $true }
)
$times = 20; $env:WINMAKASE_PROFILE = '1'; Start-Hypr
foreach ($t in @('left', 'SteelBlue'), @('right', 'DarkOrange')) { Start-Process "$dir\$($t[0]).exe" -ArgumentList $t[0], $t[1], "$dir\$($t[0]).txt" | Out-Null; if ((Until 15 { (Active) -eq $t[0] }) -lt 0) { throw "NOT A RESULT: '$($t[0])' did not open" } }; Start-Sleep 1
$rounds = @(foreach ($kind in $kinds) { foreach ($i in 1..$times) { Try-Round $kind }; Shot "after-$($kinds.IndexOf($kind) + 1)" | Out-Null })
# A request that Windows does not agree to is written 900 ms after it was made. The line has the time at which it was made, and how long it stood.
Start-Sleep 2; $asked = @(Get-ChildItem C:\t\home\.local\state\winmakase\logs\hypr-*.log | Sort-Object Name | Get-Content | Where-Object { $_ -match ' noren-focus ' } | ForEach-Object {
    if ($_ -match '^(\S{23})\S* .* us=(\d+) .*class=(\S+)') { $from = [datetime]::ParseExact($Matches[1], 'yyyy-MM-ddTHH:mm:ss.fff', $null); [pscustomobject]@{ From = $from; To = $from.AddMilliseconds([int]$Matches[2] / 1000); Who = $Matches[3] } } })
foreach ($r in $rounds) { if ($r.From) { $r.Asked = @($asked | Where-Object { $_.To -ge $r.From -and $_.From -le $r.To } | ForEach-Object { $_.Who }) } }
$rounds | ForEach-Object { "$($_.Kind): $(if ($_.Before) { "NOT DONE, $($_.Before)" } elseif ($_.After) { "WRONG, $($_.After)" } else { 'right' }); asked for: $(if ($_.Asked) { $_.Asked -join ', ' } else { 'nobody' }); $(if ($_.Alone) { "after a second of the mouse alone: $($_.Alone); " })in front: $($_.Story)" } | Set-Content "$Out\rounds.txt"
function Sum-Up($Of) { ($Of | Group-Object | ForEach-Object { "$($_.Count) times $($_.Name)" }) -join '; ' }
foreach ($kind in $kinds) {
  $of = @($rounds | Where-Object { $_.Kind -eq $kind.Name }); $done = @($of | Where-Object { -not $_.Before }); $wrong = @($done | Where-Object { $_.After }); $who = if ($kind.Escape) { "the box's own window" } else { 'the neighbour' }
  Check "$($kind.Name): set up as meant" ($done.Count -eq $times) "$($done.Count) of $times. $(Sum-Up @($of | Where-Object { $_.Before } | ForEach-Object { $_.Before }))"
  Check "$($kind.Name): $who has the keyboard and hears what is typed" ($done.Count -and -not $wrong) "$($done.Count - $wrong.Count) of $($done.Count). $(Sum-Up @($wrong | ForEach-Object { $_.After }))"
  $names = @($done | ForEach-Object { if ($_.Asked) { $_.Asked -join ' and ' } else { 'nobody' } }); $not = @($done | Where-Object { $a = $_.Asked; if ($kind.Escape) { $a -contains 'right' } else { $a.Count } })
  # On its way the mouse is over the box's own window first, and Noren may well ask for that. What counts is who has the keyboard when the mouse rests.
  if ($kind.Moves) { $rest = if ($kind.Rests) { 'left' } else { 'right' }; $not = @($done | Where-Object { $_.Alone -ne "$rest, and the letter went to $($rest): z" }); Check "$($kind.Name): the mouse alone has brought the keyboard, a second later" ($done.Count -and -not $not) "$(Sum-Up @($done | ForEach-Object { $_.Alone })). Noren asked for: $(Sum-Up $names)" }
  else { Check "$($kind.Name): Noren asks for $(if ($kind.Escape) { 'nobody else' } else { 'nobody' })" ($done.Count -and -not $not) (Sum-Up $names) }
  Note "  a round, $($kind.Name)" $(if ($wrong) { $wrong[0].Story } elseif ($done) { $done[0].Story } else { 'none' })
}
Copy-Item "$dir\*.txt" $Out; Copy-Item C:\t\run\hypr\rig\hyprland.log $Out -ErrorAction SilentlyContinue; Copy-Item C:\t\home\.local\state\winmakase\logs\hypr-*.log $Out -ErrorAction SilentlyContinue
Hypr-Do 'hl.dsp.exit()'; Until 8 { -not (Get-Process winmakase-hypr -ErrorAction SilentlyContinue) } | Out-Null; Get-Process left, right -ErrorAction SilentlyContinue | Stop-Process -Force
