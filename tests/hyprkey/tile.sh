# Where a window lies after it has filled the monitor. Three tiles, and then one that
# floats. record.sh reads this; $a and $b are the first two windows' addresses.

mouse_on 960 540
on_b() { ask "dispatch hl.dsp.focus({ window = \"address:$b\" })"; }
all() { ask j/clients; look; }
full() {
  case $1 in
    key) key "SUPER + F" 64 33 ;;
    wide) key "SUPER + ALT + F" 72 33 ;;
    itself) fills chrome full ;;
  esac
}
small() {
  [[ $1 == itself ]] && fills chrome small || full "$1"
}

begin tile.txt "Three tiles on workspace 1: Alacritty, chrome and new. chrome has the focus."
open third new "?"
on_b
all

for way in key wide itself; do
  case $way in
    key) says="Super+F" ;;
    wide) says="Super+Alt+F" ;;
    itself) says="By its own wish" ;;
  esac
  why "$says, and small again."
  on_b
  full $way
  all
  small $way
  all
  why "$says. Another workspace and back, and small again."
  on_b
  full $way
  key "SUPER + code:11" 64 3
  key "SUPER + code:10" 64 2
  small $way
  all
  why "$says. It is sent to workspace 2 and brought back, and is small again."
  on_b
  full $way
  key "SUPER + SHIFT + code:11" 65 3
  all
  key "SUPER + SHIFT + code:10" 65 2
  all
  small $way
  all
done

why "A tile beside it closes while it fills the monitor by itself."
on_b
fills chrome full
shut third
all
fills chrome small
all

why "It floats, fills the monitor by itself, and is small again."
on_b
key "SUPER + T" 64 20
all
fills chrome full
all
fills chrome small
all
key "SUPER + T" 64 20
all
