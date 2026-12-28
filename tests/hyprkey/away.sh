# Which window Hyprland calls the active one, and who has the keyboard, when somebody
# goes to another workspace while a surface is open. One monitor. record.sh reads this;
# $a and $b are the two windows' addresses, side by side on workspace 1. The surface
# covers all of the monitor. Each is asked with the mouse on the window that has the
# focus, and on the bar.

mouse_on 960 540
to_b() { mouse to 717 283; mouse by 1 0; }
to_bar() { mouse to 480 10; mouse by 1 0; }
on_b() { ask "dispatch hl.dsp.focus({ window = \"address:$b\" })"; }
menu() { open menu --surface menu "$1" whole; look; }
one() { key "SUPER + code:10" 64 2; look; }
two() { key "SUPER + code:11" 64 3; look; }
pad() { key "SUPER + S" 64 31; look; }
closes() { shut menu; look; }

begin away.txt "Two windows side by side on workspace 1: Alacritty, then chrome, which has the focus. Workspace 2 has none."
look

for where in to_b to_bar; do
  why "A surface that asks exclusively. To the empty workspace 2 and back, and then it closes."
  on_b
  $where
  menu exclusive
  two
  one
  closes
  why "The same, but it closes on workspace 2."
  on_b
  $where
  menu exclusive
  two
  closes
  one
done

why "A window on workspace 2."
two
open third new "?"
look
c=${address_of[third]}
one
for wish in exclusive demand; do
  for where in to_b to_bar; do
    why "A surface, $wish. To workspace 2 and back, and then it closes."
    on_b
    $where
    menu $wish
    two
    one
    closes
    why "The same, but it closes on workspace 2."
    on_b
    $where
    menu $wish
    two
    closes
    one
    why "The same, but by a request for the window that is there."
    on_b
    $where
    menu $wish
    ask "dispatch hl.dsp.focus({ window = \"address:$c\" })"
    look
    closes
    one
  done
done

to_bar
why "A surface that asks exclusively. The active window goes to workspace 2, and the user with it."
on_b
menu exclusive
key "SUPER + SHIFT + code:11" 65 3
look
closes
key "SUPER + SHIFT + code:10" 65 2
look
why "The same, but the user stays."
on_b
menu exclusive
key "SUPER + SHIFT + ALT + code:11" 73 3
look
closes
two
on_b
key "SUPER + SHIFT + code:10" 65 2
look

why "A surface that asks exclusively. The scratchpad, with no window in it, comes and goes."
on_b
menu exclusive
pad
pad
closes
why "The same with a window in it."
on_b
key "SUPER + ALT + S" 72 31
look
menu exclusive
pad
pad
closes
why "The same, but it closes with the scratchpad there."
menu exclusive
pad
closes
pad

why "A surface that asks exclusively. The active window closes, and then to workspace 1 and back."
two
menu exclusive
shut third
look
one
two
closes
one
