# What comes beside a window that fills the monitor, and what becomes of that window.
# record.sh reads this; $a and $b are the two windows' addresses, side by side on
# workspace 1. The window fills it four ways: by Super+F, by Super+Alt+F, by its own
# wish as a browser does for F11, and as a game does, which is born that way. A notice
# is a surface that wants no keyboard, a menu one that has all of it.

mouse_on 960 540
on_b() { ask "dispatch hl.dsp.focus({ window = \"address:$b\" })"; mouse to 717 283; mouse by 1 0; }
all() { ask j/workspaces; ask j/clients; look; }

starts() { # the way
  why "$2"
  on_b
  case $1 in
    key) key "SUPER + F" 64 33 ;;
    wide) key "SUPER + ALT + F" 72 33 ;;
    itself) fills chrome full ;;
    game) open second --full game "?" ;;
  esac
  look
}
ends() { # to what was there before, whatever has become of it
  case $1 in
    game) shut second ;;
    itself) fills chrome small ;;
  esac
  ask "dispatch hl.dsp.window.fullscreen_state({ internal = 0, client = 0, window = \"address:$b\" })"
  look
}

begin covers.txt "Two windows side by side on workspace 1: Alacritty, then chrome, which has the focus."
ask j/monitors
all

for way in key wide itself game; do
  case $way in
    key) says="Super+F on chrome" ;;
    wide) says="Super+Alt+F on chrome" ;;
    itself) says="chrome fills the monitor by itself" ;;
    game) says="A window that is born filling the monitor" ;;
  esac
  starts $way "$says."
  ask j/monitors
  all
  why "A notice comes and goes."
  open notice --surface notice none corner
  look
  shut notice
  look
  why "A menu opens and closes."
  open menu --surface menu exclusive whole
  look
  shut menu
  all
  why "To the empty workspace 2 and back."
  key "SUPER + code:11" 64 3
  look
  key "SUPER + code:10" 64 2
  all
  why "It is small again."
  ends $way
  all

  starts $way "$says. A new window opens, and closes."
  open third new "?"
  all
  shut third
  all
  ends $way

  starts $way "$says. Alt+Tab, twice."
  key "ALT + TAB" 8 15
  all
  key "ALT + TAB" 8 15
  all
  ends $way

  starts $way "$says. The other window is closed beneath it."
  open third new "?"
  if [[ $way == game ]]; then ask 'dispatch hl.dsp.focus({ window = "class:game" })'; else on_b; fi
  look
  shut third
  all
  ends $way
done
all
