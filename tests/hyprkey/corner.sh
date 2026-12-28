# Who keeps the keyboard beside a small surface that has it exclusively. It covers
# neither window. One monitor. record.sh reads this; $a and $b are the two windows'
# addresses, side by side. "menu" lies in the lower right corner, over $b.

mouse_on 960 540
to_a() { mouse to 243 283; mouse by 1 0; }
to_b() { mouse to 717 200; mouse by 1 0; }
to_bar() { mouse to 480 10; mouse by 1 0; }
to_corner() { mouse to 900 500; mouse by 1 0; }
on_b() { ask "dispatch hl.dsp.focus({ window = \"address:$b\" })"; }
menu() { open menu --surface menu "$1" corner; look; }
tab() { key "ALT + TAB" 8 15; look; }

begin corner.txt "Two windows side by side on workspace 1: Alacritty, then chrome, which has the focus."
look

for where in to_b to_a to_bar to_corner; do
  why "A small surface that asks exclusively. Alt+Tab, twice."
  on_b
  $where
  menu exclusive
  tab
  tab
  shut menu
  look
  why "The same. One without the keyboard comes and goes."
  on_b
  $where
  menu exclusive
  open panel --surface panel none corner
  look
  shut panel
  look
  shut menu
  look
  why "The same with one on demand."
  on_b
  $where
  menu exclusive
  open panel --surface panel demand corner
  look
  shut panel
  look
  shut menu
  look
  why "The same. One that has no keyboard asks on demand, and then for none."
  on_b
  $where
  open panel --surface panel none corner
  menu exclusive
  wish panel demand
  look
  wish panel none
  look
  shut panel
  look
  shut menu
  look
  why "The same. A new window comes and goes."
  on_b
  $where
  menu exclusive
  open third new "?"
  look
  shut third
  look
  shut menu
  look
done

why "Two that ask exclusively, the older one small, the newer over the whole monitor. The older asks again."
on_b
to_b
menu exclusive
open panel --surface panel exclusive whole
look
wish menu demand
look
wish menu exclusive
look
shut panel
look
shut menu
look
why "The same, and the older one goes first."
on_b
to_b
menu exclusive
open panel --surface panel exclusive whole
look
shut menu
look
shut panel
look
why "Two small ones that ask exclusively, side by side in one corner, the mouse on the active window. The newer goes, then the older."
on_b
to_b
menu exclusive
open panel --surface panel exclusive corner
look
to_corner
look
to_b
look
shut panel
look
tab
shut menu
look

why "Two that ask exclusively. The older one, small, steps down and asks again, and then the mouse moves."
on_b
to_b
menu exclusive
open panel --surface panel exclusive whole
wish menu demand
wish menu exclusive
look
mouse by 1 0
look
tab
to_corner
look
shut menu
look
shut panel
look

why "The same, and the older one wants nothing in between."
on_b
to_b
menu exclusive
open panel --surface panel exclusive whole
wish menu none
look
wish menu exclusive
look
mouse by 1 0
look
shut menu
look
shut panel
look

why "Nobody has the keyboard beside a small one that asks exclusively. Alt+Tab, and the mouse on the other window."
on_b
to_bar
menu exclusive
open panel --surface panel demand corner
shut panel
look
tab
mouse by 1 0
look
open panel --surface panel demand corner
shut panel
look
to_a
look
tab
shut menu
look
