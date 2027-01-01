# The launcher shows every app with its own icon: on the first start, at once on the next one, and for an app that is
# installed while the shell runs. What an earlier shell saved of them is taken away, so that the first start is one.
# It alone catches an app without an icon, a second start that reads them all again, and an icon that the shell keeps and can't read any more.
# Must have run: quickshell, winmakase-hypr
. C:\t\port\Signals.ps1
Add-Type -AssemblyName System.Drawing
$x = [int]((Width) / 2); $y = [int]((Height) / 2)
# The dark of its card and the light line around it: the whole screen is as dark while the shell starts.
function Launcher-Shown { (Dark ($x - 440) ($y + 10)) -and [Desk]::Pixel($x - 450, $y + 10)[2] -gt 170 }
function Open-Launcher { Resting; [Desk]::Request($hyprPipe, 'dispatch hl.dsp.global("omarchy:ipc.omarchy.dock.apps")') | Out-Null; Until 8 { (Launcher-Shown) -and (Shell-Has-Keys) } }
function Close-Launcher { Keys '{ESC}'; Until 4 { -not (Launcher-Shown) } | Out-Null; $null = Shut }
# The places of the icons of the first 28 apps, seven in a row. What is drawn in each, as pixels unlike the card.
function Icons([string]$Shot) {
  $b = [Drawing.Bitmap]::FromFile("$Out\$Shot.png"); $card = $b.GetPixel($x - 440, $y + 10); $all = @()
  foreach ($r in 0..3) { foreach ($c in 0..6) {
    $corner = $b.GetPixel($x - 370 + 123 * $c - 27, $y - 197 + 126 * $r - 27); $clear = [math]::Abs($corner.R - $card.R) + [math]::Abs($corner.G - $card.G) + [math]::Abs($corner.B - $card.B) -lt 12
    $n = 0; $h = [Text.StringBuilder]::new(); foreach ($dy in 0..27) { foreach ($dx in 0..27) { $p = $b.GetPixel($x - 370 + 123 * $c - 28 + 2 * $dx, $y - 197 + 126 * $r - 28 + 2 * $dy); if ([math]::Abs($p.R - $card.R) + [math]::Abs($p.G - $card.G) + [math]::Abs($p.B - $card.B) -gt 40) { $n++; [void]$h.Append('1') } else { [void]$h.Append('0') } } }
    $all += [pscustomobject]@{ Clear = $clear; Drawn = $n; Shape = $h.ToString() } } }
  $b.Dispose(); $all
}
function Say($Icons) { "$(@($Icons | Where-Object Clear).Count) with a clear corner, $(@($Icons | Where-Object { $_.Drawn -gt 60 }).Count) of 28 drawn, $(@($Icons.Shape | Sort-Object -Unique).Count) shapes, pixels $($Icons.Drawn -join ' ')" }
function Start-Again([string]$Log) {
  End-Shell
  $script:shell = Start-Process C:\t\qs\bin\quickshell.exe -ArgumentList '--no-color -n -p /t/omarchy/shell' -PassThru -NoNewWindow -RedirectStandardOutput "$Out\$Log.txt" -RedirectStandardError "$Out\$Log.err.txt"; $null = [Desk]::Keep($script:shell)
  # A second start has no cover to take away, so it never says that it did.
  $ms = Until 60 { (Ipc shell ping) -match 'ok|pong' }; $null = Until 60 { Select-String -Path "$Out\$Log.txt" -Pattern 'startup-reveal-done|idle-monitor: active' -Quiet }; $ms
}
function Kept { Get-ChildItem "$env:LOCALAPPDATA" -Recurse -Directory -Filter apps -ErrorAction SilentlyContinue | Where-Object { Test-Path "$($_.FullName)\list" } | Select-Object -First 1 }
End-Shell; $old = Kept; if ($old) { Remove-Item $old.FullName -Recurse -Force }; Check 'set-up: no list of apps is there from before' (-not (Kept)) "$($old.FullName)"
Start-Shell | Out-Null; $ms = Until 60 { Kept }; Must 'the shell keeps a list of the apps' ($ms -ge 0) "$ms ms after it was up"; $kept = Kept
$null = At-Rest { [IO.Directory]::GetFiles($kept.FullName, '*.png').Count } 1500 30
Note 'kept' "$($kept.FullName): $(@(Get-ChildItem "$($kept.FullName)\*.png").Count) icons, $([math]::Round((Get-ChildItem $kept.FullName | Measure-Object Length -Sum).Sum / 1KB)) KB"
Open-Launcher | Out-Null; $null = At-Rest { Look-Below } 700; Shot 'first'; $i = Icons 'first'; Check 'every app in the launcher has an icon, and most have clear corners' (@($i | Where-Object Clear).Count -ge 20 -and @($i | Where-Object { $_.Drawn -gt 60 }).Count -eq 28 -and @($i.Shape | Sort-Object -Unique).Count -ge 20) (Say $i); Close-Launcher
# The next start has the list and the icons from the last one.
Remove-Item "$Out\second.png" -ErrorAction SilentlyContinue; $ms = Start-Again 'shell-second'; $o = Open-Launcher; Shot 'second'; $i = Icons 'second'; Check 'the next start has them at once' (@($i | Where-Object { $_.Drawn -gt 60 }).Count -eq 28) "answered after $ms ms, launcher $o ms later, $(Say $i)"; Close-Launcher
# An app that is installed while the shell runs.
$charmap = $i[0].Shape; $s = (New-Object -ComObject WScript.Shell).CreateShortcut("$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Aardvark.lnk"); $s.TargetPath = 'C:\Windows\System32\winver.exe'; $s.Save()
$listed = Until 100 { (Still "$($kept.FullName)\list") -match "A\x00?a\x00?r\x00?d\x00?v" }
$new = @{}; $ms = Until 20 { Open-Launcher | Out-Null; $null = At-Rest { Look-Below } 700; Shot 'installed'; $new.icons = Icons 'installed'; Close-Launcher; $new.icons[0].Shape -ne $charmap -and $new.icons[0].Drawn -gt 60 -and $new.icons[1].Shape -eq $charmap }
Check 'an app that is installed shows up with its icon' ($listed -ge 0 -and $ms -ge 0) "in its list after $listed ms, seen $ms ms later, $(Say $new.icons)"
# The dock shows what runs. Omarchy leaves out a window that no app claims, so each of these has to be known by its program: a packaged app, whose program only its package tells, and File Explorer, which is no program to the Start menu.
# It is told to stay, as Omarchy's own hides behind the first window.
$own = 'C:\t\home\.config\omarchy\shell.json'; $was = if (Test-Path $own) { [IO.File]::ReadAllText($own) }
$set = if ($was) { $was } else { [IO.File]::ReadAllText('C:\t\omarchy\config\omarchy\shell.json') }; $set = $set | ConvertFrom-Json; $set.dock | Add-Member visibility always -Force
$null = New-Item -ItemType Directory -Force (Split-Path $own); [IO.File]::WriteAllText($own, ($set | ConvertTo-Json -Depth 20)); [Desk]::SetCursorPos($x, 200) | Out-Null
# By the launcher's own icon, which stands further to the left when an app stands beside it. The dock lets through what lies beneath, so its picture changes with any window: until 26 December this was green with a dock that showed no app
# (port-icons-1226-092034).
Add-Type -ReferencedAssemblies System.Drawing 'using System.Drawing; public static class Dock { public static int Left(int x, int y, int w, int h) { using (var b = new Bitmap(w, h)) { using (var g = Graphics.FromImage(b)) g.CopyFromScreen(x, y, 0, 0, b.Size); int n = 0, left = w; for (var j = 0; j < h; j++) for (var i = 0; i < w; i++) if (b.GetPixel(i, j).ToArgb() == unchecked((int)0xFFA9B1D6)) { n++; if (i < left) left = i; } return n > 300 ? left : -1; } } }'
# With no Windows taskbar the dock sits 48 pixels lower. Include the bottom
# of the screen for both the launcher and the minimised program.
function Look-Dock { [Dock]::Left(($x - 120), ((Height) - 130), 240, 130) }
function Has-App { $l = Look-Dock; $l -ge 0 -and $l -lt $bare }
function Close-Folders { (New-Object -ComObject Shell.Application).Windows() | ForEach-Object { $_.Quit() } }
$apps = @(
  @{ Name = 'Notepad'; Package = 'Microsoft.WindowsNotepad'; Open = { Start-Process notepad.exe }; Close = { End-All Notepad } }
  @{ Name = 'Terminal'; Package = 'Microsoft.WindowsTerminal'; Open = { Start-Process wt.exe }; Close = { End-All WindowsTerminal } }
  # Its window is in a frame of Windows' own, so only the mark on that window tells whose it is.
  @{ Name = 'Calculator'; Package = 'Microsoft.WindowsCalculator'; Open = { Start-Process calc.exe }; Close = { End-All CalculatorApp } }
  @{ Name = 'File Explorer'; Open = { Start-Process explorer.exe 'C:\Windows\Media' }; Close = { Close-Folders } }
  # Noren calls a game of Steam's by its number there, so the dock knows it only if its shortcut has the number too: one of Steam's own says it, one to the game itself doesn't.
  @{ Name = 'a game with a shortcut of Steam'; Class = 'steam_app_12345'; Open = { Start-Process "$games\common\Zwone\zwone.exe" }; Close = { End-All zwone } }
  @{ Name = 'a game with a shortcut to its program'; Class = 'steam_app_67890'; Open = { Start-Process "$games\common\Zw Two\bin\zwtwo.exe" }; Close = { End-All zwtwo } }
)
# No Steam is needed for it: two programs of our own in a folder like its library, with the lists that it keeps beside the games.
$games = 'C:\games\steamapps'; $menu = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs"; $links = "$menu\Zwone.url", "$menu\Zwtwo.lnk"
$null = New-Item -ItemType Directory -Force "$games\common\Zwone", "$games\common\Zw Two\bin"
Add-Type -OutputAssembly "$games\common\Zwone\zwone.exe" -OutputType WindowsApplication -ReferencedAssemblies System.Windows.Forms, System.Drawing 'using System.Windows.Forms; static class P { static void Main() { Application.Run(new Form { Text = "a game", Width = 600, Height = 400 }); } }'
Copy-Item "$games\common\Zwone\zwone.exe" "$games\common\Zw Two\bin\zwtwo.exe"
foreach ($g in @('12345', 'Zwone'), @('67890', 'zw two')) { [IO.File]::WriteAllText("$games\appmanifest_$($g[0]).acf", "`"AppState`"`n{`n`t`"appid`"`t`t`"$($g[0])`"`n`t`"installdir`"`t`t`"$($g[1])`"`n}`n") }
[IO.File]::WriteAllText($links[0], "[InternetShortcut]`r`nURL=steam://rungameid/12345`r`n"); $s = (New-Object -ComObject WScript.Shell).CreateShortcut($links[1]); $s.TargetPath = "$games\common\Zw Two\bin\zwtwo.exe"; $s.Save()
function In-List([string]$Text) { $t = Still "$($kept.FullName)\list"; $t -replace "\x00" -match [regex]::Escape($Text) }
$ms = Until 60 { (In-List 'steam://rungameid/12345') -and (In-List 'zwtwo.exe') }; Must 'set-up: the shell lists both games' ($ms -ge 0) "after $ms ms"
function Class-Of($Win) { @([Desk]::Request($hyprPipe, 'j/clients') | ConvertFrom-Json | ForEach-Object { $_ } | Where-Object { $_.pid -eq $Win.Process } | ForEach-Object { $_.class })[0] }
function New-AppWindow($Previous) {
  # The frame is above the new window and has the window manager's PID.
  [Desk]::Visible() | Where-Object {
    $_.Class -ne 'noren-rings' -and $_.Handle -notin $Previous -and $_.W -gt 200
  } | Select-Object -First 1
}
$bare = [int](At-Rest { Look-Dock } 1500 15); Shot 'dock-bare'; $packaged = 0; Must "set-up: the dock is there with the launcher's icon" ($bare -gt 0) "at $bare"
foreach ($app in $apps) {
  if ($app.Package -and -not (Get-AppxPackage $app.Package)) { Note $app.Name 'is not on this Windows as a packaged app'; continue }
  $packaged += [int][bool]$app.Package; $before = @([Desk]::Visible().Handle); $null = & $app.Open; $new = @{}
  $ms = Until 20 { $new.is = New-AppWindow $before; $new.is }; Must "set-up: $($app.Name) opens" ($ms -ge 0) "$ms ms, $(if ($new.is) { Describe $new.is })"
  if ($app.Class) { $null = Until 5 { (Class-Of $new.is) -eq $app.Class }; $is = Class-Of $new.is; Must "set-up: Noren calls $($app.Name) by its number" ($is -eq $app.Class) "$is" }
  $shows = Until 10 { Has-App }; $null = At-Rest { Look-Dock } 1000; Shot "dock-$($app.Name -replace ' ')"; & $app.Close; $gone = Until 15 { (Look-Dock) -eq $bare }
  Check "the dock shows $($app.Name) while it is open" ($shows -ge 0 -and $gone -ge 0) "there after $shows ms, away $gone ms after it was closed"
}
# A minimised window has a place in the dock whatever its program is, as the dock is the only way back to it. Omarchy has a picture only for apps, and for the rest it asks for any program's, which Windows has nowhere: the place was empty
# (lane3, 27 December, 06:24).
Add-Type -ReferencedAssemblies System.Drawing 'using System; using System.Drawing; using System.Runtime.InteropServices; public static class Lone { [DllImport("user32")] public static extern bool ShowWindow(IntPtr h, int how); public static int Pink(int x, int y, int w, int h) { using (var b = new Bitmap(w, h)) { using (var g = Graphics.FromImage(b)) g.CopyFromScreen(x, y, 0, 0, b.Size); int n = 0; for (var j = 0; j < h; j++) for (var i = 0; i < w; i++) { var c = b.GetPixel(i, j); if (c.R > 240 && c.G < 20 && c.B > 240) n++; } return n; } } }'
$lone = "$games\nowhere.exe"; $b = New-Object Drawing.Bitmap 256, 256; $g = [Drawing.Graphics]::FromImage($b); $g.Clear([Drawing.Color]::Magenta); $g.Dispose(); $m = New-Object IO.MemoryStream; $b.Save($m, [Drawing.Imaging.ImageFormat]::Png); $b.Dispose(); $png = $m.ToArray()
[IO.File]::WriteAllBytes("$games\pink.ico", [byte[]](@(0, 0, 1, 0, 1, 0, 0, 0, 0, 0, 1, 0, 32, 0) + [BitConverter]::GetBytes($png.Length) + [BitConverter]::GetBytes(22) + $png))
$with = New-Object CodeDom.Compiler.CompilerParameters; $with.GenerateExecutable = $true; $with.OutputAssembly = $lone; $with.CompilerOptions = "/target:winexe /win32icon:$games\pink.ico"; $null = $with.ReferencedAssemblies.AddRange(@('System.Windows.Forms.dll', 'System.Drawing.dll', 'System.dll'))
# Not with Add-Type: it would load the program into this script too, and then its file stays till the script ends.
$made = (New-Object Microsoft.CSharp.CSharpCodeProvider).CompileAssemblyFromSource($with, 'using System.Windows.Forms; static class P { static void Main() { Application.Run(new Form { Text = "in no list", Width = 600, Height = 400 }); } }'); Must 'set-up: the program is built' ($made.Errors.Count -eq 0) "$($made.Errors)"
function Pink { [Lone]::Pink(($x - 120), ((Height) - 130), 240, 130) }
$before = @([Desk]::Visible().Handle); Start-Process $lone; $new = @{}; $ms = Until 20 { $new.is = New-AppWindow $before; $new.is }; Must 'set-up: a program that is in no list opens' ($ms -ge 0 -and -not (In-List 'nowhere')) "$ms ms, $(if ($new.is) { Describe $new.is })"
$left = At-Rest { Look-Dock } 1000; $none = Pink; Must 'set-up: it has no place in the dock while it is open' ($left -eq $bare -and $none -eq 0) "the launcher's icon at $left, $none pixels of its colour"
# As Super+M does it. What minimises itself, or is minimised from outside, is up again at once.
$did = [Desk]::Request($hyprPipe, "dispatch hl.dsp.window.move({ window = 'address:0x$('{0:x}' -f [long]$new.is.Handle)', workspace = 'special:minimized', follow = false })"); Must 'set-up: the window manager puts it into the dock' ($did -match '^ok') "$did"
$there = Until 10 { Has-App }; Must 'set-up: minimised it has a place there' ($there -ge 0) "after $there ms"; $ms = Until 5 { (Pink) -gt 300 }; $null = At-Rest { Pink } 500; Shot 'dock-in-no-list'; $n = Pink
Check 'the dock shows a minimised window that no app has with the icon of its program' ($ms -ge 0) "after $ms ms, $n pixels of its colour"
End-All nowhere; $gone = Until 15 { (Look-Dock) -eq $bare }; Check 'and its place goes with it' ($gone -ge 0) "after $gone ms"
Must 'set-up: one of them is a packaged app' ($packaged -gt 0) "$packaged"
Remove-Item $links; [IO.Directory]::Delete('C:\games', $true)
if ($was) { [IO.File]::WriteAllText($own, $was) } else { Remove-Item $own }
Check 'the shell is still running' (Shell-Alive)
Get-ChildItem "$($kept.FullName)\*.png" | Select-Object -First 3 | Copy-Item -Destination $Out
function Bad([string]$In) { Select-String -Path "$Out\$In.txt" -Pattern 'Cannot open: file:///C|Error decoding|Could not (open|list) the Apps' | ForEach-Object Line }
$bad = @(Bad 'shell*'); Check 'nothing wrong in the log' ($bad.Count -eq 0) "$($bad.Count) lines $(($bad | Select-Object -First 3) -join ' ; ')"
# And the same look finds something: the kept icons are spoilt for one start.
End-Shell; Get-ChildItem "$($kept.FullName)\*.png" | ForEach-Object { [IO.File]::WriteAllText($_.FullName, 'no picture') }
$null = Start-Again 'spoilt'; Open-Launcher | Out-Null; $ms = Until 10 { Bad 'spoilt' }; $n = @(Bad 'spoilt').Count; Close-Launcher; End-Shell; Remove-Item $kept.FullName -Recurse -Force
Must 'set-up: an icon that cannot be read is found in the log' ($ms -ge 0) "$n lines after $ms ms"
