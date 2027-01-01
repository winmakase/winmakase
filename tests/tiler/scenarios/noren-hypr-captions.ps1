# Read the pixels of a real classic caption across focus, palette and session changes.
# Must have run: winmakase-hypr
. C:\t\tiler\behind.ps1
. C:\t\hypr\tools.ps1
. $asNoren
function Focus-Word([long]$Handle) { 'hl.dsp.focus({ window = "address:0x' + $Handle.ToString('x') + '" })' }
if (!(Test-Path C:\box\winmakase-test-machine.txt)) { throw 'NOT A RESULT: guest only' }
foreach ($binary in $hypr, (Get-Command hyprctl.exe).Source, 'C:\t\cmds\winmakase-omarchy.exe') {
    Note (Split-Path $binary -Leaf) (Get-FileHash $binary).Hash
}
Add-Type -ReferencedAssemblies System.Drawing @'
using System.Drawing;
public static class CaptionPixels {
    public static int[] Read(int x, int y, int width, int bg, int fg) {
        int fill = 0, text = 0;
        using (var b = new Bitmap(width - 110, 30)) {
            using (var g = Graphics.FromImage(b)) g.CopyFromScreen(x + 40, y + 7, 0, 0, b.Size);
            for (int i=0; i<b.Width; ++i) for (int j=0; j<b.Height; ++j) {
                int rgb = b.GetPixel(i,j).ToArgb() & 0xffffff;
                if (rgb == bg) ++fill;
                if (i < 155 && rgb == fg) ++text;
            }
        }
        return new int[]{fill,text};
    }
}
'@
function Caption-Is($Handle, $Bg, $Fg, $Expected, $When) {
    $script:fill = 0
    $script:letters = 0
    $elapsed = Until 6 {
        $box = [Desk]::Describe([IntPtr]$Handle)
        if (!$box -or $box.W -lt 250 -or (Front).Handle -ne $Handle) { return $false }
        $script:fill, $script:letters = [CaptionPixels]::Read($box.X,$box.Y,$box.W,$Bg,$Fg)
        if ($Expected) { return ($fill -gt 1000 -and $letters -gt 2) }
        return ($fill -lt 100 -and $letters -lt 2)
    }
    Check $When ($elapsed -ge 0) "fill $fill, text $letters, $elapsed ms"
}
function End-Manager {
    Hypr-Do 'hl.dsp.exit()'
    Must 'the manager stopped' ((Until 8 { !(Get-Process winmakase-hypr -ErrorAction SilentlyContinue) }) -ge 0)
}
function Show-Theme($Name) {
    & C:\t\cmds\omarchy.exe theme set $Name | Out-Null
    Must "theme command $Name" ($LASTEXITCODE -eq 0)
}
function Open-Classic {
    $map = Start-Process charmap.exe -PassThru
    $elapsed = Until 15 {
        $script:classic = Front
        $classic -and $classic.Process -eq $map.Id -and $classic.W -gt 300
    }
    Must 'set-up: the new classic window has focus' ($elapsed -ge 0)
    $classic.Handle
}
$env:WINMAKASE_THEME_APPS = '1'
Show-Theme tokyo-night
Start-Hypr
$first = @(Open-Classic)[-1]
# Pinned colors.toml foreground, distinct from splash_foreground and bright_foreground.
Caption-Is $first 0x1a1b26 0xa9b1d6 $true 'a new classic window takes both dark colours'
Shot 'night'
$second = @(Open-Classic)[-1]
Caption-Is $second 0x1a1b26 0xa9b1d6 $true 'the second window takes the same colours'
Hypr-Do (Focus-Word $first)
Caption-Is $first 0x1a1b26 0xa9b1d6 $true 'focus returns without changing the caption'
Show-Theme catppuccin-latte
Caption-Is $first 0xeff1f5 0x4c4f69 $true 'a light theme reaches the open window'
Shot 'latte'
Show-Theme gruvbox
Caption-Is $first 0x282828 0xd4be98 $true 'the third theme reaches the open window'
Shot 'gruvbox'
End-Manager
Caption-Is $first 0x282828 0xd4be98 $false 'stop gives Windows both colours back'
$env:WINMAKASE_THEME_APPS = '0'
Start-Hypr
Hypr-Do (Focus-Word $first)
Caption-Is $first 0x282828 0xd4be98 $false 'off leaves the existing caption alone'
Show-Theme tokyo-night
$third = @(Open-Classic)[-1]
Caption-Is $third 0x1a1b26 0xa9b1d6 $false 'off also leaves a new caption alone'
End-Manager
$env:WINMAKASE_THEME_APPS = '1'
Start-Hypr
Hypr-Do (Focus-Word $third)
Caption-Is $third 0x1a1b26 0xa9b1d6 $true 'an enabled start colours the open window'
Get-Process winmakase-hypr | Stop-Process -Force
Must 'forced stop ends the manager' ((Until 8 { !(Get-Process winmakase-hypr -ErrorAction SilentlyContinue) }) -ge 0)
Caption-Is $third 0x1a1b26 0xa9b1d6 $true 'a forced stop leaves the caption pair behind'
& $hypr --give-back | Out-Host
Must 'explicit recovery ran' ($LASTEXITCODE -eq 0)
Caption-Is $third 0x1a1b26 0xa9b1d6 $false 'explicit recovery clears both colours without a surviving record'
