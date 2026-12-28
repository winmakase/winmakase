# The stand-in's own hypr-fullscreen with Noren behind it: Omarchy's bar and a fullscreen window. Its script, unchanged. Then a
# program that goes fullscreen by itself, as a game or a browser does, and a window left fullscreen on a workspace that is left.
. C:\t\tiler\behind.ps1
. (Behind 'hypr-fullscreen')
Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing -OutputAssembly C:\t\filling.exe -OutputType WindowsApplication -TypeDefinition 'using System.Drawing; using System.Windows.Forms; static class F { [System.STAThread] static void Main() { Application.Run(new Form { Text = "filling", BackColor = Color.Crimson, FormBorderStyle = FormBorderStyle.None, StartPosition = FormStartPosition.Manual, Bounds = Screen.PrimaryScreen.Bounds }); } }'
function Order { @([Desk]::Visible() | Where-Object { $_.Title -eq 'filling' -or $_.Class -eq 'Shell_TrayWnd' -or ($_.Handle -eq $strip.Handle) } | ForEach-Object { if ($_.Title -eq 'filling') { 'window' } elseif ($_.Class -eq 'Shell_TrayWnd') { 'taskbar' } else { 'bar' } }) -join ', ' }
Start-Process C:\t\filling.exe; Until 10 { (Active) -eq 'filling' } | Out-Null; $ms = Until 5 { (Order) -like 'window*' }; $p = Place 'filling'; Shot 'by-itself'
Check 'a program that goes fullscreen by itself covers the bar and the taskbar' ($ms -ge 0 -and (Client 'filling').fullscreen -eq 2) "top first: $(Order); $($p.W)x$($p.H) at $($p.X),$($p.Y), fullscreen $((Client 'filling').fullscreen)"
Get-Process filling | Stop-Process; $ms = Until 5 { (Order) -match '^(bar, taskbar|taskbar, bar)$' }; Check 'and they are back when it closes' ($ms -ge 0) "$(Order) after $ms ms"
# Hidden, that window is still as large as the monitor and lies under our cover. The shell goes down from the top to find a fullscreen
# window its bar has to make room for, and has to end at the cover, which it knows by its class.
Note 'the bar and a window left fullscreen' 'the shell published as 44cb6ee passes over the cover, so the bar is behind it and two checks here are red. Its next build stops there'
function Layers { @([Desk]::Visible() | ForEach-Object { if ($_.Handle -eq $strip.Handle) { 'bar' } elseif ($_.Title -eq 'left') { 'window' } elseif ($_.Class -eq 'noren-backdrop') { 'cover' } }) -join ', ' }
Open-Demo 'left' 'SeaGreen'; Press 'Caps+F'; $ms = Until 5 { (Layers) -match '^window, .*bar' }; $p = Place 'left'
Check 'a window made fullscreen by the key covers the bar' ($ms -ge 0 -and $p.W -eq (Width) -and $p.H -eq (Height)) "top first: $(Layers); $($p.W)x$($p.H)"
# The shell looks again every now and then, so it has to be so after a while as well.
Press 'Caps+2'; $ms = Until 5 { (Workspace) -eq 2 -and (Layers) -eq 'bar, cover, window' }; Start-Sleep 3; $now = Layers; Shot 'left-behind'
Check 'on another workspace the bar is in front' ($ms -ge 0 -and $now -eq 'bar, cover, window') "after $ms ms, then top first: $now"
Open-Demo 'there' 'SteelBlue'; Start-Sleep 2; $now = Layers; Check 'and with a window there as well' ($now -eq 'bar, cover, window') "top first: $now"
Press 'Caps+1'; $ms = Until 5 { (Layers) -match '^window, .*bar' }; Check 'back again it covers the bar as before' ($ms -ge 0) "$(Layers) after $ms ms"
Press 'Caps+F'; $ms = Until 5 { (Layers) -match '^(bar, window|window, bar), cover$' -and (Place 'left').H -lt (Height) }; Check 'and as a tile it leaves the bar its room' ($ms -ge 0) "$(Layers) after $ms ms, $((Place 'left').H) high"
Copy-Item C:\t\run\hypr\rig\hyprland.log $Out; Close-Demos
