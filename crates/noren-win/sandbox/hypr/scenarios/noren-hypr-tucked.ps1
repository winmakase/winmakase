# A window with a search box open is minimised and comes back. Windows takes the box off the screen with it and brings it back, and nobody has opened anything then:
# who had the keyboard has it again. A box that its program hides and shows by itself is opened again, and has the keyboard as any new one. Ten rounds of each with
# Noren, and then the same without, as Windows has it by itself. The program does it all on a key, so that it may, as one the user has just typed into.
. C:\t\tiler\behind.ps1
. C:\t\hypr\tools.ps1; . $asNoren
$dir = 'C:\t\run\tucked'; New-Item -ItemType Directory -Force $dir | Out-Null
# F2 opens the box, F5 minimises the window for 700 ms, F6 hides the box for 500, Escape closes it.
Add-Type -OutputAssembly "$dir\one.exe" -OutputType WindowsApplication -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition @'
using System; using System.Drawing; using System.IO; using System.Windows.Forms;
class One : Form {
  static string file; Form box;
  static void Say(string s) { File.AppendAllText(file, s + "\r\n"); }
  void Hears(Form f) { f.KeyPreview = true; f.KeyPress += (s, e) => { if (char.IsLetter(e.KeyChar)) Say(f.Text + ": " + e.KeyChar); }; f.KeyDown += (s, e) => Do(e.KeyCode); }
  static void Later(int ms, Action what) { var t = new Timer { Interval = ms }; t.Tick += (s, e) => { t.Stop(); what(); }; t.Start(); }
  void Do(Keys k) {
    if (k == Keys.F2 && box == null) {
      box = new Form { Text = "one search", Width = 320, Height = 160, FormBorderStyle = FormBorderStyle.FixedDialog, MinimizeBox = false, MaximizeBox = false, ShowInTaskbar = false, StartPosition = FormStartPosition.Manual, Location = new Point(Left + 60, Top + 90), BackColor = Color.Khaki };
      box.Controls.Add(new TextBox { Dock = DockStyle.Bottom }); Hears(box); box.FormClosed += (s, e) => { box = null; Say("box closes"); }; box.Show(this); Say("box opens");
    }
    if (k == Keys.F5) { WindowState = FormWindowState.Minimized; Say("down"); Later(700, () => { WindowState = FormWindowState.Normal; Say("up"); }); }
    if (k == Keys.F6 && box != null) { box.Hide(); Say("box hidden"); Later(500, () => { box.Show(this); box.Activate(); Say("box shown"); }); }
    if (k == Keys.Escape && box != null) box.Close();
  }
  One() { Text = "one"; BackColor = Color.SteelBlue; Width = 700; Height = 500; Controls.Add(new TextBox { Dock = DockStyle.Bottom }); Hears(this); }
  [STAThread] static void Main(string[] a) { file = a[0]; Application.EnableVisualStyles(); Application.Run(new One()); }
}
'@
function Key([int]$Code) { [Hyp]::Key($Code, $true); [Hyp]::Key($Code, $false) }
function Said { @(Get-Content "$dir\one.txt" -ErrorAction SilentlyContinue) }
function In-Front([string]$Title, [double]$Seconds = 2) { (Until $Seconds { (Foreground) -eq $Title }) -ge 0 }
function Press-On([string]$Title, [int]$Right, [int]$Up) { $p = Place $Title; [Desk]::SetCursorPos($p.X + $p.W - $Right, $p.Y + $p.H - $Up) | Out-Null; [Desk]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [Desk]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero) }
# Who hears a letter a second after it is all there again. Bad says what went wrong before that, and then the round says nothing about it.
function Try-Round([int]$Code, [bool]$BoxHasIt) {
  Key 0x1B; Start-Sleep -Milliseconds 300; if (-not (In-Front 'one')) { Press-On 'one' 80 80 }; if (-not (In-Front 'one')) { return [pscustomobject]@{ Bad = "'$(Foreground)' is in front at the start"; To = '' } }
  Key 0x71; if (-not (In-Front 'one search')) { return [pscustomobject]@{ Bad = "the box did not come: '$(Foreground)'"; To = '' } }; Start-Sleep -Milliseconds 300
  if (-not $BoxHasIt) { Press-On 'one' 80 80; if (-not (In-Front 'one')) { return [pscustomobject]@{ Bad = 'the click on the window did not take'; To = '' } }; Start-Sleep -Milliseconds 300 }
  $n = (Said).Count; Key $Code; $last = if ($Code -eq 0x74) { 'up' } else { 'box shown' }; if ((Until 4 { @(Said | Select-Object -Skip $n) -contains $last }) -lt 0) { return [pscustomobject]@{ Bad = "it did not get to '$last'"; To = '' } }
  Start-Sleep 1; if (-not (Place 'one search')) { return [pscustomobject]@{ Bad = 'the box did not come back'; To = '' } }
  Key 0x58; Start-Sleep -Milliseconds 200; $heard = @(Said | Select-Object -Skip $n) -like '*: x'
  [pscustomobject]@{ Bad = ''; To = "$(if ($heard) { ($heard -join ', ').Replace(': x', '') } else { 'nobody' })" }
}
$kinds = @(@{ Name = 'the window had the keyboard, and is minimised and back'; Code = 0x74; Box = $false; Goal = 'one' }, @{ Name = 'the box had it, and the window is minimised and back'; Code = 0x74; Box = $true; Goal = 'one search' }, @{ Name = 'the window had it, and the program hides the box and shows it again'; Code = 0x75; Box = $false; Goal = 'one search' })
$env:WINMAKASE_PROFILE = '1'; $times = 10; $all = @{}; Start-Hypr
Start-Process "$dir\one.exe" -ArgumentList "$dir\one.txt" | Out-Null; if ((Until 15 { (Active) -eq 'one' }) -lt 0) { throw "NOT A RESULT: 'one' did not open" }; Start-Sleep 1
foreach ($who in 'with Noren', 'without') {
  if ($who -eq 'without') { Hypr-Do 'hl.dsp.exit()'; Until 8 { -not (Get-Process winmakase-hypr -ErrorAction SilentlyContinue) } | Out-Null; Start-Sleep 1 }
  foreach ($kind in $kinds) { $all["$who, $($kind.Name)"] = @(foreach ($i in 1..$times) { Try-Round $kind.Code $kind.Box }); Shot "$(if ($who -eq 'without') { 'without' } else { 'noren' })-$($kinds.IndexOf($kind) + 1)" | Out-Null }
}
function Count-Up($Rounds) { ($Rounds | Group-Object { if ($_.Bad) { "NO ROUND: $($_.Bad)" } else { $_.To } } | ForEach-Object { "$($_.Count) times $($_.Name)" }) -join '; ' }
foreach ($kind in $kinds) {
  $with = $all["with Noren, $($kind.Name)"]; $without = $all["without, $($kind.Name)"]; Note "without Noren, $($kind.Name)" "the letter went to: $(Count-Up $without)"
  Check "$($kind.Name): the $(if ($kind.Goal -eq 'one') { 'window' } else { 'box' }) has the keyboard" (@($with | Where-Object { -not $_.Bad -and $_.To -eq $kind.Goal }).Count -eq $times) "the letter went to: $(Count-Up $with)"
}
Copy-Item "$dir\one.txt" $Out; Stop-Process -Name one -Force -ErrorAction SilentlyContinue
