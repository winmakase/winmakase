# A window whose message box is open takes no key, so whoever goes to it has to come out at the box: the last one, when a box has a box of
# its own or a window has two. By name, by keys, by a workspace, by the mouse and as another window closes. Each time the box is answered
# with a letter and the program says what it heard; then the first box and at last the window itself have the keyboard again.
. C:\t\tiler\behind.ps1
. C:\t\hypr\tools.ps1; . $asNoren
$dir = 'C:\t\run\boxes'; New-Item -ItemType Directory -Force $dir | Out-Null
# "nested": the question belongs to the first box. "both": both belong to the window, and the first still takes keys. "off": the same, with
# the first box switched off as well while the question is there, as Windows Forms has it. "at once": the question comes with the window.
Add-Type -OutputAssembly "$dir\boxes.exe" -OutputType WindowsApplication -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition @'
using System; using System.Drawing; using System.IO; using System.Runtime.InteropServices; using System.Threading; using System.Windows.Forms;
class Boxes : Form {
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int MessageBoxW(IntPtr h, string s, string t, uint f);
  [DllImport("user32")] static extern bool EnableWindow(IntPtr h, bool on);
  static string title, kind, file; static int gap;
  static void Say(string s) { File.AppendAllText(file, s + "\r\n"); }
  static void Hears(Form f, string who) { var t = new TextBox { Dock = DockStyle.Bottom }; t.KeyPress += (s, e) => Say(who + " " + e.KeyChar); f.Controls.Add(t); }
  static void Question(IntPtr of) { Say("2 " + (MessageBoxW(of, "Really?", title + " 2", 4) == 7 ? "No" : "Yes")); }
  protected override void OnShown(EventArgs e) { if (kind == "atonce") { Update(); Thread.Sleep(gap); Question(Handle); Say("end"); Close(); } else BeginInvoke(new Action(Ask)); }
  void Ask() {
    var first = new Form { Text = title + " 1", Width = 460, Height = 260, FormBorderStyle = FormBorderStyle.FixedDialog, MinimizeBox = false, MaximizeBox = false, StartPosition = FormStartPosition.CenterScreen, KeyPreview = true, BackColor = Color.Khaki };
    Hears(first, "1"); first.KeyDown += (s, e) => { if (e.KeyCode == Keys.Enter) first.Close(); };
    if (kind == "nested") { first.Shown += (s, e) => first.BeginInvoke(new Action(() => Question(first.Handle))); first.ShowDialog(this); return; }
    var me = Handle; first.FormClosing += (s, e) => EnableWindow(me, true); EnableWindow(me, false); first.Show(this);
    if (kind == "both") Question(me); else Say("2 " + (MessageBox.Show(this, "Really?", title + " 2", MessageBoxButtons.YesNo)));
  }
  [STAThread] static void Main(string[] a) {
    title = a[0]; kind = a[1]; gap = int.Parse(a[2]); file = a[3]; Application.EnableVisualStyles(); var f = new Boxes { Text = title, Width = 700, Height = 500, BackColor = Color.SteelBlue }; Hears(f, "0"); Application.Run(f);
  }
}
'@
Add-Type @'
using System; using System.Runtime.InteropServices; using System.Text;
public static class Ear {
  [StructLayout(LayoutKind.Sequential)] struct G { public int n, f; public IntPtr active, focus, capture, menu, move, caret; public int l, t, r, b; }
  [DllImport("user32")] static extern bool GetGUIThreadInfo(uint t, ref G g);
  [DllImport("user32")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32")] static extern IntPtr GetAncestor(IntPtr h, uint f);
  [DllImport("user32")] static extern bool IsWindowEnabled(IntPtr h);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
  static string Text(IntPtr h) { var s = new StringBuilder(200); GetWindowTextW(h, s, 200); return s.ToString(); }
  static string Class(IntPtr h) { var s = new StringBuilder(200); GetClassNameW(h, s, 200); var c = s.ToString(); return c.Contains(".EDIT.") ? "text box" : c; }
  [DllImport("user32")] static extern IntPtr GetWindow(IntPtr h, uint c);
  [DllImport("user32")] static extern IntPtr GetLastActivePopup(IntPtr h);
  // What Windows' own two calls name as the box of a window.
  public static string Named(long w) { var h = new IntPtr(w); var p = GetWindow(h, 6); return "enabled popup '" + (p == IntPtr.Zero ? "" : Text(p)) + "', last active '" + Text(GetLastActivePopup(h)) + "'"; }
  // The window in front, and which control in it gets the keys.
  public static string Say() {
    var g = new G(); g.n = Marshal.SizeOf(g); var f = GetForegroundWindow(); var front = "'" + Text(f) + "'" + (IsWindowEnabled(f) ? "" : " (disabled)"); if (!GetGUIThreadInfo(0, ref g)) return front + ", not known";
    return front + ", keys to " + (g.focus == IntPtr.Zero ? "nothing" : Class(g.focus) + (Class(g.focus) == "Button" ? " " + Text(g.focus) : "") + " in '" + Text(GetAncestor(g.focus, 2)) + "'");
  }
}
'@
function Heard([string]$What) { (Until 2 { @(Get-Content $file -ErrorAction SilentlyContinue) -ccontains $What }) -ge 0 }
# Windows tells of a real movement only, and the first place it is seen at counts for nothing.
function Move-To([int]$X, [int]$Y) { foreach ($d in 2, -2) { [Desk]::SetCursorPos($X, $Y) | Out-Null; [Desk]::mouse_event(1, $d, $d, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 30 } }
# Whether this is what is in front and gets the keys, within 2 s.
function Is([string]$Want) { if ((Until 2 { [Ear]::Say() -eq $Want }) -ge 0) { '' } else { "is $([Ear]::Say()) and not $Want" } }
function Go([string]$Title) { Hypr-Do "hl.dsp.focus({ window = 'title:^$Title$' })" }
$ways = [ordered]@{
  'by name'                  = { Go $title }
  'by direction'             = { Press $toward }
  'by Alt+Tab'               = { Press 'Alt+Tab' }
  'with its workspace'       = { Go $title; Start-Sleep -Milliseconds 300; Press 'Caps+3'; Until 3 { (Workspace) -eq 3 } | Out-Null; Start-Sleep -Milliseconds 300; Press 'Caps+1' }
  'by the mouse'             = { $m = Place $title; Move-To ($m.X + $m.W - 40) ($m.Y + $m.H - 60) }
  'as another window closes' = { Go $title; Start-Sleep -Milliseconds 300; Open-Demo 'short' 'Gold' | Out-Null; Press 'Caps+W'; Until 3 { -not (Place 'short') } | Out-Null }
}
# One window with its boxes: away from it, back to it, and the answers. What went wrong, or ''.
function Try-Way([string]$Kind, [string]$Way) {
  $script:n++; $script:title = "box$n"; $script:file = "$dir\$title.txt"; $p = Start-Process "$dir\boxes.exe" -ArgumentList $title, $Kind, 0, $file -PassThru
  try {
    if ((Until 6 { [Ear]::Say() -eq "'$title 2', keys to Button &Yes in '$title 2'" }) -lt 0) { return "the question did not come up in front: $([Ear]::Say())" }
    $own = (Place $title).Handle; if (-not $named[$Kind]) { $named[$Kind] = "with both, $([Ear]::Named($own))" }; Start-Sleep -Milliseconds 300; Move-To 5 ((Height) - 5); Go 'tile'; if ($w = Is "'tile', keys to text box in 'tile'") { return "gone away: $w" }
    $m = Place $title; $t = Place 'tile'; $script:toward = if ($m.X -gt $t.X) { 'Caps+Right' } else { 'Caps+Left' }; Start-Sleep -Milliseconds 200
    & $ways[$Way]; if ($w = Is "'$title 2', keys to Button &Yes in '$title 2'") { if (-not $script:shown) { $script:shown = $true; Shot "deaf-$title" }; return "come back: $w" }
    Press 'N'; if (-not (Heard '2 No')) { return "the question did not hear its answer: $([Ear]::Say())" }
    if ($w = Is "'$title 1', keys to text box in '$title 1'") { return "answered: $w" }; Press 'X'; if (-not (Heard '1 x')) { return 'the first box did not hear its letter' }
    if ($named[$Kind] -notlike '*with the first*') { $named[$Kind] += "; with the first alone, $([Ear]::Named($own))" }
    Go 'tile'; if ($w = Is "'tile', keys to text box in 'tile'") { return "gone away from the first box: $w" }; Go $title; if ($w = Is "'$title 1', keys to text box in '$title 1'") { return "and back to it: $w" }
    Press 'Enter'; if ($w = Is "'$title', keys to text box in '$title'") { return "both closed: $w" }; Press 'Y'; if (-not (Heard '0 y')) { return 'the window did not hear its letter' }
    if ((Active) -ne $title) { return "the stand-in says '$(Active)' is active" }
    Go 'tile'; if ($w = Is "'tile', keys to text box in 'tile'") { return "gone away again: $w" }; Go $title; if ($w = Is "'$title', keys to text box in '$title'") { return "and back with no box open: $w" }; ''
  } finally { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue; $p.WaitForExit(2000) | Out-Null; Until 3 { -not (Client $title) } | Out-Null }
}
$env:WINMAKASE_PROFILE = '1'; Start-Hypr; Open-Demo 'tile' 'DarkOrange'; $script:n = 0; $script:shown = $false; $named = @{}
foreach ($kind in 'nested', 'both', 'off') { foreach ($way in $ways.Keys) { $said = Try-Way $kind $way; Check "$($kind): back $way, the last question is in front and hears its answer, then the first box, then the window" (-not $said) $said } }
foreach ($kind in $named.Keys) { Note "what Windows' own calls name as the box of the window, $kind" $named[$kind] }
$heard = 0; $bad = @()
foreach ($gap in 0, 20, 60, 120, 300) { foreach ($i in 1..3) {
  $title = "once$gap-$i"; $file = "$dir\$title.txt"; $p = Start-Process "$dir\boxes.exe" -ArgumentList $title, 'atonce', $gap, $file -PassThru
  if ((Until 5 { Place "$title 2" }) -lt 0) { $bad += "$gap ms: no question" } else { Start-Sleep -Milliseconds 400; $who = [Ear]::Say(); Press 'N'; if (Heard '2 No') { $heard++ } else { $bad += "$gap ms: deaf, $who" } }
  if (-not $p.WaitForExit(2000)) { Stop-Process -Id $p.Id -Force; $p.WaitForExit(2000) | Out-Null }
} }
Check 'a window that asks as it opens hears its answer' ($heard -eq 15) "$heard of 15$(if ($bad) { '. ' + (($bad | Group-Object | ForEach-Object { "$($_.Count) times $($_.Name)" }) -join '; ') })"
$text = [Hyp]::Text((Place 'tile').Handle); Check 'no letter went to the other window' ($text -notmatch '[nxy]') "'$text'"
Copy-Item "$dir\*.txt" $Out; Copy-Item C:\t\run\hypr\rig\hyprland.log $Out -ErrorAction SilentlyContinue; Copy-Item C:\t\home\.local\state\winmakase\logs\hypr-*.log $Out -ErrorAction SilentlyContinue
Hypr-Do 'hl.dsp.exit()'; Until 8 { -not (Get-Process winmakase-hypr -ErrorAction SilentlyContinue) } | Out-Null; Close-Demos
