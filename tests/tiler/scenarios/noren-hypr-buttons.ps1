# A press just inside the window used to click through from a gap. Ask the
# receiver about both ends, and Noren about what it did with the press.
# Start is part of it: Ctrl+Esc puts the panel under the pointer for both bound presses.
# Must have run: winmakase-hypr
. C:\t\tiler\behind.ps1
. C:\t\hypr\tools.ps1
. $asNoren
$env:WINMAKASE_PROFILE = '1'
Add-Type -OutputAssembly C:\t\buttons.exe -OutputType WindowsApplication -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition @'
using System;
using System.IO;
using System.Windows.Forms;
class Buttons : Form {
    protected override void WndProc(ref Message m) {
        switch (m.Msg) {
        case 0x201: case 0x203: case 0x204: case 0x206: File.AppendAllText(@"C:\t\buttons.txt","D"); break;
        case 0x202: case 0x205: File.AppendAllText(@"C:\t\buttons.txt","U"); break;
        }
        base.WndProc(ref m);
    }
    [STAThread] static void Main(string[] args) {
        var f = new Buttons { Text = args[0], Width = 700, Height = 500, StartPosition = FormStartPosition.CenterScreen };
        if (f.Text == "tool") { f.FormBorderStyle = FormBorderStyle.FixedToolWindow; f.ShowInTaskbar = false; f.TopMost = true; }
        if (f.Text == "game") {
            f.FormBorderStyle = FormBorderStyle.None;
            f.StartPosition = FormStartPosition.Manual;
            f.Bounds = Screen.PrimaryScreen.Bounds;
        }
        Application.Run(f);
    }
}
'@
function Clicks { "$(Get-Content C:\t\buttons.txt -Raw -ErrorAction SilentlyContinue)" }
function Point([int]$X,[int]$Y) { [Desk]::SetCursorPos($X,$Y) | Out-Null }
function Button([int]$Flags) { [Desk]::mouse_event($Flags,0,0,0,[UIntPtr]::Zero) }
function Super([bool]$Down) { [Hyp]::Key(0x5B,$Down) }
function Bounds-Of([string]$Name) {
    $p = Place $Name
    "$($p.X),$($p.Y),$($p.W),$($p.H)"
}
function Sent-Pair([int]$Down, [bool]$Early, [bool]$Cross = $false) {
    $name = if ($Down -eq 2) { 'PickUp' } else { 'StartResize' }
    Super $true
    try {
        $took = Settled {
            if ($Cross) { [Desk]::mouse_event(0x8001,$dx,$dy,0,[UIntPtr]::Zero) }
            [Desk]::mouse_event($Down,0,0,0,[UIntPtr]::Zero)
        } 1 $name
        $spot = [Windows.Forms.Cursor]::Position
        $dropped = Settled {
            if ($Early) { Super $false }
            Button ($Down * 2)
        } 1 'PutDown'
    } finally { Super $false }
    $took -ge 0 -and $dropped -ge 0 -and $spot.X -eq $x -and $spot.Y -eq $y
}
function Plain-Pair([int]$Down) {
    $old = Clicks
    Button $Down
    Button ($Down * 2)
    (Until 2 { (Clicks) -eq ($old + 'DU') }) -ge 0
}
Start-Hypr
Start-Process C:\t\buttons.exe 'mouseprobe'
Come-Up 'mouseprobe'
$target = 'window = "title:^mouseprobe$"'
$ready = Settled {
    Hypr-Do "hl.dsp.window.float({ $target, action = 'on' })"
    Hypr-Do "hl.dsp.window.resize({ $target, x = 700, y = 500 })"
    Hypr-Do "hl.dsp.window.center({ $target })"
} 3
$p = Place 'mouseprobe'
$x = [int]($p.X + $p.W / 2); $y = [int]($p.Y + $p.H / 2)
$screen = [Windows.Forms.Screen]::PrimaryScreen.Bounds
$dx = [int](($x + 0.5) * 65536 / $screen.Width)
$dy = [int](($y + 0.5) * 65536 / $screen.Height)
Must 'the destination is inside the only window' ($ready -ge 0 -and [Desk]::At($x,$y).Title -eq 'mouseprobe' -and $p.X -gt 150) "$x,$y"
Point $x $y
Must 'plain left and right each arrive whole' ((Plain-Pair 2) -and (Plain-Pair 8)) (Clicks)
foreach ($mode in 0,1) {
    if ($mode) { Follow-Windows }
    foreach ($down in 2,8) {
        $old = Clicks
        foreach ($round in 1..12) {
            Point 100 $y
            $ready = Settled { Hypr-Do "hl.dsp.window.center({ $target })" } 1 'Center'
            if ($ready -lt 0 -or [Desk]::At(100,$y).Title -eq 'mouseprobe') { throw 'NOT A RESULT: no gap' }
            $both = Sent-Pair $down ($round % 2 -eq 0) $true
            Must "from outside, mode $mode button $down round $round" ($both -and (Clicks) -eq $old) (Clicks)
        }
        Check "a plain click still works, mode $mode button $down" (Plain-Pair $down) (Clicks)
    }
}
# See the effect on the receiver as well as a request in the log.
Point $x $y
$old = Clicks
foreach ($down in 2,8) {
    $before = Place 'mouseprobe'
    $name = if ($down -eq 2) { 'PickUp' } else { 'StartResize' }
    Point $x $y
    Super $true
    $took = Settled { Button $down } 1 $name
    Point ($x + 45) ($y + 25)
    $drop = Settled { Button ($down * 2) } 1 'PutDown'
    Super $false
    $now = Place 'mouseprobe'
    $changed = if ($down -eq 2) { $now.X -ne $before.X } else { $now.W -ne $before.W }
    Check "$name changes the window" ($changed -and $took -ge 0 -and $drop -ge 0 -and (Clicks) -eq $old) (Bounds-Of 'mouseprobe')
}
$was = Bounds-Of 'mouseprobe'
$x = 100
Point $x $y
foreach ($down in 2,8) {
    Check "empty desk button $down" ((Sent-Pair $down $false) -and (Bounds-Of 'mouseprobe') -eq $was) (Bounds-Of 'mouseprobe')
}
# The shell has the keyboard and the pointer. A bound press cannot select an item.
# On some images the keyboard goes from Start to Search while it opens.
# Test the visible surface at the centre, not a position during the slide.
$x = [int]($screen.Width / 2); $y = [int]($screen.Height / 2)
Point $x $y
Press 'Ctrl+Esc'
function Panel-Owners {
    foreach ($w in (Front),[Desk]::At($x,$y)) {
        (Get-Process -Id $w.Process -ErrorAction SilentlyContinue).ProcessName
    }
}
function On-Panel {
    $owners = @(Panel-Owners)
    $owners.Count -eq 2 -and -not ($owners | Where-Object { $_ -notin 'StartMenuExperienceHost','SearchHost' })
}
Must 'the keyboard and pointer are in the Windows shell' ((Until 6 { On-Panel }) -ge 0) ((Panel-Owners) -join '/')
foreach ($down in 2,8) {
    Check "shell button $down" ((Sent-Pair $down $false) -and (On-Panel) -and (Bounds-Of 'mouseprobe') -eq $was) ((Panel-Owners) -join '/')
}
Press 'Esc'
Must 'the panel is gone before the next press' ((Until 4 { [Desk]::At($x,$y).Title -eq 'mouseprobe' }) -ge 0)
foreach ($kind in 'tool','game') {
    $process = Start-Process C:\t\buttons.exe $kind -PassThru
    Come-Up $kind
    $p = Place $kind
    $x = [int]($p.X + $p.W / 2); $y = [int]($p.Y + $p.H / 2)
    Point $x $y
    Must "$kind under the pointer" ([Desk]::At($x,$y).Title -eq $kind)
    $before = Bounds-Of $kind
    foreach ($down in 2,8) {
        Must "ordinary button $down reaches $kind" (Plain-Pair $down) (Clicks)
        $old = Clicks
        if ($kind -eq 'game') {
            Super $true
            $both = Plain-Pair $down
            Super $false
        } else {
            $both = (Sent-Pair $down $true) -and (Clicks) -eq $old
        }
        Check "$kind button $down" ($both -and (Bounds-Of $kind) -eq $before -and (Bounds-Of 'mouseprobe') -eq $was) (Clicks)
    }
    # A tool window is not a main window. End only the fixture we started.
    Stop-Process -InputObject $process -Force
    Must "$kind closed" ($process.WaitForExit(4000))
}
