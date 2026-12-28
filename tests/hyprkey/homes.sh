# Where each workspace and each window is while its monitor is away, and after. Three
# monitors side by side, each at a place of its own that it has again when it is back, as
# on a desk with a KVM switch. record.sh reads this; $a and $b are the first two windows'
# addresses. A look says who has the keyboard.
#
# Workspaces 1 to 10 are the first monitor's, 11 to 20 the second's, 21 to 30 the third's.

mouse_on 2880 540
gone() { ask "output remove KEY-$1"; }
back() { ask "output create headless KEY-$1"; }
all() { ask j/monitors; ask j/workspaces; ask j/clients; look; }
on() { ask "dispatch hl.dsp.focus({ window = \"address:$1\" })"; }
to_a() { on "$a"; mouse to 480 283; mouse by 1 0; }
to_b() { on "$b"; mouse to 1200 283; mouse by 1 0; }
to_c() { on "$c"; mouse to 2400 283; mouse by 1 0; }

begin homes.txt "Three monitors. Alacritty on 1 of the first. The second shows 11 with chrome and new, and has other on 12. The third shows 21 with late."
ask 'eval for i = 1, 3 do hl.monitor({ output = "KEY-" .. i, mode = "1920x1080@60", position = (i - 1) * 960 .. "x0", scale = 2 }) end'
ask 'output create headless KEY-3'
ask 'dispatch o.workspaces.move_window_to_monitor("r")'
open third new "?"
ask 'dispatch o.workspaces.focus(2, "KEY-2")'
open second other "?"
ask 'dispatch o.workspaces.focus(1, "KEY-3")'
open late late "?"
c=${address_of[late]}
to_b
all

why "The second monitor goes, with the keyboard on chrome."
gone 2
all
why "It comes back."
back 2
all

why "The same with the keyboard on the first monitor."
to_a
gone 2
all
back 2
all

why "The same with the second workspace of that monitor shown there, and the keyboard on it."
ask 'dispatch o.workspaces.focus(2, "KEY-2")'
all
gone 2
all
back 2
all
why "The same, and the keyboard is on the first monitor."
ask 'dispatch o.workspaces.focus(2, "KEY-2")'
to_a
gone 2
back 2
all
ask 'dispatch o.workspaces.focus(1, "KEY-2")'

why "It goes with the keyboard on the first monitor. The user goes to where its windows wait, and back."
to_a
gone 2
key "SUPER + code:11" 64 3
all
key "SUPER + code:10" 64 2
back 2
all

why "While it is away one window closes and another opens."
to_a
gone 2
shut third
open third new "?"
all
back 2
all
ask "dispatch o.workspaces.focus(1, \"KEY-2\")"
ask "dispatch hl.dsp.window.move({ workspace = \"11\", follow = false, window = \"address:${address_of[third]}\" })"

why "All three go, the third first, with the keyboard on chrome."
to_b
all
gone 3
gone 2
gone 1
all
why "They come back, the first one first."
back 1
all
back 2
all
back 3
all

why "The same again, with the keyboard on the third. All go, the first one first. They come back, the third first, then the first, then the second."
to_c
gone 1
gone 2
gone 3
all
back 3
all
back 1
all
back 2
all

why "A bar on the first monitor, and it goes and comes back without it. Then the bar is there again."
to_a
open bar2 --layer omarchy-bar
all
gone 1
back 1
all
shut bar2
ask 'dispatch hl.dsp.focus({ monitor = "KEY-1" })'
open bar2 --layer omarchy-bar
all
