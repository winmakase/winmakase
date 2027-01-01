# The composition rings in real pixels, including who covers whom.
# Must have run: winmakase-hypr
. C:\t\tiler\behind.ps1
. C:\t\hypr\tools.ps1
. $asNoren
if (!(Test-Path C:\box\winmakase-test-machine.txt)) { throw 'NOT A RESULT: guest only' }
foreach ($binary in $hypr, (Get-Command hyprctl.exe).Source, 'C:\t\cmds\winmakase-omarchy.exe') {
    Note (Split-Path $binary -Leaf) (Get-FileHash $binary).Hash
}
Add-Type -AssemblyName System.Windows.Forms
Add-Type -ReferencedAssemblies System.Drawing @'
using System;
using System.Drawing;
using System.Runtime.InteropServices;
public static class Rim {
    [DllImport("user32")] public static extern IntPtr GetWindow(IntPtr w, uint direction);
    [DllImport("user32")] public static extern int GetDpiForWindow(IntPtr w);
    [DllImport("dwmapi")] static extern int DwmGetWindowAttribute(IntPtr w, int attr, int[] r, int n);
    public static int[] Bounds(long h) {
        int[] b = new int[4];
        if (DwmGetWindowAttribute(new IntPtr(h),9,b,16) != 0) throw new Exception("No frame bounds");
        return b;
    }
    public static int[] Top(long h) {
        var r = Bounds(h);
        int count = 0, first = 99;
        using (var img = new Bitmap(1, 11)) {
            using (var g = Graphics.FromImage(img)) g.CopyFromScreen((r[0]+r[2])/2, r[1]-5, 0,0,img.Size);
            for (int i=0; i<11; i++) {
                Color p = img.GetPixel(0,i);
                if (p.R < 85 && p.G > 170 && p.B > 125) { ++count; first = Math.Min(first, i-5); }
            }
        }
        return new int[]{count, first};
    }
}
'@
function Rings { [Desk]::Visible() | Where-Object Class -eq 'noren-rings' }
function Memory-Now($When) {
    $p = Get-Process winmakase-hypr
    Note $When "private $($p.PrivateMemorySize64) working $($p.WorkingSet64) handles $($p.HandleCount)"
}
function In-Front($Name) {
    $h = (Place $Name).Handle
    Hypr-Do ('hl.dsp.focus({ window = "address:0x' + $h.ToString('x') + '" })')
    Must 'the requested demo has focus' ((Until 5 { (Front).Handle -eq $h }) -ge 0)
}
function Set-Rim($Size) {
    $conf = 'eval hl.config({ general = { border_size = ' + $Size + ', gaps_in = 5, gaps_out = 10, col = {active_border = {colors={"rgba(33ccffee)","rgba(00ff99ee)"},angle=45},inactive_border="rgba(595959aa)"} }, decoration = { rounding = 0 } })'
    $reply = [Desk]::Request($hyprPipe, $conf)
    Note 'config' "$reply"
}
function Check-Rim($Name, $When) {
    $h = (Place $Name).Handle
    $ms = Until 6 {
        $script:strip = [Rim]::Top($h)
        $b = [Rim]::Bounds($h)
        $script:bottom = [Desk]::Pixel(($b[0]+$b[2])/2, $b[3])
        # Three quarters through the 45-degree gradient, ee alpha over the desk.
        # A stroke under the active shadow is much darker on the bottom edge.
        $bright = [math]::Abs($bottom[0]-12) -lt 22 -and [math]::Abs($bottom[1]-229) -lt 22 -and [math]::Abs($bottom[2]-166) -lt 22
        $bright -and $strip[0] -eq $width -and $strip[1] -eq -1 -and (Front).Handle -eq $h
    }
    $b = [Rim]::Bounds($h)
    $stack = @([Desk]::Visible() | Where-Object { $_.Class -eq 'noren-rings' -or $_.Handle -eq $h })
    $order = @($stack | ForEach-Object { "$($_.Class) $($_.X),$($_.Y) $($_.W)x$($_.H)" })
    Check "$When has the scaled stroke and the gradient above the shadow" ($ms -ge 0) "top $strip bottom $bottom in $ms ms, bounds $b, order $order"
    $prev = [Desk]::Describe([Rim]::GetWindow([IntPtr]$h,3))
    Check "$When has a non-topmost surface right above it" ($prev.Class -eq 'noren-rings' -and !$prev.Topmost) "$order"
    Check "$When leaves the middle free" ([Desk]::At(($b[0]+$b[2])/2,($b[1]+$b[3])/2).Handle -eq $h)
    $edge = [Desk]::At(($b[0]+$b[2])/2, $b[1])
    Check "$When leaves the window edge available for resizing" ($edge.Handle -eq $h) "$($edge.Class)"
    Shot $When
}
function Button-Is($Down) {
    [Desk]::mouse_event($(if ($Down) { 2 } else { 4 }), 0, 0, 0, [UIntPtr]::Zero)
}
$wantedDpi = 96
$width = [int]($wantedDpi / 48)
$env:WINMAKASE_THEME_APPS = '1'
Start-Hypr
Set-Rim 0
Open-Demo west MidnightBlue
Open-Demo east Maroon
In-Front east
Must 'two tiles without a frame' ((Until 5 { (Client 'west') -and (Client 'east') -and @(Rings).Count -eq 0 }) -ge 0)
Memory-Now 'two without rings'
Set-Rim 2
$ms = Until 6 { @(Rings).Count -eq 2 }
Check 'one front and one tile surface' ($ms -ge 0) "$(@(Rings).Count) visible"
$base = @([Desk]::Visible() | Where-Object Class -eq 'noren-backdrop')[0]
$dpi = [Rim]::GetDpiForWindow([IntPtr]$base.Handle)
Must 'Windows sees the requested monitor DPI' ($dpi -eq $wantedDpi) "$dpi"
Check-Rim east 'east'
Memory-Now 'two with rings'
In-Front west
Check-Rim west 'west'
# The edit control's context menu opens across the right edge of the left tile.
$left = @((Place west), (Place east) | Sort-Object X)[0]
In-Front $left.Title
$box = [Rim]::Bounds($left.Handle)
[Desk]::SetCursorPos($box[2]-24, $box[1]+[int](52*$dpi/96)) | Out-Null
[Desk]::mouse_event(8,0,0,0,[UIntPtr]::Zero)
[Desk]::mouse_event(16,0,0,0,[UIntPtr]::Zero)
$ms = Until 4 {
    $script:popup = [Desk]::Visible() | Where-Object Class -eq '#32768' | Select-Object -First 1
    $popup -and $popup.X -lt $box[2] -and $popup.X+$popup.W -gt $box[2]
}
Check 'a menu crosses the ring' ($ms -ge 0)
if ($ms -ge 0) {
    # While the popup fades in, its window is already there but the stroke still shows through.
    $opaque = Until 4 {
        $pixel = [Desk]::Pixel($box[2], $popup.Y + [int]($popup.H / 2))
        [math]::Abs($pixel[0] - $pixel[1]) -lt 5 -and [math]::Abs($pixel[1] - $pixel[2]) -lt 5
    }
    Check 'the menu hides the stroke underneath' ($opaque -ge 0)
}
Shot 'menu'
[Desk]::SetCursorPos($box[0]+100,$box[1]+200) | Out-Null
Button-Is $true
Button-Is $false
Must 'the menu has gone' ((Until 4 { !([Desk]::Visible() | Where-Object Class -eq '#32768') }) -ge 0)
In-Front east
Hypr-Do 'togglefloating'
Must 'a tile is floating' ((Until 5 { (Client 'east').floating }) -ge 0)
Check-Rim east 'float'
In-Front west
$ms = Until 5 { @(Rings).Count -eq 2 -and (Front).Handle -eq (Place west).Handle }
Check 'both strokes remain when the tile under the float has focus' ($ms -ge 0)
Shot 'overlap'
In-Front east
$p = Place east
[Desk]::SetCursorPos($p.X+100,$p.Y+15) | Out-Null
try {
    Button-Is $true
    [Desk]::SetCursorPos($p.X+165,$p.Y+80) | Out-Null
    $ms = Until 4 { (Place east).X -ne $p.X -and @(Rings).Count -eq 1 }
    Check 'the moving window loses its ring' ($ms -ge 0) "$(@(Rings).Count) visible"
    Shot 'drag'
} finally { Button-Is $false }
Check-Rim east 'released'
# Pull the top edge of a floating window over a tile. Its bottom must stay put.
$h = (Place east).Handle
$before = [Rim]::Bounds($h)
$x = [int](($before[0]+$before[2])/2)
# The stroke starts one pixel outside. Pull its innermost pixel. At 150%
# Windows misses the first row of the frame bounds even with no rings.
$y = $before[1] - 1 + $width - 1
[Desk]::SetCursorPos($x, $y) | Out-Null
$point = [System.Windows.Forms.Cursor]::Position
Must 'pointer is on the stroke over the floating window' ($point.X -eq $x -and $point.Y -eq $y -and [Desk]::At($point.X,$point.Y).Handle -eq $h) "$point, bounds $before"
try {
    Button-Is $true
    # Keep the pointer on the stroke until Windows has started sizing.
    $ms = Until 4 { @(Rings).Count -eq 1 }
    Check 'the sizing window loses its ring' ($ms -ge 0) "$ms ms, $(@(Rings).Count) visible, front $((Front).Class)"
    [Desk]::SetCursorPos($x, $y+46) | Out-Null
    $ms = Until 4 {
        $script:resized = [Rim]::Bounds($h)
        $resized[1] -gt $before[1]+25 -and [math]::Abs($resized[3]-$before[3]) -le 2
    }
    Check 'an actual drag through the top stroke resizes the window' ($ms -ge 0) "$before to $resized"
} finally { Button-Is $false }
Check-Rim east 'resized'
Memory-Now 'after focus and drag'
foreach ($n in 3..10) { Open-Demo "tile$n" SteelBlue }
Check-Rim tile10 'ten'
Memory-Now 'ten with rings'
Set-Rim 0
Check 'zero width hides every surface' ((Until 5 { @(Rings).Count -eq 0 }) -ge 0)
Memory-Now 'ten with surfaces hidden'
Hypr-Do 'hl.dsp.exit()'
Check 'the manager stops' ((Until 8 { !(Get-Process winmakase-hypr -ErrorAction SilentlyContinue) }) -ge 0)
