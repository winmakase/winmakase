# A program of ours goes while the session runs, as when a virus scanner takes it: the program is ended and its file is away. Windows' own scanner did that to one of our commands on a real PC
# on 2026-12-25. Whichever it is, somebody has to be told which file is gone and where to look, and what still can has to go on. No scanner takes anything here: the scenario moves the files.
# Red means: when a virus scanner takes a program of ours, somebody has a dead menu, or no taskbar and no bar, and nothing says why.
# Must have run: winmakase-session, winmakase-hypr, quickshell
. C:\kit\rig\session-tools.ps1
. C:\t\install\session.ps1
$hers = 'Most likely a virus scanner removed (it|them): look in Windows Security, under Protection history'
# On the same drive a file can be moved while its program runs.
function Take([string]$File, [int[]]$End) { $script:taken = $File; [IO.Directory]::CreateDirectory('C:\taken') | Out-Null; if ($End) { [Outside]::EndAll($End) }; [IO.File]::Move("$app\$File", 'C:\taken\it.exe') }
function Give-Back { if (Test-Path C:\taken\it.exe) { [IO.File]::Move('C:\taken\it.exe', "$app\$taken") } }
# A message that names it. When the program and its file go one after the other there may be one about the file first.
function Said-Gone([string]$When, [string]$Also) {
  $name = [regex]::Escape($taken); $ms = Until 40 { (Message) -ne [IntPtr]::Zero -and (Message-Text) -match $name -and (Message-Text) -match $Also }; $text = Message-Text; Shot "taken-$([IO.Path]::GetFileNameWithoutExtension($taken))"
  Check "a message says what is gone and where to look, $When" ($ms -ge 0 -and $text -match "$name is gone from Winmakase's folder" -and $text -match $hers -and $text -match $Also) "after $ms ms: $text"
}
# A click on its button, in its two halves: the button does its work when it is let go, and by then the message can't be asked. A click doesn't bring the message to the front, so what somebody types
# goes on to where it went.
function Close-By-Hand {
  $b = [Desk]::Describe((Part ([IntPtr]::Zero) 'Button')); $x = $b.X + [int]($b.W / 2); $y = $b.Y + [int]($b.H / 2)
  # Omarchy's own start picture lies over everything for the first seconds of a session (session-taken-1226-024252), and a menu that was looked at just before this for a moment.
  $null = Until 20 { $script:was = Front; $was -and $mine -contains $was.Handle -and [Desk]::At($x, $y).Handle -eq (Message).ToInt64() }; $theirs = $was -and $mine -contains $was.Handle; Add-Type -AssemblyName System.Windows.Forms
  Check 'set-up: the message''s button can be clicked' ([Desk]::At($x, $y).Handle -eq (Message).ToInt64()) "at the button $(Say-Front ([Desk]::At($x, $y)))"
  # Red here: our message comes up while somebody types, the window manager gives it the keyboard, and the next Space or Enter closes it unread.
  Require-Timing hypr "$data\home\.local\state"
  $gave = @(Get-ChildItem "$data\home\.local\state\winmakase\logs\hypr-*.log" -ErrorAction SilentlyContinue | Get-Content | Where-Object { $_ -match ' noren-(focus|open|new|asked|given)' } | Select-Object -Last 12)
  Check 'the message does not have the keyboard, which stays with somebody''s program' $theirs "front $(Say-Front $was), pointer $([Windows.Forms.Cursor]::Position); Noren: $($gave -join ' / ')"
  [Desk]::SetCursorPos($x, $y) | Out-Null; Pause 400 'a hand rests before it clicks'; $rests = Front; [Desk]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Pause 300 'a finger is on the button this long'; $down = Front; $there = (Message) -ne [IntPtr]::Zero
  [Desk]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); $ms = Until 5 { (Message) -eq [IntPtr]::Zero }; Pause 300 'what Windows gives the front to it has by then'; $after = Front
  if (-not $theirs) { Note 'who is in front after a click on the message' "not judged, as nobody's program was there before: with the pointer on it $(Say-Front $rests), after it $(Say-Front $after)" }
  else { Check 'a click on the message''s button leaves in front the program that was there' ($there -and @($rests, $down, $after | Where-Object { $_ -and $_.Handle -eq $was.Handle }).Count -eq 3) "before $(Say-Front $was), with the pointer on it $(Say-Front $rests), held down $(Say-Front $down), after it $(Say-Front $after)" }
  Check 'and closes it' ($there -and $ms -ge 0) "$ms ms"
}
try {
  Lay-Out; Say-To 'taskbar hide' | Out-Null; Open-Mine

  # One of the names of the program for Omarchy's commands. The session goes on, and no menu would say why it does nothing.
  Start-It 'to lose a command'; Check-Up 'before that'; Close-Message; Take 'cmds\omarchy-menu.exe'; Said-Gone 'when a command goes' 'something in it won''t work'; Check-Up 'without that command'; Close-By-Hand; Close-Message; Give-Back

  # The bar's own. It can't come back, so the taskbar does, and the plugins that somebody has added are not blamed.
  Take 'qs\bin\quickshell.exe' (Shell-Id); Said-Gone 'when the bar''s program goes' 'Your windows and shortcuts still work'; $ms = Until 20 { Taskbar-Seen }
  Check 'the Windows taskbar is there again, and the window manager goes on' ($ms -ge 0 -and (Named (Ours) 'winmakase-hypr') -and (Phase) -eq 'running') "$ms ms, $(Phase)"; Check 'nobody blames the plugins' (@(Logged $blamesPlugins).Count -eq 0) (@(Logged $blamesPlugins) -join ' | '); End-It 'without the bar''s program'
  $r = Say-To 'start'; Check 'a start without it says so too, and puts everything back' ($r.code -ne 0 -and $r.said -match 'quickshell\.exe is gone' -and $r.said -match $hers) "exit $($r.code)"; Check-Back 'after that start' -Told; Give-Back

  Start-It 'to lose the window manager'; Close-Message; Hide-One | Out-Null; Take 'hypr\winmakase-hypr.exe' (Named (Ours) 'winmakase-hypr').Id; Said-Gone 'when the window manager''s program goes' 'ended unexpectedly'
  # Only that program can take back what it did to other programs' windows, so for those somebody is told that not everything is as it was.
  Come-Back 'without the window manager''s program' -Told; $left = @((Rec).trouble | Where-Object { $_ }); Check 'and says what may be left' ($left.Count -eq 1 -and $left[0] -match 'see-through, or have our line around them') ($left -join ' | '); Give-Back

  # The one that would put everything back. Another of ours has to do it, and the taskbar is hidden.
  Start-It 'to lose the keeper'; Close-Message; Check-Hidden 'before that'; Hide-One | Out-Null; Take 'winmakase-session.exe' (Rec).keeper.id; Said-Gone 'when the keeper''s program goes' 'so Winmakase was stopped'; Come-Back 'without the keeper''s program'; Check 'the Windows taskbar can be seen' (Taskbar-Seen) ''; Give-Back
  Start-It 'with all of them back'; Pause 1500 'a message that nobody asked for would be there by then'; $text = "$(if ((Message) -ne [IntPtr]::Zero) { Message-Text })"; Check 'and nothing is said to be gone' ($text -notmatch 'is gone from') "$text"; End-It 'at the end'
} finally { Give-Back; Clean-Up }
