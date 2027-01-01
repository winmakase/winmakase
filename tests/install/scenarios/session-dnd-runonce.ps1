# Red means: after a crash and restart, Windows stays silent with no Winmakase running.
# Must have run: winmakase-session, winmakase-hypr, quickshell
# Takes long: Windows restarts with autostart off.
# Wants a new Windows: sign-in settings matter.
. C:\t\install\dnd-reboot.ps1
if ($Part -eq 1) { Restart-Windows $keep }
