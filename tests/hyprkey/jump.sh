# Where the mouse is after each of Omarchy's keys for windows and workspaces, and who
# has the keyboard then. One monitor. record.sh reads this; $a and $b are the two
# windows' addresses, side by side. The mouse is never put on a window's middle, so
# that a jump shows.

mouse_on 960 540
to_a() { mouse to 243 200; mouse by 1 0; }
to_b() { mouse to 717 200; mouse by 1 0; }
to_bar() { mouse to 480 10; mouse by 1 0; }
on_a() { ask "dispatch hl.dsp.focus({ window = \"address:$a\" })"; }
on_b() { ask "dispatch hl.dsp.focus({ window = \"address:$b\" })"; }
press() { key "$@"; look; }

begin jump.txt "Two windows side by side on workspace 1: Alacritty, then chrome, which has the focus."
look

for where in to_b to_bar; do
  why "The focus to the left, to the right, and to where there is nothing."
  on_b
  $where
  press "SUPER + LEFT" 64 105
  press "SUPER + RIGHT" 64 106
  $where
  press "SUPER + RIGHT" 64 106
  press "SUPER + UP" 64 103
  why "One trades places with the other, and then with nobody."
  on_b
  $where
  press "SUPER + SHIFT + LEFT" 65 105
  press "SUPER + SHIFT + RIGHT" 65 106
  $where
  press "SUPER + SHIFT + RIGHT" 65 106
  why "The split is turned, and turned back."
  on_b
  $where
  press "SUPER + J" 64 36
  press "SUPER + UP" 64 103
  press "SUPER + J" 64 36
  why "A tile gets larger, and smaller."
  on_b
  $where
  press "SUPER + code:20" 64 12
  press "SUPER + code:21" 64 13
  why "A tile floats. The focus to the other and back, and it is a tile again."
  on_b
  $where
  press "SUPER + T" 64 20
  press "SUPER + LEFT" 64 105
  press "SUPER + RIGHT" 64 106
  press "SUPER + T" 64 20
  why "Full screen, and back."
  on_b
  $where
  press "SUPER + F" 64 33
  press "SUPER + F" 64 33
  why "A new window opens, and a key closes it."
  on_b
  $where
  open "third-$where" new "?"
  look
  press "SUPER + W" 64 17
  why "It is sent to the empty workspace 2 and one goes along. Back to 1 and to 2 again, and it is brought back."
  on_b
  $where
  press "SUPER + SHIFT + code:11" 65 3
  press "SUPER + code:10" 64 2
  press "SUPER + code:11" 64 3
  $where
  press "SUPER + code:10" 64 2
  press "SUPER + code:11" 64 3
  press "SUPER + SHIFT + code:10" 65 2
  why "To an empty workspace and back, by its number and by the next and the last."
  on_b
  $where
  press "SUPER + code:12" 64 4
  press "SUPER + code:10" 64 2
  $where
  press "SUPER + TAB" 64 15
  press "SUPER + SHIFT + TAB" 65 15
  press "SUPER + CTRL + TAB" 68 15
  press "SUPER + CTRL + TAB" 68 15
  why "It is sent to workspace 4 alone, and has never had the focus there."
  on_b
  $where
  press "SUPER + SHIFT + ALT + code:13" 73 5
  $where
  press "SUPER + code:13" 64 5
  press "SUPER + SHIFT + code:10" 65 2
  why "Into the scratchpad, which is shown, hidden and shown again, and back."
  on_b
  $where
  press "SUPER + ALT + S" 72 31
  press "SUPER + S" 64 31
  press "SUPER + S" 64 31
  $where
  press "SUPER + S" 64 31
  press "SUPER + SHIFT + code:10" 65 2
  why "Alt+Tab with only one window there."
  on_b
  press "SUPER + SHIFT + code:11" 65 3
  $where
  press "ALT + TAB" 8 15
  press "SUPER + LEFT" 64 105
  press "SUPER + SHIFT + code:10" 65 2
done

why "The one that has the focus is asked for again, by its address."
on_b
to_b
on_b
look
why "One floats, and a command puts it under the mouse, which lies still on the active one. Then the mouse moves in it, away and back."
on_b
press "SUPER + T" 64 20
ask "dispatch hl.dsp.focus({ window = \"address:$a\" })"
mouse to 100 400
mouse by 1 0
look
ask "dispatch hl.dsp.window.resize({ x = 300, y = 440, window = \"address:$b\" })"
ask "dispatch hl.dsp.window.move({ x = 20, y = 60, window = \"address:$b\" })"
look
mouse by 1 0
look
mouse by 40 0
look
mouse to 800 400
mouse by 1 0
look
mouse to 100 400
mouse by 1 0
look
