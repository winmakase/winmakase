# The menu changes the real rules. Measure the windows and the pixels separately.
# Must have run: quickshell, winmakase-hypr
# Wants a new Windows: default dock and blur, no other clients, changes wallpaper and rules
. C:\t\tiler\behind.ps1
. C:\t\hypr\tools.ps1
. $asNoren
. C:\t\cmds\plugins.ps1
if (!(Test-Path C:\box\winmakase-test-machine.txt)) { throw 'NOT A RESULT: guest only' }
Add-Type -ReferencedAssemblies System.Drawing @'
using System;
using System.Drawing;
using System.Runtime.InteropServices;
public static class Bands {
    [DllImport("user32", EntryPoint="GetWindowLongPtrW")] static extern IntPtr Style(IntPtr h, int n);
    [DllImport("user32")] static extern bool GetLayeredWindowAttributes(IntPtr h,out uint key,out byte alpha,out uint flags);
    public static int Alpha(long h) {
        uint k,f; byte a;
        if ((Style(new IntPtr(h),-20).ToInt64() & 0x80000)==0) return 255;
        return GetLayeredWindowAttributes(new IntPtr(h),out k,out a,out f) && (f&2)!=0 ? a : -1;
    }
    // Broad red and blue panels survive the blur. Narrow green stripes vanish.
    public static void Paper(int w,int h,bool flip,string name) {
        using (var img=new Bitmap(w,h))
        using (var g=Graphics.FromImage(img)) {
            for(int x=0;x<w;x+=8) {
                bool red=(x<w/2)^flip;
                using(var b=new SolidBrush(Color.FromArgb(red?240:24,x%16==0?20:236,red?24:240)))
                    g.FillRectangle(b,x,0,8,h);
            }
            if(name.EndsWith("plain.png")) g.Clear(Color.FromArgb(80,192,240));
            if(name.EndsWith("red.png")) g.Clear(Color.Red);
            if(name.EndsWith("lime.png")) g.Clear(Color.Lime);
            img.Save(name,System.Drawing.Imaging.ImageFormat.Png);
        }
    }
    public static int[] Read(int x,int y) {
        using (var img=new Bitmap(80,1)) {
            using (var g=Graphics.FromImage(img)) g.CopyFromScreen(x-40,y,0,0,img.Size);
            int min=255,max=0,rg=0;
            for(int i=0;i<80;i++) {
                Color c=img.GetPixel(i,0);
                min=Math.Min(min,(int)c.G); max=Math.Max(max,(int)c.G);
                rg+=c.R-c.B;
            }
            return new[]{min,max,rg/80};
        }
    }
}
'@
function Paper($Name,$Flip) {
    [Bands]::Paper((Width),(Height),$Flip,"C:\t\home\$Name.png")
    Note "wallpaper $Name" (Bash ('omarchy-theme-bg-set "$HOME/'+$Name+'.png"'))
    Note 'link' (Bash 'readlink "$HOME/.local/state/omarchy/current/background"')
}
function Choice($Name) {
    $cmd = 'omarchy-hyprland-window-transparency'
    Note "select $Name" (Bash "$cmd $Name")
    $actual = Bash $cmd
    Check "menu reads $Name" ($actual -eq $Name) $actual
    Note "blur $Name" ([Desk]::Request($hyprPipe,'getoption decoration:blur:enabled'))
}
function Patches($When,[int]$Sign) {
    $w=Width
    $y=(Height)-110
    $ms=Until 8 {
        $script:left=[Bands]::Read($w/4,$y)
        $script:right=[Bands]::Read(3*$w/4,$y)
        $left[0] -ge 27 -and $left[1] -le 37 -and $right[0] -ge 27 -and $right[1] -le 37 -and
            ($Sign*$left[2]) -ge 46 -and ($Sign*$right[2]) -le -46
    }
    Check "$When both tiles blur the right part of the wallpaper" ($ms -ge 0) "green min/max and red minus blue, left $left right $right"
}
function Opacities($When,$Tile,$Float) {
    $ms=Until 8 {
        $script:alphas=@($west,$east,$middle | ForEach-Object { [Bands]::Alpha($_) })
        $alphas[0] -eq $Tile -and $alphas[1] -eq $Tile -and $alphas[2] -eq $Float
    }
    Check "$When tiles at $Tile and float at $Float" ($ms -ge 0) "$alphas"
}
# Observe the menu the shell actually drew. Only the keyboard changes the selection.
$modules = 'C:\t\home\.config\omarchy\bar\modules'
New-Item -ItemType Directory -Force $modules | Out-Null
Copy-Item C:\kit\rig\Ledger.qml $modules
[IO.File]::WriteAllText("$modules\MenuReading.qml", @'
import QtQuick
import Quickshell.Io
Ledger {
  id: reader
  IpcHandler {
    target: "menureading"
    function rows(): string {
      var bar = reader.realBar()
      var loader = bar && bar.shell.panelLoaders["omarchy.menu"]
      var menu = loader && loader.item
      if (!menu || !menu.opened) return "{}"
      var rows = menu.displayRows.map(function(row) { return row.itemId })
      return JSON.stringify({ at: menu.activeMenu, rows: rows, selected: rows[menu.selectedIndex] })
    }
  }
}
'@)
$config = 'C:\t\home\.config\omarchy\shell.json'
$source = if (Test-Path $config) { $config } else { 'C:\t\omarchy\config\omarchy\shell.json' }
$settings = [IO.File]::ReadAllText($source) | ConvertFrom-Json
$settings.bar.layout.right = @($settings.bar.layout.right) + [pscustomobject]@{
    id = 'menureading'; type = 'qml'; source = '~/.config/omarchy/bar/modules/MenuReading.qml'
}
[IO.File]::WriteAllText($config, (ConvertTo-Json $settings -Depth 20))
function Menu-Reading {
    if ((Front).Process -ne $shell.Id) { return }
    try { Ipc menureading rows | ConvertFrom-Json -ErrorAction Stop } catch { return }
}
function Choose-Row($Parent, $Id) {
    $ms = Until 6 {
        $script:shown = Menu-Reading
        $shown.at -eq $Parent -and $Id -in $shown.rows
    }
    Must "$Parent shows $Id" ($ms -ge 0) "$($shown.rows)"
    $steps = [array]::IndexOf($shown.rows, $Id) - [array]::IndexOf($shown.rows, $shown.selected)
    $key = if ($steps -lt 0) { 'Up' } else { 'Down' }
    for ($i = 0; $i -lt [Math]::Abs($steps); $i++) { Press $key }
    Must "the keyboard selects $Id" ((Until 4 { (Menu-Reading).selected -eq $Id }) -ge 0)
    Shot $Id
    Press Enter
}
Note 'session helpers' (Native 'C:\t\cmds\winmakase-omarchy.exe' 'lay-out-git')
Start-Hypr
Limit 'shell answers' (Start-Shell) 30000
# With no native line the wallpaper leaks through the outermost pixel.
Open-Demo solid SeaGreen
$midY = [int]((Height) / 2)
$lastX = (Width) - 1
foreach ($shade in 'red','lime') {
    Paper $shade $false
    $channel = [int]($shade -eq 'lime')
    Must "$shade is visible beside the tile" ((Until 8 {
        $pixel = [Desk]::Pixel(0,$midY)
        $pixel[$channel] -gt 140 -and $pixel[1-$channel] -lt 10 -and $pixel[2] -lt 10
    }) -ge 0)
    $tile = Client solid
    $topX = [int]($tile.at[0] + $tile.size[0]/2)
    $topY = $tile.at[1]
    Must 'the active tile has its blue-green frame' ((Until 5 {
        $script:rimColour = [Desk]::Pixel($topX,$topY)
        $rimColour[0] -lt 85 -and $rimColour[1] -gt 170 -and $rimColour[2] -gt 125
    }) -ge 0)
    $line = $rimColour -join ','
    Press 'Super+F'
    Must 'the demo fills the screen' ((Until 5 { (Client solid).fullscreen -eq 2 }) -ge 0)
    $ms = Until 5 {
        $script:edgePixels = @(foreach ($x in 0,1,($lastX-1),$lastX) { [Desk]::Pixel($x,$midY) -join ',' }) -join ' / '
        $edgePixels -eq '0,0,0 / 46,139,87 / 46,139,87 / 0,0,0'
    }
    Check "one black pixel on each side over $shade" ($ms -ge 0) $edgePixels
    Shot "fullscreen-$shade"
    Press 'Super+F'
    $ms = Until 5 {
        (Client solid).fullscreen -eq 0 -and ([Desk]::Pixel($topX,$topY) -join ',') -eq $line
    }
    Check "the tile's old line returns over $shade" ($ms -ge 0) $line
}
Press 'Super+W'
Must 'the solid demo closes' ((Until 5 { !(Client solid) }) -ge 0)
Paper dawn $false
Make-Demo
# One terminal class fixture gives us the theme's ordinary 0.96 and 0.985 too.
Copy-Item C:\t\demo.exe C:\t\Alacritty.exe
foreach ($name in 'west','east','middle') {
    Start-Process C:\t\Alacritty.exe -ArgumentList $name, Black | Out-Null
    Must "managed $name" ((Until 12 { (Client $name) -and (Active) -eq $name }) -ge 0)
}
$west=(Place west).Handle
$east=(Place east).Handle
$middle=(Place middle).Handle
$target='window = "title:^middle$"'
Hypr-Do "hl.dsp.window.float({ $target, action = 'on' })"
Hypr-Do "hl.dsp.window.resize({ $target, x = 440, y = 260 })"
Hypr-Do "hl.dsp.window.center({ $target })"
Must 'float has focus' ((Until 6 { (Client middle).floating -and (Front).Handle -eq $middle }) -ge 0)
# Deny the first decode without changing the file, its timestamp or its link.
# The next ordinary notification in the watched directory must retry this picture.
$heldPaper = [IO.File]::Open('C:\t\home\dawn.png','Open','Read','None')
try {
    Choice glassy
    $failedRead = Until 6 {
        Select-String -Path C:\t\run\hypr\rig\hyprland.log -Pattern 'WARN wallpaper picture failed 0x[0-9A-F]{8}' -Quiet
    }
} finally { $heldPaper.Dispose() }
Check 'the failed picture read names its error' ($failedRead -ge 0)
Set-Content C:\t\home\.local\state\omarchy\current\retry-test 'changed'
Opacities glassy 191 255
Patches 'after one failed read' 1
$ms=Until 6 {
    $script:gap=[Bands]::Read((Width)/4,((Place west).Y-6))
    $gap[1]-$gap[0] -gt 95
}
Check 'the gap keeps its stripes' ($ms -ge 0) "$gap"
Shot glassy
Choice transparent
# The default dock also loads glass.lua. Even with its blur on, the
# windows must return to the theme when Window Opacity leaves Glassy.
Check 'the default dock still requests blur' (([Desk]::Request($hyprPipe,'getoption decoration:blur:enabled')) -match 'bool: true')
Opacities transparent 245 251
$ms=Until 6 {
    $script:sharp=[Bands]::Read((Width)/4,(Height)-110)
    $sharp[1]-$sharp[0] -ge 6 -and $sharp[2] -ge 6
}
Check 'the stripes return under the transparent tile' ($ms -ge 0) "$sharp"
Shot transparent
Press 'Super+Space'
Choose-Row root appearance
Choose-Row appearance appearance.windows
Choose-Row appearance.windows appearance.windows.transparency
Choose-Row appearance.windows.transparency appearance.windows.transparency.glassy
Must 'Return on Glassy Windows closes the menu' ((Until 6 { (Front).Process -ne $shell.Id }) -ge 0)
Opacities again 191 255
Patches 'chosen by keyboard' 1
Paper dusk $true
Patches changed (-1)
Shot changed
Note 'zero borders' ([Desk]::Request($hyprPipe,'eval hl.config({ general = { border_size = 0, gaps_in = 0, gaps_out = 0 } })'))
Patches borderless (-1)
Paper plain $false
$ms=Until 8 {
    $script:edge=[Desk]::Pixel(5,400)
    $script:inside=[Desk]::Pixel(100,400)
    ($inside -join ',') -eq '20,48,60' -and ($edge -join ',') -eq ($inside -join ',')
}
Check 'plain paper has the same color at five and one hundred pixels' ($ms -ge 0) "edge $edge inside $inside"
Shot plain
Hypr-Do "hl.dsp.window.move({ workspace = 'special:scratchpad', follow = false, window = 'title:^west$' })"
Must 'a tile moved to the scratchpad' ((Until 6 { (Client west).workspace.name -eq 'special:scratchpad' -and (Hidden west) }) -ge 0)
Hypr-Do 'togglespecialworkspace scratchpad'
$ms=Until 6 {
    @(Hyprctl monitors)[0].specialWorkspace.name -eq 'special:scratchpad' -and
        !(Hidden west) -and !(Client west).floating -and [Bands]::Alpha($west) -eq 255
}
Check 'an open scratchpad tile is solid above the other tiles' ($ms -ge 0) "alpha $([Bands]::Alpha($west)) floating $((Client west).floating)"
Shot scratchpad
Note 'disable blur' ([Desk]::Request($hyprPipe,'eval hl.config({ decoration = { blur = { enabled = false } } })'))
Opacities unblurred 191 191
Hypr-Do 'hl.dsp.exit()'
Check 'the manager stops' ((Until 8 { !(Get-Process winmakase-hypr -ErrorAction SilentlyContinue) }) -ge 0)
