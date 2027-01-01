# Size a float from all four corners, then move a split under the pointer. Ask Windows
# about both windows while the button is still down and again after killing Noren.
# Must have run: winmakase-hypr
. C:\t\tiler\behind.ps1
. C:\t\hypr\tools.ps1; . $asNoren
$env:WINMAKASE_PROFILE = '1'
Add-Type -OutputAssembly C:\t\corner.exe -OutputType WindowsApplication -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition @'
using System;
using System.IO;
using System.Windows.Forms;
class Corner : Form {
    [STAThread] static void Main(string[] args) {
        var f = new Corner { Text = args[0], Width = 600, Height = 400 };
        var menu = new ContextMenuStrip();
        menu.Items.Add("Here");
        menu.Opened += delegate { File.AppendAllText(args[1], "open "); };
        menu.Closed += delegate { File.AppendAllText(args[1], "close "); };
        f.ContextMenuStrip = menu;
        f.MouseDown += delegate(object s, MouseEventArgs e) { if (e.Button == MouseButtons.Right) File.AppendAllText(args[1], "down "); };
        f.MouseUp += delegate(object s, MouseEventArgs e) { if (e.Button == MouseButtons.Right) File.AppendAllText(args[1], "up "); };
        // Like a terminal, take only whole columns. Record every size offered and
        // the one actually kept, including the application's own lower bound.
        bool own = false;
        f.Resize += delegate {
            string file = args[1] + "." + f.Text;
            if (own || !File.Exists(file + ".round")) return;
            int width = f.Width, height = f.Height;
            own = true;
            f.Size = new System.Drawing.Size(Math.Max(240, width / 16 * 16), Math.Max(160, height));
            own = false;
            File.AppendAllText(file, width + "x" + height + ">" + f.Width + "x" + f.Height + "\r\n");
        };
        Application.Run(f);
    }
}
'@
function Right-Button([bool]$Down) { [Desk]::mouse_event($(if ($Down) { 8 } else { 16 }), 0, 0, 0, [UIntPtr]::Zero) }
function Point-At([int]$X, [int]$Y) {
    # One absolute report. A second relative nudge can arrive after the caller
    # measures the pointer, or give the window two different requested widths.
    $screen = [Windows.Forms.Screen]::PrimaryScreen.Bounds
    $dx = [int](($X + 0.5) * 65536 / $screen.Width)
    $dy = [int](($Y + 0.5) * 65536 / $screen.Height)
    [Desk]::mouse_event(0x8001, $dx, $dy, 0, [UIntPtr]::Zero)
    if ((Until 2 { $pos = [Windows.Forms.Cursor]::Position; $pos.X -eq $X -and $pos.Y -eq $Y }) -lt 0) {
        throw "NOT A RESULT: pointer did not reach $X,$Y"
    }
    [Windows.Forms.Cursor]::Position
}
function Begin-Size {
    [Hyp]::Key((Code 'Super'), $true)
    Settled { Right-Button $true } 1 'StartResize' | Out-Null
}
function Bounds($P) { "$($P.X),$($P.Y) $($P.W)x$($P.H)" }
function In-Place($P) {
    $w = Place $P.Title
    $w -and (Bounds $w) -eq (Bounds $P) -and [Desk]::At(($P.X + $P.W / 2), ($P.Y + $P.H / 2)).Title -eq $P.Title
}
function Heard { "$(Get-Content $events -Raw -ErrorAction SilentlyContinue)".Trim() }
function End-Size {
    $done = Settled { Right-Button $false } 1 'PutDown'
    [Hyp]::Key((Code 'Super'), $false)
    $done
}

# In both layouts the right edge is free to move. Offer a fractional column and
# check the last request at release, the application's answer and the retry bound.
function Whole-Columns($P, [bool]$Floating) {
    $old = (Client $P.Title).size
    $file = "$events.$($P.Title)"
    [IO.File]::WriteAllText("$file.round", '')
    $before = @(Get-Content $file -ErrorAction SilentlyContinue).Count
    $start = Point-At ($P.X + $P.W * 0.75) ($P.Y + $P.H * 0.7)
    Begin-Size
    $end = Point-At ($start.X + 40 - $P.W % 16) $start.Y
    $offer = $P.W + $end.X - $start.X
    $kept = $offer - $offer % 16
    $seen = Until 3 { (Place $P.Title).W -eq $kept }
    $done = End-Size
    # A final retry can reach the program after PutDown settles. Keep the
    # whole-column rule in force until both the width and request log settle.
    $null = At-Rest { "$((Place $P.Title).W) $((Get-Item -LiteralPath $file -ErrorAction SilentlyContinue).Length)" } 250 3
    $quiet = $script:rested
    $read = @(Get-Content $file -ErrorAction SilentlyContinue | Select-Object -Skip $before)
    $actual = Place $P.Title
    Move-Item -LiteralPath "$file.round" -Destination "$file-$Floating"
    $ok = $quiet -and $seen -ge 0 -and $done -ge 0 -and $actual.W -eq $kept -and $offer -ne $kept -and (Client $P.Title).floating -eq $Floating
    Check "mode $mode whole columns, floating $Floating, no fight on release" ($ok -and $read.Count -in 1,2,3 -and $read[-1] -like "$($offer)x*>$($kept)x*") "asked $offer, got $($actual.W), settled $done ms, requests $($read -join ', ')"
    Settled { Hypr-Do "hl.dsp.window.resize({ window = 'title:^$($P.Title)$', x = $($old[0]), y = $($old[1]) })" } | Out-Null
}

