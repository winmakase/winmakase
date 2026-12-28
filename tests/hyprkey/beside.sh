# Where the mouse is after Omarchy's keys that go from one monitor to the other, and
# who has the keyboard then. record.sh reads this; $a and $b are the two windows'
# addresses, side by side on the left monitor. The right one is empty at first.

mouse_on 1920 540
to_b() { mouse to 717 200; mouse by 1 0; }
to_bar() { mouse to 480 10; mouse by 1 0; }
to_right() { mouse to 1500 200; mouse by 1 0; }
on_a() { ask "dispatch hl.dsp.focus({ window = \"address:$a\" })"; }
on_b() { ask "dispatch hl.dsp.focus({ window = \"address:$b\" })"; }
press() { key "$@"; look; }

begin beside.txt "Two monitors. Two windows side by side on the left one: Alacritty, then chrome, which has the focus. The other is empty."
on_b
look

for where in to_b to_bar; do
  why "The focus to the empty monitor and back, by a direction and by the key for monitors."
  on_b
  $where
  press "SUPER + RIGHT" 64 106
  press "SUPER + LEFT" 64 105
  on_b
  $where
  press "CTRL + ALT + TAB" 12 15
  press "CTRL + ALT + TAB" 12 15
  why "The window is sent there. The focus goes back and forth, and it is brought back."
  on_b
  $where
  press "SUPER + SHIFT + CTRL + RIGHT" 69 106
  press "SUPER + LEFT" 64 105
  press "SUPER + RIGHT" 64 106
  press "CTRL + ALT + TAB" 12 15
  press "CTRL + ALT + SHIFT + TAB" 13 15
  on_a
  $where
  on_b
  look
  why "It trades places with the one on the other monitor."
  press "SUPER + SHIFT + LEFT" 65 105
  press "SUPER + SHIFT + RIGHT" 65 106
  on_b
  press "SUPER + SHIFT + CTRL + LEFT" 69 105
  why "The workspace goes to the other monitor and back."
  on_b
  $where
  press "SUPER + SHIFT + ALT + RIGHT" 73 106
  press "SUPER + SHIFT + ALT + LEFT" 73 105
done

why "Another workspace on the monitor that has the focus, with the mouse on the other one."
on_b
to_right
look
on_b
press "SUPER + code:11" 64 3
press "SUPER + code:10" 64 2
