# For a check that starts our window manager's program on this PC, with pretend windows or not. Ask it before anything is started:
#   if (& "$PSScriptRoot/../keeper-here.ps1" $Keeper) { exit 2 }
# A keeper takes every program of that name for a second window manager and stops the session somebody works in, and it is right to. On
# 26 December at 22:09 a recording that was played for half a minute ended the session on a daily PC that way.
# 2 is no result: neither the pass (0) nor the difference (1) of the check that asked. tests/keeper-here-test.ps1 tries it.
param([string]$Keeper)
$here = [bool](Get-Process -Name $Keeper -ErrorAction Ignore)
if ($here) { [Console]::Error.WriteLine("Not started: Winmakase runs on this PC ($Keeper), and its keeper would stop the session for the window manager that this check starts. No lane has this check yet, so run it on a PC where Winmakase doesn't run.") }
$here
