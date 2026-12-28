# A game fills a monitor and our session starts beside it: with that monitor alone, and with one on each side of it. On lane1, 25 December, 12:30:57, be839eb: League lost the front three times and
# went small, our bar stood over it for 19 s, and Alt+Tab did nothing.
# Red means: the game lost the front, went small or was moved because we came or went, something of ours was on its monitor, Alt+Tab from it doesn't come back to it, a window that lay under it was on another monitor afterwards, or a key stayed down.
# Windows' taskbar stays where it is, as in the try for his game. With it hidden: port-game-hide.
# Not in the gate, as the shell of kit eight has no rule for a game yet: that is the keeper's and Noren's to give.
. C:\t\port\game.ps1
try { Lay-Game leave; One-Monitor; Three-Monitors } finally { End-Game }
