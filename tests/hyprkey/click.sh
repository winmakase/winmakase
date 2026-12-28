# Who has the keyboard after a click, on two monitors. focus.sh has the same without
# clicks. record.sh reads this; $a and $b are the two windows' addresses, side by side
# on the first monitor. "menu" and "panel" lie in its lower right corner, unless they
# are to cover all of it.

mouse_on 1920 540
to_a() { mouse to 243 283; mouse by 1 0; }
to_b() { mouse to 717 283; mouse by 1 0; }
to_bar() { mouse to 480 10; mouse by 1 0; }
to_corner() { mouse to 900 500; mouse by 1 0; }
over_there() { mouse to 1440 283; mouse by 1 0; }
on_b() { ask "dispatch hl.dsp.focus({ window = \"address:$b\" })"; }
menu() { open menu --surface menu "$1" "${2:-corner}"; }
panel() { open panel --surface panel "$1" "${2:-corner}"; }
# The mouse goes there, and then it clicks: a letter after each.
clicks() { "$1"; look; click; look; }

begin click.txt "Two windows side by side on the first monitor: Alacritty, then chrome, which has the focus. The second monitor has none."
look

why "A small surface has the keyboard exclusively. A click on the window that is not the active one, on the active one, on the bar and on the surface itself."
for where in to_a to_b to_bar to_corner; do
  on_b
  menu exclusive
  clicks $where
  shut menu
  look
done
why "The same with one on demand."
for where in to_a to_b to_bar to_corner; do
  on_b
  panel demand
  clicks $where
  shut panel
  look
done
why "It is there without the keyboard and then wants it on demand. A click on it."
on_b
panel none
wish panel demand
look
clicks to_corner
shut panel
look
why "It wants no keyboard. A click on it."
on_b
panel none
clicks to_corner
shut panel
look

why "The other monitor, with no window on it. No surface, then one exclusively, then on demand."
on_b
clicks over_there
on_b
look
menu exclusive
clicks over_there
shut menu
look
on_b
panel demand
clicks over_there
shut panel
look
why "The same with surfaces that cover the first monitor."
on_b
menu exclusive whole
clicks over_there
shut menu
look
on_b
panel demand whole
clicks over_there
shut panel
look

why "A window on the other monitor."
over_there
open third new "?"
look
on_b
look
clicks over_there
on_b
menu exclusive
clicks over_there
shut menu
look
on_b
panel demand
clicks over_there
shut panel
look
why "The same with surfaces that cover the first monitor."
on_b
menu exclusive whole
clicks over_there
shut menu
look
on_b
panel demand whole
clicks over_there
shut panel
look
shut third
look
