# The stand-in's own hypr-win with Noren behind it: the Windows key as Super. Every chord that Windows has something of its own on and Omarchy has a bind for
# is ours, once, and Windows' does not come; Win alone opens the apps and not Start; what is typed behind a chord is there once; and no key hangs after another desktop,
# a chord the hook missed, or an administrator's window. The whole program is here in place of the miniature, with the same few binds, so each Win+Left and
# Win+Right is a focus call of Noren's between two tiles. Noren's own windows are not counted among those a chord has opened. Windows lets nobody with
# ordinary rights place an administrator's window, so the one tile beside it has the whole screen and covers it at every click. The scenario, which has the
# rights, puts it on top again before it clicks on it.
# Start is part of it: neither Win alone nor a chord may open it
. C:\t\tiler\behind.ps1
# The Windows key as Super. Every chord that Windows has something of its own on and Omarchy has a bind for, by the list in docs/keys-on-windows.md:
# ours comes, once, and Windows' does not. Win alone does what is on Super+Alt+Space, and Start opens for neither. What is typed behind a chord goes where the chord goes.
# Coming back from another desktop, which stands for the lock screen here, no key is held. The desk is the miniature of the stand-in's tests/seam, with
# the real hook, and a config that writes each chord down. Keys are made up here: a real keyboard, the real lock screen, a UAC prompt and the Xbox bar are
# for a laptop. Win+L is not pressed, as it does lock, and nobody can sign in here again: hypr-win-ours-1224-210840 ended with it.
# Must have run: winmakase-hypr
. C:\t\hypr-tools\trial.ps1
. C:\t\hypr\tools.ps1; . $asNoren
. C:\t\hypr-tools\low.ps1
. C:\t\tiler\apps.ps1
Add-Type @'
using System; using System.Runtime.InteropServices; using System.Threading;
public static class Other {
  [DllImport("dwmapi")] static extern int DwmGetWindowAttribute(IntPtr h, int attribute, out int value, int size);
  public static int Cloak(long h) {
    int flags;
    return DwmGetWindowAttribute(new IntPtr(h), 14, out flags, 4) == 0 ? flags : -1;
  }
  [DllImport("user32", CharSet = CharSet.Unicode, SetLastError = true)] static extern IntPtr CreateDesktopW(string n, IntPtr a, IntPtr b, uint f, uint access, IntPtr s);
  [DllImport("user32", SetLastError = true)] static extern bool SwitchDesktop(IntPtr d); [DllImport("user32", SetLastError = true)] static extern bool SetThreadDesktop(IntPtr d);
  [DllImport("user32")] static extern IntPtr GetThreadDesktop(uint t); [DllImport("kernel32")] static extern uint GetCurrentThreadId(); [DllImport("user32")] static extern bool CloseDesktop(IntPtr d);
  [DllImport("user32")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int t, uint flags);
  [DllImport("user32")] static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
  static void Need(bool ok, string what) { if (!ok) throw new Exception(what + ": error " + Marshal.GetLastWin32Error()); }
  // Shows an empty desktop, lets the key go there or not, and comes back.
  public static string Visit(int key, int ms) {
    var home = GetThreadDesktop(GetCurrentThreadId()); var d = CreateDesktopW("elsewhere", IntPtr.Zero, IntPtr.Zero, 0, 0x10000000, IntPtr.Zero); Need(d != IntPtr.Zero, "a second desktop"); string wrong = "";
    var t = new Thread(delegate() { try { Need(SetThreadDesktop(d), "a thread on it"); Need(SwitchDesktop(d), "show it"); Thread.Sleep(ms); if (key != 0) keybd_event((byte)key, 0x5B, 3, UIntPtr.Zero); Thread.Sleep(ms); } catch (Exception e) { wrong = e.Message; } finally { if (!SwitchDesktop(home)) wrong += " and not back"; } });
    t.Start(); t.Join(); CloseDesktop(d); return wrong;
  }
}
'@
# Stops a program while keys are pressed, as a computer with no time for it does.
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Stop1 {
  [DllImport("kernel32")] static extern IntPtr OpenProcess(uint a, bool i, int id); [DllImport("kernel32")] static extern bool CloseHandle(IntPtr h);
  [DllImport("ntdll")] static extern int NtSuspendProcess(IntPtr h); [DllImport("ntdll")] static extern int NtResumeProcess(IntPtr h);
  static IntPtr held;
  public static bool Hold(int id) { held = OpenProcess(0x800, false, id); return NtSuspendProcess(held) == 0; }
  public static void Go() { if (held != IntPtr.Zero) { NtResumeProcess(held); CloseHandle(held); held = IntPtr.Zero; } }
}
'@
$chords = @('Win+A', 'Win+C', 'Win+D', 'Win+F', 'Win+G', 'Win+I', 'Win+J', 'Win+K', 'Win+M', 'Win+O', 'Win+Q', 'Win+S', 'Win+T', 'Win+U', 'Win+V', 'Win+W', 'Win+X', 'Win+1', 'Win+2', 'Win+3', 'Win+4', 'Win+5', 'Win+6', 'Win+7', 'Win+8', 'Win+9', 'Win+0', 'Win+Left', 'Win+Right', 'Win+Up', 'Win+Down', 'Win+Tab', 'Win+Space', 'Win+Escape', 'Win+Home', 'Win+Print', 'Win+Comma', 'Win+Slash', 'Win+Equal', 'Win+Minus', 'Win+Shift+A', 'Win+Shift+M', 'Win+Shift+S', 'Win+Shift+T', 'Win+Shift+1', 'Win+Shift+2', 'Win+Shift+3', 'Win+Shift+4', 'Win+Shift+5', 'Win+Shift+6', 'Win+Shift+7', 'Win+Shift+8', 'Win+Shift+9', 'Win+Shift+0', 'Win+Shift+Left', 'Win+Shift+Right', 'Win+Shift+Up', 'Win+Shift+Down', 'Win+Shift+Space', 'Win+Shift+Return', 'Win+Shift+code:201', 'Win+Ctrl+C', 'Win+Ctrl+D', 'Win+Ctrl+F', 'Win+Ctrl+V', 'Win+Ctrl+1', 'Win+Ctrl+2', 'Win+Ctrl+3', 'Win+Ctrl+4', 'Win+Ctrl+5', 'Win+Ctrl+6', 'Win+Ctrl+7', 'Win+Ctrl+8', 'Win+Ctrl+9', 'Win+Ctrl+0', 'Win+Ctrl+Left', 'Win+Ctrl+Right', 'Win+Ctrl+Space', 'Win+Ctrl+Return', 'Win+Alt+G', 'Win+Alt+K', 'Win+Alt+1', 'Win+Alt+2', 'Win+Alt+3', 'Win+Alt+4', 'Win+Alt+5', 'Win+Alt+6', 'Win+Alt+7', 'Win+Alt+8', 'Win+Alt+9', 'Win+Alt+0', 'Win+Alt+Up', 'Win+Alt+Down')
$note = 'C:\t\win-chords.txt'; $log = 'C:\t\run\hypr\rig\hyprland.log'; Remove-Item $note, $log -ErrorAction SilentlyContinue
$vk['F8'] = 0x77; $vk['Delete'] = 0x2E; $vk['code:201'] = 0x86; $vk['Escape'] = 0x1B; $vk['Home'] = 0x24; $vk['Print'] = 0x2C; $vk['Comma'] = 0xBC; $vk['Slash'] = 0xBF; $vk['Equal'] = 0xBB; $vk['Return'] = 0x0D
$bind = @($chords | Where-Object { $_ -notin 'Win+Left', 'Win+Right' } | ForEach-Object { "note('$_', '$($_ -replace '^Win', 'SUPER')')" })
@"
local function write(name) local f = io.open('C:/t/win-chords.txt', 'a') f:write(name .. '\n') f:close() end
local codes = { ['1'] = 10, ['2'] = 11, ['3'] = 12, ['4'] = 13, ['5'] = 14, ['6'] = 15, ['7'] = 16, ['8'] = 17, ['9'] = 18, ['0'] = 19 }
local function note(name, chord)
  -- The number row by its place, as Omarchy has it.
  chord = chord:gsub('%+(%d)$', function(digit) return '+code:' .. codes[digit] end)
  hl.bind(chord, function() write(name) end)
