# The keeper starts an Explorer where none is left, also while a folder is open: a folder that a program opened is in an Explorer of its own, which never has the taskbar.
# Red means: whoever has a folder open when Explorer goes for good has no taskbar and no desktop (every kit up to ad0af39), or our bar has no room beside the new one, or a window of the user's is somewhere else after it.
# Not in the gate, as nobody has said yet that it should be.
# Must have run: winmakase-session, winmakase-hypr, quickshell
. C:\kit\rig\session-tools.ps1
. C:\t\install\session.ps1
Add-Type -Namespace Win -Name Post -MemberDefinition '[DllImport("user32")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);'
function Folders { $h = [IntPtr]::Zero; $n = 0; while (($h = [W.Text]::FindWindowExW([IntPtr]::Zero, $h, 'CabinetWClass', [NullString]::Value)) -ne [IntPtr]::Zero) { $n++ }; $n }
function A-Folder { if (-not (Folders)) { Start-Process explorer.exe 'C:\Windows\Media' }; $ms = Until 20 { (Folders) -eq 1 }; $of = @((Explorers).Id); Must 'set-up: a folder is open, in an Explorer without the taskbar' ($ms -ge 0 -and $of.Count -ge 2) "$(Folders) folder windows; Explorers $($of -join ', '), the taskbar's $(Taskbar-Of)" }
function Check-Bar([string]$When) { $ms = Until 30 { (Strip) -gt 0 -and -not (Taskbar-Seen) }; Check "our bar has its room $When, and Windows' taskbar is away" ($ms -ge 0) "$ms ms; $(Strip) px; the taskbar is seen: $(Taskbar-Seen)" }
try {
  Lay-Out; Open-Mine; Start-It 'to have Explorer go'; $at = Spread; $keeper = (Rec).keeper.id; $shell = Shell-Id; A-Folder

  # Red here: whoever has a folder open when Explorer goes for good has no taskbar and no desktop, and Winmakase doesn't see it. By the word of its own menu it goes without an error, and Windows leaves it at that.
  A-Folder; $was = Taskbar-Of; $from = @(Get-Content $log).Count; if ($was) { [Win.Post]::PostMessageW((Tray), 0x5B4, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null }; $gone = Until 15 { (Taskbar-Of) -ne $was }; $ms = Until 30 { Taskbar-Of }; $now = Taskbar-Of
  Check 'the keeper starts an Explorer that has gone, also while a folder is open' ($was -and $gone -ge 0 -and $ms -ge 0 -and $now -ne $was) "$was was gone after $gone ms, $now came $ms ms later; $(@(Get-Content $log | Select-Object -Skip $from) -match 'Explorer' -join ' / ')"
  Check-Bar 'beside the one that the keeper started'
  Check 'nothing of ours had to start again' ((Rec).keeper.id -eq $keeper -and (Shell-Id) -eq $shell -and (Phase) -eq 'running') "keeper $keeper, $((Rec).keeper.id); shell $shell, $(Shell-Id); $(Phase)"
  Check-Kept $at 'after a new Explorer'; End-It 'after a new Explorer'
} finally { Clean-Up }
