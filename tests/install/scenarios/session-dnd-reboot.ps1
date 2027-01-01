# Red means: after a crash and restart, stopping Winmakase leaves Windows silent.
# Must have run: winmakase-session, winmakase-hypr, quickshell
# Takes long: Windows restarts with autostart on.
# Wants a new Windows: sign-in settings matter.
. C:\t\install\dnd-reboot.ps1 -Autostart
if ($Part -eq 1) { Restart-Windows $keep }