end
$($bind -join "`n")
note('apps', 'SUPER+ALT+SPACE')
for name, to in pairs({ Left = 'l', Right = 'r' }) do hl.bind('SUPER+' .. name, function() write('Win+' .. name) hl.dispatch(hl.dsp.focus({ direction = to })) end) end
for chord, name in pairs({ ['CTRL+ALT+DELETE'] = 'Ctrl+Alt+Del', ['SUPER+CTRL+ALT+DELETE'] = 'Win+Ctrl+Alt+Del' }) do hl.bind(chord, function() write(name) end) end
"@ | Set-Content C:\t\seam.lua -Encoding ASCII
icacls.exe C:\t /grant '*S-1-5-11:(OI)(CI)M' /T /C /Q | Out-Null
$env:WINMAKASE_PROFILE = '1'
# What the waits are for that no line of a log ends.
$slow = 'Start takes a moment to open, and so does a chord too many'; $hand = 'the pace of a hand on the keys'
function Ended { Until 5 { -not (Get-Process winmakase-hypr -ErrorAction SilentlyContinue) } | Out-Null }
function Noted { @(Get-Content $note -ErrorAction SilentlyContinue) }
function Around { @([Desk]::Visible() | Where-Object { $_.Class -notlike 'noren-*' } | ForEach-Object { "$($_.Handle) $($_.Class)" }) }
# Preserve the original pass condition. If a new handle appears, record what Windows
# says about it before Escape can dismiss it. Do not collect titles or command lines.
function Record-Surfaces([string]$When, $Handles) {
  foreach ($item in $Handles) {
    $h = [long]($item -split ' ', 2)[0]
    try {
      $w = [Desk]::Describe([IntPtr]$h)
      $cloak = [Other]::Cloak($h)
      $owner = (Get-Process -Id $w.Process -ErrorAction SilentlyContinue).ProcessName
      Note "surface $When" "$item owner=$owner rect=$($w.X),$($w.Y),$($w.W),$($w.H) cloak=$cloak front=$($h -eq [long][Desk]::GetForegroundWindow())"
    } catch { Note "surface $When" "$item no longer readable" }
  }
}
$starts = 'StartMenuExperienceHost', 'SearchHost', 'ShellExperienceHost'
function Is-Start { $f = Front; [bool]($f -and (Get-Process -Id $f.Process -ErrorAction SilentlyContinue).ProcessName -in $starts) }
function Text-Of([string]$Title) { [Hyp]::Text((Place $Title).Handle) }
function Tap([string]$Key) { [Hyp]::Key((Code $Key), $true); [Hyp]::Key((Code $Key), $false) }
function Hanging { @('Win', 'Shift', 'Ctrl', 'Alt' | Where-Object { [Hyp]::GetAsyncKeyState((Code $_)) -lt 0 }) -join ' ' }
function Hover([int]$X, [int]$Y) { [Desk]::SetCursorPos($X, $Y) | Out-Null; foreach ($i in 1..6) { [Desk]::mouse_event(1, 3, 3, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 40 } }
function To([string]$Title) { if ($Title -eq 'boss') { foreach ($on in -1, -2) { [Other]::SetWindowPos([IntPtr][long](Place $Title).Handle, [IntPtr]$on, 0, 0, 0, 0, 0x13) | Out-Null } }; Bring $Title }
function Put([string]$Title, [int]$X, [int]$Y) { [Other]::SetWindowPos([IntPtr][long](Place $Title).Handle, [IntPtr]::Zero, $X, $Y, 0, 0, 0x15) | Out-Null }
# The first one after signing in takes no key for a while, on Windows 11 23H2 for more than 15 s (noren-hypr-win-1224-235331).
function Close-Start { if (Is-Start) { if ((Until 60 { [CapsLock]::Escape(); -not (Is-Start) }) -lt 0) { throw 'NOT A RESULT: Start does not close again' } } }
function Ready { $ms = Until 20 { [Desk]::Request($hyprPipe, 'j/monitors') }; if ($ms -lt 0) { throw 'NOT A RESULT: the miniature does not answer' } }
try {
  Make-Demo; foreach ($d in @('one', 'SteelBlue'), @('two', 'DarkOrange')) { Start-Process C:\t\demo.exe -ArgumentList $d; if ((Until 15 { Place $d[0] }) -lt 0) { throw "NOT A RESULT: '$($d[0])' never came" } }; Until 1 { (Foreground) -eq 'two' } | Out-Null; Put 'one' 40 40; Put 'two' 900 300; To 'one'
  # As long as it is down it has to be seen so, or no key that hangs would be.
  [Hyp]::Key((Code 'Win'), $true); $held = Until 2 { (Hanging) -eq 'Win' }; [Hyp]::Key((Code 'Win'), $false); Must 'set-up: a key that is held is seen to be' ($held -ge 0) "after $held ms: $(Hanging)"
  if ((Until 8 { Is-Start }) -lt 0) { throw "NOT A RESULT: Win alone doesn't open Start before anything of ours runs, '$(Say-Front (Front))' is in front" }; Close-Start
  Settled { Start-Process $hypr -ArgumentList (@(Own-Words) + @('--config', 'C:\t\seam.lua')) -WindowStyle Hidden; Ready } 2 'Admit' | Out-Null; Prove-Hypr; To 'one'
  $before = Around; $none = @(); $opened = @(); $all = (Noted).Count
  Record-Surfaces 'before' @($before | Where-Object { $_ -match ' (ApplicationFrameWindow|EdgeUiInputTopWndClass)$' })
  # What Windows opens may be there only when the next one has been pressed.
  foreach ($c in $chords) {
    $had = (Noted).Count; Press $c; $came = Until 3 { (Noted).Count -gt $had }; Pause 50 'what Windows opens takes a moment, and the look after the last one finds what takes longer'; $new = @(Noted | Select-Object -Skip $had)
    if ($came -lt 0 -or $c -notin $new) { $none += $c }
    $more = @(Around | Where-Object { $_ -notin $before }); if ($more -or (Foreground) -notin 'one', 'two') { $opened += "$c ($(Say-Front (Front)); $($more -join ', '))"; Record-Surfaces $c $more; Press 'Esc'; Until 2 { (Foreground) -in 'one', 'two' } | Out-Null; To 'one'; $before = Around }
  }
  Check "each of $($chords.Count) chords that Windows has too does ours" (-not $none) "not: $($none -join ', ')"
  Pause 3000 'what comes twice, or from Windows, may come late'; $new = @(Noted | Select-Object -Skip $all); $twice = @($new | Group-Object | Where-Object { $_.Count -gt 1 } | ForEach-Object { "$($_.Count) times $($_.Name)" }); Check 'and does it once' (-not $twice -and $new.Count -le $chords.Count) "$($new.Count) done; $($twice -join '; ')"
  $late = @(Around | Where-Object { $_ -notin $before }); Check 'and nothing of Windows'' opens' (-not $opened -and -not $late) "$($opened -join '; ') $($late -join ', ')"
  Record-Surfaces 'late' $late
  Check 'no key hangs' (-not (Hanging)) (Hanging)
  # Windows shows its own screen for these two, which keys made up here don't bring, and the hook hears them all the same: Omarchy closed every window behind it. What is bound on them is
  # never done. Chords are done in their order, so once the one pressed behind them is there, they are through.
  To 'one'; $had = (Noted).Count; foreach ($c in 'Ctrl+Alt+Delete', 'Win+Ctrl+Alt+Delete', 'Win+V') { Press $c }; $ms = Until 5 { 'Win+V' -in @(Noted | Select-Object -Skip $had) }; $new = @(Noted | Select-Object -Skip $had)
  Check 'Ctrl+Alt+Del, with Win held too, does nothing of ours' ($ms -ge 0 -and $new.Count -eq 1) "done: $($new -join ', '), after $ms ms"
  To 'one'; $had = (Noted).Count; [Hyp]::Key((Code 'Win'), $true); Pause 700 'it is held longer than anybody taps it'; foreach ($i in 1..4) { foreach ($k in '1', 'V', 'Tab') { Tap $k; Pause 80 $hand } }; [Hyp]::Key((Code 'Win'), $false); Pause 1000 $slow
  Check 'Win held through twelve chords: twelve, and no Start after it' (((Noted).Count - $had) -eq 12 -and -not (Is-Start)) "$((Noted).Count - $had), in front: $(Say-Front (Front))"
  Close-Start; To 'one'
  # The second Win goes down while the first chord's focus is on its way, and goes straight to Windows. The arrow behind it waits.
  $had = (Noted).Count; foreach ($i in 1..10) { foreach ($k in 'Right', 'Left') { [Hyp]::Key((Code 'Win'), $true); Tap $k; [Hyp]::Key((Code 'Win'), $false) }; Pause 150 $hand }; Pause 1000 $slow
  Check 'twenty chords as fast as they go, Win let go each time: all come, and no Start' (((Noted).Count - $had) -eq 20 -and -not (Is-Start)) "$((Noted).Count - $had), in front: $(Say-Front (Front))"; Close-Start
  # Letters go to whoever is in front, so to either of the two.
  $wrong = @(); $first = "$(Text-Of 'one')".Length, "$(Text-Of 'two')".Length; foreach ($i in 1..5) { To 'one'; $a = Text-Of 'one'; $b = Text-Of 'two'; [Hyp]::Key((Code 'Win'), $true); Tap 'Right'; [Hyp]::Key((Code 'Win'), $false); foreach ($k in 'a', 'b', 'c') { Tap $k }; Pause 400 'a letter that is there twice may come late'; $x = Text-Of 'one'; $y = Text-Of 'two'; if ($x.Substring([math]::Min($a.Length, $x.Length)) + $y.Substring([math]::Min($b.Length, $y.Length)) -cne 'abc') { $wrong += "$($i): '$a' to '$x', '$b' to '$y'" } }
  Check 'what is typed right behind a chord is there once and in order, in one of the two windows, five times' (-not $wrong) "$("$(Text-Of 'one')".Length - $first[0]) letters in one and $("$(Text-Of 'two')".Length - $first[1]) in two, of 15; $($wrong -join '; ')"
  To 'one'; $had = (Noted).Count; Press 'Win+R'; $box = Until 8 { $f = Front; $f -and $f.Class -eq '#32770' }; Check 'Win+R, which Omarchy has nothing on, is Windows'' Run box' ($box -ge 0 -and (Noted).Count -eq $had) "after $box ms, in front: $(Say-Front (Front))"; Press 'Esc'; Until 3 { $f = Front; -not $f -or $f.Class -ne '#32770' } | Out-Null
  # Win by itself. It is held for a second as well, and that is the same.
  $wrong = @(); foreach ($long in 0, 1000) { To 'one'; $had = (Noted).Count; [Hyp]::Key((Code 'Win'), $true); Start-Sleep -Milliseconds $long; [Hyp]::Key((Code 'Win'), $false); $ms = Until 3 { (Noted).Count -gt $had }; Pause 1000 $slow; $new = @(Noted | Select-Object -Skip $had); if ("$new" -ne 'apps' -or (Is-Start)) { $wrong += "held $long ms: did '$new' after $ms ms, in front: $(Say-Front (Front))" }; Close-Start }
  Check 'Win alone opens the apps, once, and not Start' (-not $wrong) ($wrong -join '; ')
  To 'one'; $had = (Noted).Count; $p = Place 'one'; Hover ($p.X + $p.W / 2) ($p.Y + $p.H / 2); [Hyp]::Key((Code 'Win'), $true); foreach ($f in 8, 16) { [Desk]::mouse_event($f, 0, 0, 0, [UIntPtr]::Zero); Pause 80 $hand }; [Hyp]::Key((Code 'Win'), $false); Pause 1000 $slow
  Check 'and nothing after a click with it held' ((Noted).Count -eq $had -and -not (Is-Start)) "$((Noted).Count - $had) done, in front: $(Say-Front (Front))"; Close-Start
  Press 'Ctrl+Esc'; $ms = Until 8 { Is-Start }; Check 'Ctrl+Esc opens Start' ($ms -ge 0) "after $ms ms"; Close-Start; To 'one'
  # A window that fills its monitor from its first moment is a game to Noren. A chord works there as anywhere.
  Settled { $script:game = Open-App 'plays' "bare active at=0,0,$(Width),$(Height)" } 1 'Admit' | Out-Null; Bring-Up 'noren-try plays'; $had = (Noted).Count; Press 'Win'; Pause 1000 $slow; $none = (Noted).Count - $had; $front = Foreground; Press 'Win+V'; $ms = Until 3 { (Noted).Count -gt $had }
  Check 'in a game Win alone does nothing, and a chord still works' ($front -eq 'noren-try plays' -and $none -eq 0 -and $ms -ge 0) "$none done, in front: '$front'; the chord after $ms ms"
  Stop-Process -Id $game.Process.Id -Force; Until 5 { -not (Place 'noren-try plays') } | Out-Null; Close-Start; To 'one'
  # Another desktop comes up with Win held. In the first case it is let go there, in the second nobody ever sees that.
  foreach ($case in @('is let go on another desktop', (Code 'Win')), @('is let go and nobody sees it', 0)) {
    To 'one'; Once { [Hyp]::Key((Code 'Win'), $true); Tap 'V' } ' chord name=SUPER+V ' 3 | Out-Null; $went = [Other]::Visit($case[1], 500); if ($went) { throw "NOT A RESULT: $went" }; Pause 500 'the stand-in writes nothing of having heard that the other desktop has gone'; $held = Hanging; $had = (Noted).Count; $was = Text-Of 'one'
    foreach ($k in 'v', 'w', 'x') { Tap $k; Pause 100 $hand }; Pause 500 $slow; $none = (Noted).Count - $had; [Hyp]::Key((Code 'Win'), $false); Pause 300 $slow; Close-Start; To 'one'; Press 'Win+V'; $ok = Until 3 { (Noted).Count -gt $had }
    Check "Win $($case[0]): coming back, three letters are no chords, and the next chord works" ($none -eq 0 -and $ok -ge 0) "$none chords; for Windows down after it: '$held'; the window had '$was' and has '$(Text-Of 'one')'"
  }
  # The hook misses a chord, which is Windows' then. The next one is ours again. Windows opens nothing here for any of the three. For Win+C it opened Settings, on top of ours.
  $odd = @(); $id = (Get-Process winmakase-hypr).Id; foreach ($c in 'Win+J', 'Win+Shift+9', 'Win+Ctrl+C') { To 'one'; if (-not [Stop1]::Hold($id)) { throw 'NOT A RESULT: the miniature could not be stopped' }; Press $c; Pause 200 'the chord has to come and go while the stand-in has no time'; [Stop1]::Go(); Pause 1000 $slow; Close-Start; if ((Foreground) -notin 'one', 'two') { Press 'Esc'; To 'one' }; $had = (Noted).Count; Press 'Win+V'; if ((Until 3 { (Noted).Count -gt $had }) -lt 0) { $odd += $c } }
  Check 'three chords while the miniature had no time: after each the next one works' (-not $odd) "not after: $($odd -join ', ')"
  Get-Process winmakase-hypr -ErrorAction SilentlyContinue | Stop-Process -Force; Ended; Copy-Item $log "$Out\seam-win.log" -ErrorAction SilentlyContinue; Close-Demos; Until 5 { -not (Place 'one') -and -not (Place 'two') } | Out-Null
  # With the rights programs have on a real desk, and an administrator's window in front.
  Start-Process C:\t\demo.exe -ArgumentList 'boss', 'Crimson'; [Low]::Run('C:\t\demo.exe mine SeaGreen') | Out-Null; foreach ($t in 'boss', 'mine') { if ((Until 15 { Place $t }) -lt 0) { throw "NOT A RESULT: '$t' never came" } }; Until 1 { (Foreground) -eq 'mine' } | Out-Null; Put 'mine' 40 40; Put 'boss' 900 300
  Settled { [Low]::Run("$hypr $(Own-Words) --config C:\t\seam.lua"); Ready } 1 'Admit' | Out-Null; To 'mine'; $had = (Noted).Count; Press 'Win+V'; if ((Until 5 { (Noted).Count -gt $had }) -lt 0) { throw 'NOT A RESULT: with ordinary rights no chord comes at all' }
  To 'boss'; $had = (Noted).Count; Press 'Win+F8'; [Hyp]::Key((Code 'Win'), $true); Tap 'F8'; [Hyp]::Key((Code 'Win'), $false); To 'mine'; $was = Text-Of 'mine'; foreach ($k in 'v', 'w') { Tap $k }; Pause 1000 $slow; $none = (Noted).Count - $had; Close-Start; To 'mine'; Press 'Win+V'; $ok = Until 3 { (Noted).Count -gt $had }
  Check 'Win went down and up in an administrator''s window: back in an ordinary one two letters are no chords, and the next chord works' ($none -eq 0 -and $ok -ge 0) "$none chords, '$was' to '$(Text-Of 'mine')'"
  To 'boss'; $had = (Noted).Count; Press 'Win'; $ms = Until 8 { Is-Start }; Check 'over an administrator''s window Win alone is Windows'', and Start opens' ($ms -ge 0 -and (Noted).Count -eq $had) "after $ms ms, $((Noted).Count - $had) done"; Close-Start
  # We never saw this Win go down, so the first chord is Windows' own, its clipboard history here.
  To 'boss'; [Hyp]::Key((Code 'Win'), $true); Tap 'F8'; To 'mine'; $was = Text-Of 'mine'; Tap 'V'; Pause 1000 'this chord is Windows'' own, and what it opens takes a moment'; [Hyp]::Key((Code 'Win'), $false); Pause 1000 $slow; Press 'Esc'; Close-Start; To 'mine'; $had = (Noted).Count; Press 'Win+V'; $ok = Until 3 { (Noted).Count -gt $had }; Pause 500 $slow; $n = (Noted).Count - $had
  Check 'Win held since then: let go and pressed again, V is a chord, once' ($n -eq 1 -and (Text-Of 'mine') -ceq $was) "$n chords after $ok ms, '$was' to '$(Text-Of 'mine')'"; Close-Start; Check 'and no key hangs' (-not (Hanging)) (Hanging)
} finally { [Stop1]::Go(); Get-Process winmakase-hypr -ErrorAction SilentlyContinue | Stop-Process -Force; foreach ($k in 'Win', 'Shift', 'Ctrl', 'Alt') { [Hyp]::Key((Code $k), $false) }; Ended; Copy-Item $note, $log, C:\t\seam.lua $Out -ErrorAction SilentlyContinue; Close-Demos; Stop-Ours }
