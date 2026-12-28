# Which of two surfaces has the keyboard when both ask for it alone, and one of them
# was there first without asking. One monitor. record.sh reads this; $a and $b are the
# two windows' addresses, side by side. "panel" is small and lies in the lower right
# corner, "menu" covers everything.

mouse_on 960 540
to_a() { mouse to 243 283; mouse by 1 0; }
to_corner() { mouse to 900 500; mouse by 1 0; }
on_b() { ask "dispatch hl.dsp.focus({ window = \"address:$b\" })"; }

begin rank.txt "Two windows side by side on workspace 1: Alacritty, then chrome, which has the focus."
look

for where in to_a to_corner; do
  for first in none demand; do
    why "The panel is there first and asks for: $first. Then the menu, for all of it. Then the panel asks for that too."
    on_b
    $where
    open panel --surface panel none corner
    [[ $first == none ]] || wish panel "$first"
    look
    open menu --surface menu exclusive whole
    look
    wish panel exclusive
    look
    shut menu
    look
    shut panel
    look
    why "The same, and the panel goes first."
    on_b
    $where
    open panel --surface panel none corner
    [[ $first == none ]] || wish panel "$first"
    open menu --surface menu exclusive whole
    wish panel exclusive
    look
    shut panel
    look
    shut menu
    look
    why "The same without the menu."
    on_b
    $where
    open panel --surface panel none corner
    [[ $first == none ]] || wish panel "$first"
    wish panel exclusive
    look
    shut panel
    look
  done
  why "The menu is there first and has all of it. The panel comes and asks for nothing, then for some, then for all."
  on_b
  $where
  open menu --surface menu exclusive whole
  open panel --surface panel none corner
  look
  wish panel demand
  look
  wish panel exclusive
  look
  shut panel
  look
  shut menu
  look
  why "Both ask for all of it from the start. The first one asks for less, and then again for all."
  on_b
  $where
  open panel --surface panel exclusive corner
  open menu --surface menu exclusive whole
  look
  wish panel demand
  look
  wish panel exclusive
  look
  shut menu
  look
  shut panel
  look
done
