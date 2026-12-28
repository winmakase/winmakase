# The ways out: Ctrl+Alt+Shift+Backspace, which Windows itself hands to the keeper, and "Stop Winmakase" in the Start menu. One of them has to work whatever else doesn't, and nobody may be told
# of one that doesn't. Three cases, each from a plain desktop. As a person's own session, whose programs have fewer rights than one window: in a Sandbox every program is an administrator's.
# Takes long: a real sign-in, and 30 s in which a bar that hangs is waited for
# Must have run: winmakase-session, winmakase-hypr, quickshell
. C:\kit\rig\session-tools.ps1
. C:\t\install\session.ps1
if (-not $isPerson) { throw 'NOT A RESULT: here every program has an administrator''s rights. It wants -Person -Place vm' }
Add-Type -Namespace W -Name Hot -MemberDefinition '[DllImport("user32")] public static extern bool RegisterHotKey(IntPtr h, int id, uint mod, uint vk); [DllImport("user32")] public static extern bool UnregisterHotKey(IntPtr h, int id);'
function From-Start-Menu([string]$When) { Invoke-Item "$links\Stop Winmakase.lnk"; Come-Back $When }
# A click on its title, as soon as that can be clicked: at first Omarchy's picture lies over everything, until the bar is drawn.
function Put-Front([long]$Window) { $at = [Desk]::Describe([IntPtr]$Window); $x = $at.X + 120; $y = $at.Y + 12; $ms = Until 15 { [Desk]::At($x, $y).Handle -eq $Window }; if ($ms -ge 0) { Click $x $y }; (Until 5 { [Desk]::GetForegroundWindow().ToInt64() -eq $Window }) -ge 0 }
try {
  Lay-Out; Open-Mine; $r = Say-To 'setup'; Check 'setup' ($r.code -eq 0) "exit $($r.code)"

  # Red here: with an administrator's window in front there is no way back to plain Windows. Windows shows our key handling nothing that is typed there.
  Case 'an administrator''s window in front' {
    Start-It 'with an administrator''s window'; $strong = Start-Process charmap.exe -Verb RunAs -PassThru; Until 15 { $strong.Refresh(); $strong.MainWindowHandle -ne 0 } | Out-Null; $his = [long]$strong.MainWindowHandle; [Person]::SetWindowPos([IntPtr]$his, [IntPtr]::Zero, (Width) - 600, 500, 0, 0, 0x15) | Out-Null
    $a = Reach $his; $b = Reach $mine[0]; Check 'set-up: Windows keeps our programs away from that window' ($a -eq 5 -and $b -eq 0) "asked to move it: error $a, and an ordinary one: error $b"
    Hide-One | Out-Null; $ok = Put-Front $his; Check 'set-up: that window is in front' $ok (Say-Front (Front)); Chord 0xA2, 0xA4, 0xA0, 0x08; $ms = Until 30 { (Phase) -eq 'stopped' }
    Check 'with an administrator''s window in front, Ctrl+Alt+Shift+Backspace still gives plain Windows back' ($ms -ge 0 -and (Rec).why -match 'was pressed') "$ms ms, why: $((Rec).why)"; Check 'and that window is left alone' (-not $strong.HasExited) ''; if ($ms -ge 0) { Come-Back 'after the key' }; if (-not $strong.HasExited) { $strong.Kill() }
  }
  # Red here: with another program that has the key, somebody is told to press it and nothing happens, with the taskbar gone as well.
  Case 'another program has the key' {
    $ok = [W.Hot]::RegisterHotKey([IntPtr]::Zero, 77, 0x4007, 8); Check 'set-up: another program has the key' $ok ''
    try {
      $r = Say-To 'start'; $how = "$($r.said -split [char]10 | Where-Object { $_ -match 'To stop' })".Trim(); Check 'with the key taken it starts, leaves the taskbar, and names only the ways that work' ($r.code -eq 0 -and $r.said -match 'Another program has Ctrl\+Alt\+Shift\+Backspace' -and [Outside]::Taskbar() -eq $bar -and (Taskbar-Seen) -and $how -match 'Stop Winmakase in the Start menu' -and $how -match 'winmakase stop in a terminal' -and $how -notmatch 'Backspace') "exit $($r.code), taskbar $([Outside]::Taskbar()), before $($bar); $how"
      Check-Up 'without the key'; From-Start-Menu 'from the Start menu, with the key taken'
    } finally { [W.Hot]::UnregisterHotKey([IntPtr]::Zero, 77) | Out-Null }
  }
  # Red here: a bar that hangs stays there, with nothing else on the screen to click, and the taskbar gone.
  Case 'the bar hangs' {
    Start-It 'to have the bar hang'; $id = Shell-Id; $did = [Outside]::Hang($id); Check 'set-up: the bar hangs' ($did -eq 0) "status $did"; $ms = Until 70 { (Logged 'have not answered for 30 s') -and (Shell-Id) -and (Shell-Id) -ne $id -and (Logged 'bar and menu are back') }
    Check 'a bar and menu that hang are started again after half a minute' ($ms -gt 20000) "back after $ms ms"; Check-Up 'after the bar hung'; From-Start-Menu 'after the bar hung'
  }
} finally { Keep-Logs; $r = Say-To 'remove'; Note 'remove at the end' "exit $($r.code)"; Clean-Up }
