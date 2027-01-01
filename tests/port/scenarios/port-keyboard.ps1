# The shell's menu, launcher and a popup of its bar, and the window manager that alone gives them the keyboard, by the mark the shell puts on their windows. What is expected is what real
# Hyprland did (tests/hyprkey, focus.txt): beside a menu nobody else gets the keyboard, whoever asks; a popup stays open when a program gets it, and has it again when the mouse moves over it.
# It alone catches a menu that is open and hears nothing, as nobody gave it the keyboard, or as a console that nobody saw has it.
# Only with a shell that leaves the keyboard to the window manager (96e8553) and a window manager that gives it by the mark (land/nine).
# Must have run: quickshell, winmakase-hypr
# Start is part of it: it opens over the menu and over the launcher, and what is asked then is who has the keyboard
# Takes long: three kinds of surfaces, each beside everything that takes the keyboard from a program on Windows
. C:\t\port\Signals.ps1
Add-Type -Path C:\t\port\Keyboard.cs; [Keyboard]::Watch("$Out\front.txt")
$env:WINMAKASE_PROFILE = '1'; $x = (Width) / 2; $y = (Height) / 2
Start-Shell | Out-Null; Resting

function Shortcut([string]$Name) { [Desk]::Request($hyprPipe, "dispatch hl.dsp.global(`"$Name`")") | Out-Null }
# The popup above its heading: at y 100 a letter of "January 1" lay on the point, and the open popup was taken for closed (port-keyboard-0101-074852).
$places = @{ menu = @(($x - 143), $y); launcher = @(($x - 440), ($y + 10)); popup = @($x, 40) }
$keys = @{ menu = 'omarchy:menu.root'; launcher = 'omarchy:ipc.omarchy.dock.apps' }
function Shown([string]$What) { $p = $places[$What]; Dark $p[0] $p[1] }
function Open([string]$What) { if ($What -eq 'popup') { Ipc shell summon omarchy.clock '{}' | Out-Null } else { Shortcut $keys[$What] }; (Until 5 { (Shown $What) -and (Shell-Has-Keys) }) -ge 0 }
function Gone([string]$What) { (Until 2 { -not (Shown $What) }) -ge 0 }
# By its windows and not by a pixel: Start fades out over that, and a menu beneath it was taken for closed (port-keyboard-1225-201912).
function Tidy { foreach ($i in 1..4) { if (Shut 1) { break }; Click 60 ((Height) - 120) } }
foreach ($what in 'menu', 'launcher', 'popup') { $ok = Open $what; Shot $what; Keys '{ESC}'; $ok = $ok -and (Gone $what); Must "the $what opens with the keyboard and Escape closes it" $ok "front $([Keyboard]::Describe([Keyboard]::GetForegroundWindow()))"; Tidy }

# ---- Programs that nobody can see ----

# The console of a program that ends at once takes the keyboard before it shows, and shows for a frame or two at most.
# One that is started hidden never takes it. The cloaked window stays longer than the shell waits, or Windows gives the keyboard back.
$thieves = [ordered]@{ 'a passing console' = { $id = [Keyboard]::Start('cmd.exe /c exit', 1, $true); $null = Until 3 { -not (Get-Process -Id $id -ErrorAction SilentlyContinue) } }; 'a cloaked window' = { [Keyboard]::Cloaked(400).Join() } }
# Lets one take the keyboard from what is open, and waits until it is over. Whether it did take it.
# A console takes it twice, hidden and then shown, and as its window goes Windows gives it to the next one, 0.15 s in all (front.txt of port-keyboard-1225-070429).
function Steal([string]$Thief) { $before = [Keyboard]::Unseen; $stood = [Keyboard]::Consoles(); & $thieves[$Thief]; $took = Until 2 { [Keyboard]::Unseen -gt $before }; $null = Until 3 { [Keyboard]::Consoles() -le $stood }; $null = At-Rest { [Keyboard]::GetForegroundWindow() } 300 3; $took -ge 0 }
function Press([string]$Key) { $script:pressed = [DateTime]::Now; Keys $Key }
function Holder { "keyboard with $([Keyboard]::Held($pressed, 300))" }
# With nothing open the keyboard goes on to the desktop after such a console, else to the program behind it.
$alone = 0; $lost = @(); foreach ($i in 1..3) { Open menu | Out-Null; $null = Steal 'a passing console'; Press '{ESC}'; if (Gone menu) { $alone++ } else { $lost += "$i $(Holder)" }; Tidy }
Check 'after a passing console Escape closes the menu on an empty desktop' ($alone -eq 3) "$alone of 3 $($lost -join ' ; ')"
Start-Process charmap; Until 20 { $c = Get-Process charmap -ErrorAction SilentlyContinue; $c -and $c.MainWindowHandle -ne [IntPtr]::Zero } | Out-Null; $app = (Get-Process charmap).MainWindowHandle
# To the left of what the menus show, so that a click on it is beside them.
# The window manager puts a new window in the middle, so not before it has.
$null = At-Rest { [Desk]::Describe($app).X } 700; $r = [Desk]::Describe($app); $ms = Until 10 { [Keyboard]::MoveWindow($app, 40, 300, $r.W, $r.H, $true) | Out-Null; (At-Rest { [Desk]::Describe($app).X } 500 3) -eq 40 }
Check 'Character Map stands beside the menus' ($ms -ge 0) "at $([Desk]::Describe($app).X)"; Shot 'before'
$times = 2; $all = 0; foreach ($thief in $thieves.Keys) {
  $escape = @{ menu = 0; launcher = 0; popup = 0 }; $enter = 0; $took = 0; $wrong = @()
  foreach ($i in 1..$times) {
    foreach ($what in 'menu', 'launcher', 'popup') {
      $ok = Open $what; if (Steal $thief) { $took++ }
      Press '{ESC}'; if ($ok -and (Gone $what)) { $escape[$what]++ } else { $wrong += "$what $i Escape, $(Holder)" }; Tidy
    }
    # Apps is the first entry of the menu.
    $ok = Open menu; if (Steal $thief) { $took++ }
    Press '{ENTER}'; if ($ok -and (Until 2 { Shown launcher }) -ge 0) { $enter++ } else { $wrong += "menu $i Enter, $(Holder)" }
    $null = Until 2 { Shell-Has-Keys }; Keys '{ESC}'; Gone launcher | Out-Null; Tidy
  }
  $all += $took; Check "$thief took the keyboard every time" ($took -eq 4 * $times) "$took of $(4 * $times)"
  foreach ($what in 'menu', 'launcher', 'popup') { Check "after $thief Escape closes the $what" ($escape[$what] -eq $times) "$($escape[$what]) of $times" }
  Check "after $thief Enter works in the menu" ($enter -eq $times) "$enter of $times"
  if ($wrong) { Note "wrong after $thief" ($wrong -join ' ; ') }
}
# Enter in the launcher starts a program.
Open launcher | Out-Null; $null = Steal 'a passing console'; $before = Look-Below; Keys 'character'; $null = Until 5 { (Look-Below) -ne $before }; $null = At-Rest { Look-Below } 400 5; Shot 'launcher-typed'; $null = Steal 'a passing console'; Keys '{ENTER}'
$first = (Get-Process charmap).Id; $ms = Until 10 { @(Get-Process charmap).Count -eq 2 }; Check 'after such a console the launcher takes a search and Enter' ($ms -ge 0) "Character Map in $ms ms"; $second = Get-Process charmap | Where-Object { $_.Id -ne $first }
if ($second) { $ms = Until 5 { $second.Refresh(); $second.MainWindowHandle -ne [IntPtr]::Zero -and [Keyboard]::GetForegroundWindow() -eq $second.MainWindowHandle }; Check 'and what it starts has the keyboard' ($ms -ge 0) "after $ms ms, front $([Keyboard]::Describe([Keyboard]::GetForegroundWindow()))"; $second | Stop-Process -Force }; $null = Until 5 { @(Get-Process charmap).Count -eq 1 }; Tidy

# ---- Programs that can be seen ----

# Lets Character Map ask for the front as a program does that Windows lets, and says who has the keyboard once nobody moves it any more.
function Asks { [Keyboard]::Nudge(); $script:let = [Keyboard]::SetForegroundWindow($app); $null = At-Rest { [Keyboard]::GetForegroundWindow() } 400 3; [Keyboard]::Describe([Keyboard]::GetForegroundWindow()) }
function App-Has-Keys { [Keyboard]::GetForegroundWindow() -eq $app }
foreach ($what in 'menu', 'launcher', 'popup') {
  Open $what | Out-Null; Keys '{ESC}'; $gone = Gone $what; $ms = Until 3 { App-Has-Keys }; Check "when the $what closes the program beneath has the keyboard again" ($gone -and $ms -ge 0) "after $ms ms, front $([Keyboard]::Describe([Keyboard]::GetForegroundWindow()))"; Tidy
  $r = [Desk]::Describe($app); Open $what | Out-Null; Click ($r.X + 40) ($r.Y + $r.H - 20); Check "a click on a program closes the $what" ((Gone $what) -and @(Get-Process charmap, msconfig -ErrorAction SilentlyContinue).Count -eq 1) "at $($r.X + 40),$($r.Y + $r.H - 20)"; Tidy
  # Omarchy binds Alt+Tab to its own way to the next window, so Windows' list never comes.
  Open $what | Out-Null; $heard = Once { [Keyboard]::AltTab() } 'hypr chord name=ALT+TAB' 3; $gone = Gone $what; $null = At-Rest { [Keyboard]::GetForegroundWindow() } 400 3
  Check "Omarchy's Alt+Tab leaves the $what open and with the keyboard" ($heard -ge 0 -and -not $gone -and (Shown $what) -and (Shell-Has-Keys)) "heard after $heard ms, front $([Keyboard]::Describe([Keyboard]::GetForegroundWindow()))"; Tidy
  # Both of the kinds that have opened over a menu: a console, and a program with a window of its own.
  foreach ($new in 'cmd.exe /k', 'charmap.exe') {
    Open $what | Out-Null; $id = [Keyboard]::Start($new, 1, $true); $ms = Until 5 { @([Desk]::Visible() | Where-Object { $_.Process -eq $id -or $_.Class -match 'ConsoleWindowClass|CASCADIA' }).Count }; $null = At-Rest { [Keyboard]::GetForegroundWindow() } 500 5
    Check "a window that opens beside the $what takes nothing from it ($($new -replace ' .*'))" ($ms -ge 0 -and (Shown $what) -and (Shell-Has-Keys)) "its window after $ms ms, front $([Keyboard]::Describe([Keyboard]::GetForegroundWindow()))"
    Stop-Process -Id $id -Force; $null = Until 5 { -not (Get-Process -Id $id -ErrorAction SilentlyContinue) }; Tidy
  }
}
foreach ($what in 'menu', 'launcher') {
  Open $what | Out-Null; $front = Asks; $kept = (Shown $what) -and (Shell-Has-Keys); Keys '{ESC}'; Check "a program that asks for the front gets nothing beside the $what" ($let -and $kept -and (Gone $what)) "Windows let it: $let, front $front"; Tidy
}
Open popup | Out-Null; $front = Asks; Check 'beside a popup it gets the keyboard, and the popup stays' ($let -and (App-Has-Keys) -and (Shown popup)) "Windows let it: $let, front $front"
[Desk]::mouse_event(1, 1, 0, 0, [UIntPtr]::Zero); $ms = Until 2 { Shell-Has-Keys }; Keys '{ESC}'; Check 'and has it again when the mouse moves over it' ($ms -ge 0 -and (Gone popup)) "after $ms ms"; Tidy

# Start is Windows' own and takes the keyboard from anything. What may not be is a menu that is still open afterwards and hears nothing.
function Start-Has-Keys { [Keyboard]::Describe([Keyboard]::GetForegroundWindow()) -match '^\d+ (SearchHost|StartMenuExperienceHost|ShellExperienceHost) ' }
# Each Escape waits for what it does, or the last one would close what is beneath. Windows 22621 left Start open after the first, and Start over the menu was taken for a closed menu (port-keyboard-1226-032906).
function Start-Goes { Until 10 { Keys '{ESC}'; (Until 1.5 { -not (Start-Has-Keys) }) -ge 0 } }
Open menu | Out-Null; Keys '^{ESC}'; $null = Until 3 { -not (Shell-Has-Keys) }; $null = At-Rest { [Keyboard]::GetForegroundWindow() } 500 5; Shot 'start-menu'; $said = [Keyboard]::Describe([Keyboard]::GetForegroundWindow()); Check 'Start opens over the menu and keeps the keyboard' (-not (Shell-Has-Keys)) "front $said"
$ms = Start-Goes; Must 'set-up: Start over the menu goes at Escape' ($ms -ge 0) "after $ms ms, front $([Keyboard]::Describe([Keyboard]::GetForegroundWindow()))"; $null = At-Rest { Look-Below } 500 5; $open = Shown menu; Check 'and when it goes the menu is closed or hears' (-not $open -or (Shell-Has-Keys)) "open $open, front $([Keyboard]::Describe([Keyboard]::GetForegroundWindow()))"; Tidy

# Red here: the Windows key alone opens Start, as it did until kit thirteen, or leaves the launcher open. It is Super, and by itself it opens the apps and closes them again.
$ready = Open launcher; Chord 0x5B; $went = Gone launcher; $ms = Until 3 { App-Has-Keys }; $null = At-Rest { [Keyboard]::GetForegroundWindow() } 500 5
Check 'the Windows key alone closes the launcher, and Start stays away' ($ready -and $went -and $ms -ge 0 -and (App-Has-Keys)) "launcher open with the keyboard: $ready, closed: $went, the program beneath has it after $ms ms, front $([Keyboard]::Describe([Keyboard]::GetForegroundWindow()))"; Tidy

# Start over the launcher, by Ctrl and Escape, and typed into as soon as it has the keyboard. Windows goes from Start's window to that of its search then, and a launcher that takes the keyboard between the two gets the letters.
function Search-Field { Look ($x - 427) ($y - 275) 853 36 }
$ready = Open launcher; $empty = At-Rest { Search-Field } 500 5; Keys '^{ESC}'; $ms = Until 5 { Start-Has-Keys }; Check 'Start opens over the launcher too' ($ready -and $ms -ge 0) "launcher open with the keyboard: $ready, Start has it after $ms ms, front $([Keyboard]::Describe([Keyboard]::GetForegroundWindow()))"
$typed = [DateTime]::Now; foreach ($letter in 'c', 'h', 'a') { Keys $letter }; $null = At-Rest { Look-Below } 700 8; Shot 'start-typed'; $had = [Keyboard]::Held($typed, 20000)
Check 'what is typed into Start stays there' ((Start-Has-Keys) -and $had -notmatch 'quickshell') "keyboard with $had"
$ms = Start-Goes; $back = Until 2 { Shell-Has-Keys }; $null = At-Rest { Look-Below } 500 5; Shot 'start-gone'; $same = (Search-Field) -eq $empty; $open = Shown launcher; Keys '{ESC}'; $closes = Gone launcher
Check 'and when Start goes the launcher has the keyboard, and none of the letters' ($ms -ge 0 -and $back -ge 0 -and $open -and $same -and $closes) "Start gone after $ms ms, the launcher has the keyboard $back ms later, open $open, its search as before $same, closed by Escape $closes"; Tidy

# One that takes it again and again. The window manager gives up then and says so, and the shell closes the menu.
function Refusals { Get-ChildItem C:\t\home\.local\state\winmakase\logs\shell-*.log | Sort-Object CreationTime | Get-Content | Where-Object { $_ -match ' keyboard-refused ' } }
$refused = @(Refusals).Count; Must 'set-up: the menu is open and has the keyboard' (Open menu) "front $([Keyboard]::Describe([Keyboard]::GetForegroundWindow()))"; $t = [Keyboard]::Stubborn(3000); $ms = Until 3 { -not (Shown menu) }; $t.Join(); $lines = @(Refusals | Select-Object -Skip $refused)
Check 'the menu closes when it cannot have the keyboard, as the window manager says so' ($ms -ge 0 -and $lines.Count -gt 0 -and $lines[-1] -match 'closed=yes') "in $ms ms, $($lines -join ' ; ')"; Tidy

# The shell stands still for longer than the window manager waits, 0.9 s, from the moment that it is asked in front and nobody is there, as when it draws something for the first time: 976 ms for the emojis, and the picker was gone before anybody saw it
# (keys-walk-1226-081931). The word that it could not have the keyboard comes when it has it already.
Add-Type 'using System; using System.Diagnostics; using System.Runtime.InteropServices; using System.Threading; public static class Slow { [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr GetPropW(IntPtr h, string n); [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h); [DllImport("user32")] static extern IntPtr GetForegroundWindow(); [DllImport("ntdll")] static extern int NtSuspendProcess(IntPtr p); [DllImport("ntdll")] static extern int NtResumeProcess(IntPtr p); public static volatile int Held; public static Thread Hold(IntPtr p, IntPtr h, int ms) { Held = -1; var t = new Thread(delegate() { var w = Stopwatch.StartNew(); while (GetPropW(h, "winmakase-keyboard") == IntPtr.Zero || !IsWindowVisible(h) || GetForegroundWindow() != IntPtr.Zero) if (w.ElapsedMilliseconds > 5000) return; if (NtSuspendProcess(p) != 0) return; try { Held = (int)w.ElapsedMilliseconds; Thread.Sleep(ms); } finally { NtResumeProcess(p); } }) { Priority = ThreadPriority.Highest }; t.Start(); return t; } }'
# Between the call for the front and Windows' answer lie a few milliseconds, 3 in port-keyboard-1226-184927, where the standstill came too late and nobody gave up. So it is tried up to four times.
foreach ($try in 1..4) {
  Open menu | Out-Null; $m = [Keyboard]::GetForegroundWindow(); Keys '{ESC}'; $null = Gone menu; Tidy; $refused = @(Refusals).Count; $t = [Slow]::Hold($shell.Handle, $m, 1200); Shortcut $keys.menu; $t.Join()
  $null = Until 3 { @(Refusals).Count -gt $refused }; $null = At-Rest { "$(Shown menu) $([Keyboard]::GetForegroundWindow())" } 800 5; $lines = @(Refusals | Select-Object -Skip $refused)
  if ($lines -or $try -eq 4) { break }; Keys '{ESC}'; $null = Gone menu; Tidy
}
Must 'set-up: the shell stood still as its menu wanted the keyboard, and the window manager gave up on it' ([Slow]::Held -ge 0 -and $lines.Count -gt 0) "held after $([Slow]::Held) ms at try $try, $($lines -join ' ; ')"
Check 'a menu that is slow to come stays open and has the keyboard' ((Shown menu) -and (Shell-Has-Keys)) "open $(Shown menu), front $([Keyboard]::Describe([Keyboard]::GetForegroundWindow())), $($lines -join ' ; ')"; Keys '{ESC}'; Check 'and Escape closes it' (Gone menu); Tidy

# KNOWN, AND A NOTE THAT HOLDS NOTHING: a window that comes in front unseen and is never seen keeps the keyboard from an open menu for as long as it stays (kit nine, port-keyboard-1225-205055).
# Start's search window is unseen too when Windows puts it in front, so the window manager can't tell them apart at that moment. No program is known to stay like that, only this test's window.
# Open: whether there is a bound for it is for the design session to say. If there is, this is a check again. What was seen and then is not any more is another matter: port-tray has that.
$ready = Open menu; $unseen = [Keyboard]::Unseen; $t = [Keyboard]::Cloaked(3000); $took = (Until 2 { [Keyboard]::Unseen -gt $unseen }) -ge 0
# When that window goes Windows gives the keyboard back by itself, which doesn't count.
$ms = Until 5 { -not [Keyboard]::Holding -or (Shell-Has-Keys) }; $back = [Keyboard]::Holding; $open = Shown menu; if ($back) { Keys '{ESC}' }; $closes = $back -and (Gone menu); $t.Join()
Note 'known: a never-seen window in front keeps the keyboard from an open menu' "the menu was open and had the keyboard: $ready, that window took it: $took, the menu had it back while that window was there: $back, waited $ms ms, menu still open: $open, closed by Escape: $closes. Not judged; the design session has the word"; Tidy

Check 'the shell is still running' (Shell-Alive)
Check-Omarchy 'after'
