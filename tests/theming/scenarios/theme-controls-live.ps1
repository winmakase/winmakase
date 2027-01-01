# Red means: the Windows control accent missed a palette or did not return on stop.
# Not in the gate, as this measures Windows Settings on an isolated guest.
# Wants a new Windows: no sync or network
# Must have run: winmakase-omarchy, omarchy
if (!(Test-Path C:\box\winmakase-test-machine.txt)) { throw 'NOT A RESULT: guest only' }
Must 'set-up: offline' (@([Net.NetworkInformation.NetworkInterface]::GetAllNetworkInterfaces() | Where-Object { $_.NetworkInterfaceType -notin 'Loopback','Tunnel' }).Count -eq 0)
foreach ($path in 'C:\t\cmds\winmakase-omarchy.exe','C:\t\noren\winmakase-hypr.exe','C:\t\noren\hyprctl.exe') {
    Note "binary $(Split-Path $path -Leaf)" (Get-FileHash -LiteralPath $path).Hash
}
function Read-Accent {
    $u = [Windows.UI.ViewManagement.UISettings,Windows.UI.ViewManagement,ContentType=WindowsRuntime]::new()
    $c = $u.GetColorValue([Windows.UI.ViewManagement.UIColorType,Windows.UI.ViewManagement,ContentType=WindowsRuntime]::Accent)
    '{0:x2}{1:x2}{2:x2}' -f $c.R,$c.G,$c.B
}
function Control-Shot($tag,$goal) {
    $elapsed = Until 5 { (Read-Accent) -eq $goal }
    Check "$tag live accent" ($elapsed -ge 0) "$(Read-Accent) wanted $goal"
    Check "$tag Start unchanged" ($reg.GetValue('StartColorMenu') -eq $initialStart)
    Pause 1500 'allow Settings to finish painting'
    Must "$tag Settings foreground" ((Front).Title -eq 'Settings')
    Shot $tag
}
$reg=[Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Software\Microsoft\Windows\CurrentVersion\Explorer\Accent')
$original=$reg.GetValue('AccentPalette')
$menu=$reg.GetValue('AccentColorMenu')
$initialStart=$reg.GetValue('StartColorMenu')
$initial=Read-Accent
Must 'set-up: existing palette' ($original -is [byte[]] -and $original.Length -eq 32)
Start-Process 'ms-settings:notifications'
Must 'set-up: Settings foreground' ((Until 15 { (Front).Title -eq 'Settings' }) -ge 0)
Control-Shot before $initial
try {
    $env:WINMAKASE_THEME_APPS='1'
    & C:\t\cmds\winmakase-omarchy.exe build-menu | Out-Null
    foreach ($name in 'tokyo-night','catppuccin-latte','gruvbox') {
        $line = [IO.File]::ReadAllLines("C:\t\omarchy\themes\$name\colors.toml") | Where-Object { $_ -match '^accent = "' }
        Must 'set-up: exact RGB accent' ($line -match '^accent = "#([0-9a-fA-F]{6})"')
        $hex = $Matches[1]
        & C:\t\cmds\omarchy.exe theme set $name | Out-Null
        Control-Shot $name $hex
    }
    & C:\t\cmds\winmakase-omarchy.exe give-back-mode | Out-Null
    Control-Shot restored $initial
    Check 'restored palette bytes' (($reg.GetValue('AccentPalette') -join ',') -eq ($original -join ','))
    Check 'restored menu' ($reg.GetValue('AccentColorMenu') -eq $menu)
    $env:WINMAKASE_THEME_APPS='0'
    & C:\t\cmds\winmakase-omarchy.exe build-menu | Out-Null
    & C:\t\cmds\omarchy.exe theme set tokyo-night | Out-Null
    Control-Shot off $initial
} finally {
    & C:\t\cmds\winmakase-omarchy.exe give-back | Out-Null
    $reg.Close()
}