function Probes([string]$When, [bool]$Size) {
    foreach ($x in 1917, 1174, 1780, 1917, 1700, 1917, 1890, 1916, 1918, 1919, 1900) {
        $p = Place 'corner'
        $start = Point-At ($p.X + $p.W * 0.75) ($p.Y + $p.H * 0.75)
        if ($Size) { Begin-Size } else {
            [Hyp]::Key((Code 'Super'), $true)
            Settled { [Desk]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero) } 1 'PickUp' | Out-Null
        }
        $end = Point-At $x $start.Y
        $want = if ($Size) { $p.W + $end.X - $start.X } else { $p.X + $end.X - $start.X }
        $prop = if ($Size) { 'W' } else { 'X' }
        $t = Until 1 { (Place 'corner').$prop -eq $want }
        $live = Place 'corner'
        if ($Size) { $done = End-Size } else {
            $done = Settled { [Desk]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero) } 1 'PutDown'
            [Hyp]::Key((Code 'Super'), $false)
        }
        $q = Place 'corner'
        Check "mode $mode $When $prop to $x" ($t -ge 0 -and $done -ge 0 -and $q.$prop -eq $want) "from $($start.X),$($start.Y) to $x, live $($live.$prop) wanted $want after $($q.$prop) t $t done $done"
        # Have the pointer on the window when Noren sees the restored geometry.
        Point-At $start.X $start.Y | Out-Null
        if ($Size) { Settled { Hypr-Do "hl.dsp.window.resize({ $target, x = 720, y = 480 })" } | Out-Null }
        else { Settled { Hypr-Do "hl.dsp.window.center({ $target })" } | Out-Null }
    }
}
foreach ($mode in 0, 1) {
    # A warm guest may already have another run's control click and size logs.
    $events = "C:\t\jumps-$mode-$([guid]::NewGuid().ToString('N')).txt"
    $words = Words
    $manager = Start-Process $hypr @words -WindowStyle Hidden -PassThru
    $apps = @()
    try {
        Start-Hypr
        if ($mode) { Follow-Windows }
        Must "focus mode $mode" ((Hyprctl 'getoption input:follow_mouse').int -eq $mode)
        foreach ($title in 'other', 'corner') {
            $apps += Start-Process C:\t\corner.exe -ArgumentList $title, $events -PassThru
            Come-Up $title
            Must "mode $mode sees $title" ((Until 5 { Client $title }) -ge 0)
        }
        $target = 'window = "title:^corner$"'
        Settled {
            Hypr-Do "hl.dsp.window.float({ $target, action = 'on' })"
            Hypr-Do "hl.dsp.window.resize({ $target, x = 600, y = 400 })"
            Hypr-Do "hl.dsp.window.center({ $target })"
        } 3 | Out-Null
        Must "mode $mode starts with a float" ((Client 'corner').floating) (Bounds (Place 'corner'))
        foreach ($sx in -1, 1) {
            foreach ($sy in -1, 1) {
                $p = Place 'corner'
                $start = Point-At ($p.X + $p.W * (2 + $sx) / 4) ($p.Y + $p.H * (2 + $sy) / 4)
                Begin-Size
                $end = Point-At ($start.X + 30 * $sx) ($start.Y + 20 * $sy)
                $dx = $end.X - $start.X; $dy = $end.Y - $start.Y
                $x = $p.X + [Math]::Min(0, $dx); $y = $p.Y + [Math]::Min(0, $dy)
                $want = "$x,$y $($p.W + $dx * $sx)x$($p.H + $dy * $sy)"
                $ok = Until 2 { (Bounds (Place 'corner')) -eq $want }
                Check "mode $mode float corner $sx,$sy follows the pointer" ($ok -ge 0 -and $sx * $dx -gt 0 -and $sy * $dy -gt 0) "wanted $want, saw $(Bounds (Place 'corner'))"
                if ($sx -eq 1 -and $sy -eq 1) {
                    $up = Settled { [Hyp]::Key((Code 'Super'), $false) } 1 'PutDown'
                    Point-At $start.X $start.Y | Out-Null
                    Right-Button $false
                    Check "mode $mode releasing Super ends the resize" ($up -ge 0 -and (Bounds (Place 'corner')) -eq $want) (Bounds (Place 'corner'))
                } else {
                    End-Size | Out-Null
                }
            }
        }
        Check "mode $mode no resize press or release reached the program" (-not (Heard)) (Heard)
        # On an older build a resize itself opens the menu. Close it before the control click.
        if ((Heard) -match 'open( up)?$') {
            Press 'Esc'
            Until 2 { (Heard) -match 'close$' } | Out-Null
        }
        $before = (Heard).Length
        Right-Button $true; Right-Button $false
        $opened = Until 2 { (Heard).Substring($before) -match 'open' }
        Press 'Esc'
        $closed = Until 2 { (Heard).Substring($before) -match 'close' }
        $click = (Heard).Substring($before).Trim()
        Check "mode $mode plain right click opens the context menu" ($opened -ge 0 -and $closed -ge 0 -and $click -in 'down up open close','down open up close') $click

        Probes 'before' $true
        Probes 'before' $false
        Whole-Columns (Place 'corner') $true
        Probes 'after' $true
        Probes 'after' $false
    } finally {
        [Desk]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
        Right-Button $false
        [Hyp]::Key((Code 'Super'), $false)
        foreach ($p in $apps + $manager) { if (-not $p.HasExited) { $p.Kill(); $null = $p.WaitForExit(5000) } }
    }
}
