# The first click on a window that has never been in front since it opened, with the stand-in in front of Noren, and Super+W after it
# (clicked.ps1): with the keyboard following the mouse, as Omarchy has it, and without. noren-clicked has the same for Noren alone.
. C:\t\tiler\behind.ps1
. C:\t\hypr\tools.ps1; . $asNoren
. C:\t\tiler\apps.ps1
. C:\t\tiler\clicked.ps1
$script:apps = @()
function End-Hypr { Hypr-Do 'hl.dsp.exit()'; Until 8 { -not (Get-Process winmakase-hypr -ErrorAction SilentlyContinue) } | Out-Null; Close-Apps $script:apps }
Start-Hypr
foreach ($mode in 1, 0) {
  [Desk]::Request($hyprPipe, "eval hl.config({ input = { follow_mouse = $mode } })") | Out-Null; Start-Sleep -Milliseconds 500
  First-Clicks "follow-$mode" 20 { param($Name, $More) $a = Open-App $Name $More; $script:apps += $a; $address = '0x{0:x}' -f $a.Handle; Until 5 { @(Hyprctl clients | ForEach-Object { $_ } | Where-Object { $_.address -eq $address }).Count } | Out-Null; $a.Handle } {
    $a = (Hyprctl activewindow).address; if ($a) { [Convert]::ToInt64($a, 16) } else { 0 } } { Press 'Caps+W' } { Start-Sleep -Milliseconds 150 } -Quick '20 87'
}
Copy-Item C:\t\run\hypr\rig\hyprland.log $Out; End-Hypr
