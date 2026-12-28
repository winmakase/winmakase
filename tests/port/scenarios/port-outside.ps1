# A click beside an open menu closes it and does nothing more, as with Hyprland: the program beneath gets neither the press nor the release, and the next click is its own again.
# Red on 3aad63a4: the menu closed, and the button beneath was pressed too.
# It alone catches a menu whose closing click also presses what lies under it, and an unseen window of ours that stays and eats the clicks.
# Not in the gate, as nobody has said yet that it should be.
# Must have run: quickshell, winmakase-hypr
. C:\t\port\Signals.ps1; Add-Type -Path C:\t\port\Cover.cs
$dir = 'C:\t\run\grab'; New-Item -ItemType Directory -Force $dir | Out-Null; [IO.File]::WriteAllText("$dir\shell.qml", @'
import QtQuick
import Quickshell
import Quickshell.Hyprland
import Quickshell.Io
ShellRoot {
  id: root
  property bool open: false
  property int cleared: 0
  property int menu: 0
  property int onBar: 0
  PanelWindow {
    id: bar; anchors { top: true; left: true; right: true } implicitHeight: 32; color: "black"
    MouseArea { anchors.fill: parent; acceptedButtons: Qt.AllButtons; onPressed: root.onBar++ }
  }
  PopupWindow {
    id: popup; visible: root.open; anchor.window: bar; anchor.rect.x: 100; anchor.rect.y: 40; implicitWidth: 300; implicitHeight: 200; color: "goldenrod"
    MouseArea { anchors.fill: parent; acceptedButtons: Qt.AllButtons; onPressed: root.menu++ }
  }
  HyprlandFocusGrab { active: root.open; windows: [popup, bar]; onCleared: { root.cleared++; root.open = false } }
  IpcHandler {
    target: "grab"
    function open(on: bool): void { root.open = on }
    function say(): string { return (root.open ? "open" : "shut") + " cleared " + root.cleared + " menu " + root.menu + " bar " + root.onBar }
  }
}
'@)
function Tell { & C:\t\qs\bin\qs.exe --no-color ipc -n -p C:/t/run/grab call -- grab @args 2>&1 | Out-String }
function Says { (Tell say).Trim() }
$codes = @{ left = 2, 4; right = 8, 16; middle = 32, 64 }
function Down([string]$Button) { [Desk]::mouse_event($codes[$Button][0], 0, 0, 0, [UIntPtr]::Zero) }
function Up([string]$Button) { [Desk]::mouse_event($codes[$Button][1], 0, 0, 0, [UIntPtr]::Zero) }
function At([int]$X, [int]$Y) { [Desk]::SetCursorPos($X, $Y) | Out-Null; Pause 250 'a hand rests before it clicks' }
function Turn { [Desk]::mouse_event(0x800, 0, 0, 120, [UIntPtr]::Zero) }
# What came to the program beneath since the last time it was asked, once nothing more comes.
function Beneath { Pause 300 'a click that comes through is there by then'; [Cover]::Mouse() }
function Catchers { @([Desk]::Visible() | Where-Object { $_.Class -eq 'QuickshellFocusGrabCatcher' }).Count }

Start-Hypr | Out-Host
$beneath = [Cover]::Make($false, 0, 60, (Width), 700); $full = [Cover]::Make($false, 0, 0, (Width), (Height)); [Cover]::Show($beneath)
$script:shell = Start-Process C:\t\qs\bin\quickshell.exe -ArgumentList '--no-color -n -p C:/t/run/grab' -PassThru -NoNewWindow -RedirectStandardOutput "$Out\grab.txt" -RedirectStandardError "$Out\grab.err.txt"; $null = [Desk]::Keep($script:shell)
Must 'set-up: the menu''s shell answers' ((Until 20 { (Says) -match '^shut' }) -ge 0) (Says)
[Cover]::Show($beneath); $x = [int]((Width) / 2) + 200; $y = [int]((Height) / 2); At $x $y; $null = [Cover]::Mouse(); Down left; Pause 60 'how long a finger is down'; Up left
$heard = Beneath; Must 'set-up: with no menu a click reaches the program beneath' ($heard -eq '201 202') $heard
function Open-It { $null = Tell open true; $null = Until 3 { @(Shell-Windows).Count -ge 2 }; Pause 200 'it is drawn'; $null = [Cover]::Mouse() }
$n = 0
foreach ($button in 'left', 'right', 'middle') {
  Open-It; if ($button -eq 'left') { Shot 'menu' }; $front = Front; At $x $y; Down $button; $shut = Until 2 { (Says) -match '^shut' }; Pause 100 'the button is still down'; Up $button; $got = Beneath; $n++; $said = Says
  Check "a $button click beside the menu closes it at the press" ($shut -ge 0 -and $said -match "cleared $n ") "after $shut ms: $said"
  Check "and the program beneath hears nothing of it, $button" ($got -eq '') "it heard: $got"
  Check "the keyboard stays where it was, $button" ((Front).Handle -eq $front.Handle) "$(Say-Front $front), then $(Say-Front (Front))"
  Down $button; Pause 60 'how long a finger is down'; Up $button; $got = Beneath; $want = @{ left = '201 202'; right = '204 205'; middle = '207 208' }[$button]
  Check "the next click is the program's again, $button" ($got -eq $want) "it heard: $got"
}
Open-It; At 200 100; Down left; Pause 60 'how long a finger is down'; Up left; $got = Beneath; $in = Says; At 700 16; Down left; Pause 60 'how long a finger is down'; Up left; $got += Beneath; $on = Says
Check 'a click in the menu and one on its bar are theirs, and it stays open' ($in -match '^open .* menu 1 ' -and $on -match '^open .* bar 1$' -and $got -eq '') "$in; $on; beneath: $got"
At $x $y; Turn; Note 'the wheel beside an open menu reaches the program beneath' "'$(Beneath)'"
$null = Tell open false; $null = Until 3 { (Says) -match '^shut' }; Turn; Down left; Pause 60 'how long a finger is down'; Up left; $got = Beneath
Check 'closed by itself, it leaves the very next click to the program' ($got -eq '20a 201 202') "it heard: $got"
# Two quick ones: the first closes, the second is the program's.
Open-It; Down left; Up left; Down left; Up left; $got = Beneath; $said = Says; Check 'of two quick clicks the first closes the menu' ($said -match '^shut' -and $got -notmatch '201.*201') "beneath: $got; $said"
Check 'nothing of ours is left over the screen' ((Catchers) -eq 0) (Catchers)

# Over a program that has the whole monitor the bar is not on top any more, and the menu still is.
[Cover]::Show($full); Pause 1500 'the bar goes below it'; Open-It; Shot 'menu-full'; At $x $y; Down left; $shut = Until 2 { (Says) -match '^shut' }; Up left; $got = Beneath
Check 'over a program that has the whole monitor it is the same' ($shut -ge 0 -and $got -eq '') "after $shut ms, beneath: $got"
Down left; Pause 60 'how long a finger is down'; Up left; $got = Beneath; Check 'and its next click is its own again' ($got -eq '201 202') "it heard: $got"; [Cover]::Hide($full)
End-Shell

# Omarchy's own: the menu of the dock. It is told to stay, as Omarchy's own hides behind the first window.
$own = 'C:\t\home\.config\omarchy\shell.json'; $set = [IO.File]::ReadAllText($(if (Test-Path $own) { $own } else { 'C:\t\omarchy\config\omarchy\shell.json' })) | ConvertFrom-Json; $set.dock | Add-Member visibility always -Force
$null = New-Item -ItemType Directory -Force (Split-Path $own); [IO.File]::WriteAllText($own, ($set | ConvertTo-Json -Depth 20))
Add-Type -ReferencedAssemblies System.Drawing 'using System.Drawing; public static class Dock { public static int[] Middle(int x, int y, int w, int h) { using (var b = new Bitmap(w, h)) { using (var g = Graphics.FromImage(b)) g.CopyFromScreen(x, y, 0, 0, b.Size); int n = 0, a = 0, c = 0; for (var j = 0; j < h; j++) for (var i = 0; i < w; i++) if (b.GetPixel(i, j).ToArgb() == unchecked((int)0xFFA9B1D6)) { n++; a += i; c += j; } return n > 300 ? new[] { x + a / n, y + c / n } : null; } } }'
Start-Shell | Out-Null; [Cover]::Show($beneath); $script:icon = $null; $ms = Until 20 { $script:icon = [Dock]::Middle(([int]((Width) / 2) - 120), ((Height) - 130), 240, 100); $script:icon }; Must 'set-up: the dock is there with the launcher''s icon' ($ms -ge 0) "after $ms ms"
$dx, $dy = $script:icon; function Menu-Look { Look ($dx - 150) ($dy - 150) 300 100 }
At $dx $dy; $null = At-Rest { Menu-Look } 600; $was = Menu-Look; Down right; Pause 60 'how long a finger is down'; Up right; $ms = Until 3 { (Menu-Look) -ne $was }; Pause 500 'it opens'; Shot 'dock-menu'
Must 'set-up: a right click on the dock opens its menu' ($ms -ge 0) "after $ms ms at $dx,$dy"
$open = Menu-Look; $null = [Cover]::Mouse(); At $x ([int]((Height) / 3)); Down left; Pause 60 'how long a finger is down'; Up left; $got = Beneath; $shut = Until 3 { (Menu-Look) -ne $open }; Pause 400 'it goes'; Shot 'dock-menu-gone'
Check 'a click beside the dock''s menu closes it, and the program beneath hears nothing' ($shut -ge 0 -and $got -eq '') "it changed after $shut ms, beneath: $got"
Down left; Pause 60 'how long a finger is down'; Up left; $got = Beneath; Check 'and the next one is the program''s' ($got -eq '201 202') "it heard: $got"
Check 'the shell is alive' (Shell-Alive) ''
