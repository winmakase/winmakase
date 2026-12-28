# Whoever gives the taskbar back asks Explorer, and our shell stands in between. When Explorer gives no answer, nobody may take that for a yes, and nobody may forget how the user had the taskbar.
# Red means: the taskbar goes on hiding by itself after Winmakase has stopped, our log says that it is as it was, and the next start takes that for the user's own setting, for good.
# Seen on three real monitors on 27 December 2026, 08:36: a stop two seconds after a KVM switch. Here a program of the test stands before the taskbar and gives no answer, as nobody may hold Windows' own Explorer. port-silent is about what our shell says then.
# Must have run: winmakase-session, winmakase-hypr, quickshell
. C:\kit\rig\session-tools.ps1
. C:\t\install\session.ps1
$dir = 'C:\front'; New-Item -ItemType Directory -Force $dir | Out-Null
& C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe /nologo /target:winexe /out:$dir\front.exe C:\t\install\Front.cs | Out-Host; Must 'set-up: the program that stands before the taskbar is built' ($LASTEXITCODE -eq 0) "exit $LASTEXITCODE"
Add-Type -Namespace Bar -Name Win -MemberDefinition '[StructLayout(LayoutKind.Sequential)] public struct D { public int size; public IntPtr h; public uint msg, edge; public int l, t, r, b; public IntPtr p; } [DllImport("shell32")] static extern UIntPtr SHAppBarMessage(uint m, ref D d); public static void Set(int s) { var d = new D(); d.size = Marshal.SizeOf(d); d.p = (IntPtr)s; SHAppBarMessage(10, ref d); }'
function Says([string]$What) { [IO.File]::WriteAllText("$dir\say.txt", $What) }
function Stand-Before([string]$Says) { Remove-Item $dir\ready.txt, $dir\asked.txt -ErrorAction SilentlyContinue; Says $Says; $script:front = Start-Process $dir\front.exe -PassThru; Must 'set-up: it stands before the taskbar' ((Until 10 { Test-Path $dir\ready.txt }) -ge 0) $Says }
function Asked { @(Get-Content $dir\asked.txt -ErrorAction SilentlyContinue) }
function Step-Aside { if ($front -and -not $front.HasExited) { $front.Kill(); $front.WaitForExit(5000) | Out-Null } }
# 0 is a taskbar that is always there, and nothing is nothing written down.
function Written { $r = Rec; if ($null -eq $r.taskbar) { 'nothing' } else { "$($r.taskbar)" } }
function Repair { (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\RunOnce' -ErrorAction SilentlyContinue).WinmakaseTaskbar }
function Word { [bool](Repair) }
function Taskbar-Displays {
  $advanced = Get-Item 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced' -ErrorAction Stop
  if ($advanced.GetValueNames() -notcontains 'MMTaskbarEnabled') { return 'Absent' }
  "$($advanced.GetValueKind('MMTaskbarEnabled')) $($advanced.GetValue('MMTaskbarEnabled'))"
}
# For a build that is red, so that the next case has a desktop.
function Put-Right { Step-Aside; if ([Outside]::Taskbar() -ne $bar) { [Bar.Win]::Set([int]$bar) } }
try {
  Lay-Out; Open-Mine; Must 'set-up: the taskbar is always there before us' ($bar -eq 0) "$bar"

  Case 'no answer at all, and then one that does not do it' {
    $before = Taskbar-Displays
    Start-It 'to end everything'; Must 'set-up: the user has it always there, and that is written down' ((Written) -eq '0') (Written); Kill-Ours
    Stand-Before 'silent'; $r = Say-To 'stop'; Must 'set-up: the second stop asked it' ((Asked) -contains '4 silent') "$((Asked).Count) times"
    # Red here: a stop says that the taskbar is back, and forgets that it isn't.
    Check 'a stop that heard nothing from Explorer says so, and keeps what is written down' ($r.code -ne 0 -and (Written) -eq '0' -and (Word)) "exit $($r.code) after $($r.seconds) s; written down: $(Written); a word for the next sign-in: $(Word); $("$($r.said)" -replace '\s+', ' ')"
    # Red here: the next start takes our own setting for the user's. After that no stop brings the taskbar back.
    $repairBefore = Repair
    Says 'deaf'; $r = Say-To 'start'; Step-Aside
    Must 'set-up: the start asked it' ((Asked) -contains '4 deaf') ((Asked | Select-Object -Last 6) -join ', ')
    Check 'start refuses to overwrite a pending restore and tells the user to stop first' ($r.code -eq 1 -and (Phase) -eq 'stopped' -and $r.said -match 'the last session could not restore the Windows taskbar settings\. Run winmakase stop before starting again' -and -not @(Ours).Count) "exit $($r.code), $(Phase), $(Main-Ids), $($r.said.Trim().Split([char]10)[-1])"
    $saved = (Rec).taskbar_displays
    if ($null -ne $saved.Dword) { $saved = "DWord $($saved.Dword)" }
    Check 'both original settings and the sign-in repair survive the refusal' ((Written) -eq '0' -and $saved -eq $before -and (Word) -and (Repair) -eq $repairBefore) "taskbar $(Written), displays $saved, originally $before, repair $(Word)"
    End-It 'once Explorer answers again'
    Check 'that stop restores all displays and clears the repair' ((Taskbar-Displays) -eq $before -and (Written) -eq 'nothing' -and $null -eq (Rec).taskbar_displays -and -not (Word)) "displays $(Taskbar-Displays), originally $before, written $(Written), repair $(Word)"
    Start-It 'after the requested stop'
    Check "a start takes what is written down for the user's own setting, and not what our last session left" ((Written) -eq '0') "written down: $(Written), Explorer has $([Outside]::Taskbar())"
    End-It 'after all that'
    Check 'all displays are restored after the new session too' ((Taskbar-Displays) -eq $before -and -not (Word)) "displays $(Taskbar-Displays), originally $before, repair $(Word)"
    Put-Right
  }

  # Red here: the first word was lost on its way, and nobody asked again. Our shell stands before the taskbar too, and either may be the first. So it is tried until the test's program was the one that was asked.
  Case 'no answer once, at a stop' {
    foreach ($n in 1..5) {
      Start-It "to stop it while Explorer gives no answer, $n"; Must 'set-up: the taskbar hides by itself while we run' ([Outside]::Taskbar() -eq 1 -and (Written) -eq '0') "$([Outside]::Taskbar()), written down: $(Written)"
      Stand-Before 'silent once'; $r = Say-To 'stop'; if ((Asked) -contains '4 silent once') { break }; Put-Right
    }
    Must 'set-up: the stop asked it, and it gave no answer' ((Asked) -contains '4 silent once' -and $front.HasExited) "at stop $($n): $((Asked) -join ', ')"
    $now = [Outside]::Taskbar(); Check 'the taskbar is as it was after a stop whose first question had no answer' ($now -eq $bar) "$now, before $bar; exit $($r.code) after $($r.seconds) s; $(@(Logged 'taskbar (is as it was|has to wait|may not be|had changed)' | Select-Object -Last 3) -join ' | ')"
    Check 'and nothing is left to be done' ((Written) -eq 'nothing' -and -not (Word)) "written down: $(Written); a word for the next sign-in: $(Word)"; Put-Right
  }
} finally { Step-Aside; Clean-Up }
