# Who has the keyboard after what happens, and which window Hyprland calls the
# active one. Those are two questions. One monitor. record.sh reads this; $a and
# $b are the two windows' addresses, side by side, each with a mouse on its middle
# in to_a and to_b. "menu" is a surface as Omarchy's menu is, "panel" as its popups
# are. Where an answer hangs on what lies under the mouse it is asked both ways.

mouse_on 960 540
to_a() { mouse to 243 283; mouse by 1 0; }
to_b() { mouse to 717 283; mouse by 1 0; }
on_a() { ask "dispatch hl.dsp.focus({ window = \"address:$a\" })"; }
on_b() { ask "dispatch hl.dsp.focus({ window = \"address:$b\" })"; }
tab() { key "ALT + TAB" 8 15; look; }
back_tab() { key "ALT + SHIFT + TAB" 9 15; look; }
menu() { open menu --surface menu "$1" "${2:-whole}"; look; }
panel() { open panel --surface panel "$1" "${2:-whole}"; look; }
new() { open third new "?"; look; }

begin $mode.txt "Two windows side by side on workspace 1: Alacritty, then chrome, which has the focus."
[[ $mode == focus ]] || ask 'eval hl.config({ cursor = { no_warps = true } })'
look

why "Ordinary windows: Alt+Tab, both ways."
tab
tab
back_tab
on_b
why "The mouse comes to the other window."
to_a
look
why "The other window gets the keyboard by a request, and then the mouse moves one pixel where it is, and further."
to_a
on_b
look
mouse by 1 0
look
mouse by 40 0
look
why "A new window opens beside the one that has the keyboard, and closes."
on_b
look
new
shut third
look
why "A new window opens and has the keyboard. The mouse moves over the one it was on, one pixel and then further, then to another window and back."
on_b
mouse to 717 120
mouse by 1 0
look
new
mouse by 1 0
look
mouse by 40 0
look
to_a
look
mouse to 717 120
mouse by 1 0
look
shut third
look
why "The active window closes with the mouse on another one, and then the mouse moves there."
on_b
mouse to 243 283
mouse by 1 0
new
mouse by 1 0
look
shut third
look
mouse by 1 0
look
mouse by 40 0
look

why "The same, but to the bar and back onto the window it was on."
on_b
mouse to 717 120
mouse by 1 0
new
mouse to 480 10
mouse by 1 0
look
mouse to 717 120
mouse by 1 0
look
shut third
look

why "A surface that asks for no keyboard. The mouse over it."
on_b
panel none
mouse by 1 0
look
shut panel
look

why "A surface that asks exclusively, over two windows: nobody else gets the keyboard, whoever asks."
menu exclusive
tab
back_tab
key "SUPER + LEFT" 64 105
look
on_a
look
to_a
look
new
shut third
look
shut menu
look

why "The same without the mouse: only a window that is asked for."
on_b
menu exclusive
on_a
look
shut menu
look

why "A surface on demand over two windows, the whole monitor: Alt+Tab, which is two actions of Omarchy's."
on_b
panel demand
tab
mouse by 1 0
look
shut panel
look
why "The same with Alt+Shift+Tab."
on_b
panel demand
back_tab
mouse by 1 0
look
shut panel
look
why "The same with one that is not under the mouse."
on_b
panel demand corner
tab
mouse by 1 0
look
shut panel
look
on_b
panel demand corner
back_tab
mouse by 1 0
look
shut panel
look

why "It has the keyboard, and the mouse moves over the active window, then over the other one."
on_b
panel demand corner
to_b
look
shut panel
look
on_b
panel demand corner
to_a
look
shut panel
look

why "It has the keyboard, and the mouse moves inside the window it already lay over, one pixel and then further."
to_b
panel demand corner
mouse by 1 0
look
mouse by 40 0
look
shut panel
look

why "As Omarchy's popups do it: exclusively, then on demand, then for nothing while they fade."
on_b
panel exclusive
wish panel demand
look
tab
wish panel none
look
shut panel
look
why "The same with nothing in between."
on_b
panel exclusive
wish panel demand
look
wish panel none
look
shut panel
look

why "Exclusively, then on demand, with a small one: the mouse over the active window, then over the other."
on_b
menu exclusive corner
wish menu demand
look
shut menu
look
on_b
menu exclusive corner
to_a
look
wish menu demand
look
shut menu
look

why "There without the keyboard, and asks for it later: on demand, then exclusively."
on_b
panel none
wish panel demand
look
mouse by 1 0
look
wish panel none
look
wish panel exclusive
look
wish panel none
look
shut panel
look

why "A new window opens under a surface on demand."
on_b
panel demand
new
shut third
look
shut panel
look

why "The window beneath closes, then the surface: exclusive, the mouse over a window that is left."
on_b
new
menu exclusive
shut third
look
to_a
look
shut menu
look
why "The same with the mouse on the bar. Then Alt+Tab, with no window active though there are two."
on_b
new
menu exclusive
mouse to 480 10
mouse by 1 0
shut third
look
shut menu
look
tab
why "The window beneath closes under a surface on demand."
on_b
new
panel demand
shut third
look
mouse by 1 0
look
shut panel
look

why "Two exclusive surfaces, both under the mouse. The later one goes, then the other."
on_b
menu exclusive
open second --surface second exclusive whole
look
shut second
look
shut menu
look
why "The earlier one goes first."
menu exclusive
open second --surface second exclusive whole
look
shut menu
look
shut second
look
why "The one that is left is not under the mouse."
on_b
menu exclusive corner
open second --surface second exclusive whole
look
shut second
look
mouse to 900 500
mouse by 1 0
look
shut menu
look
why "The same with the mouse over the window that is not the active one, and on the bar."
on_b
menu exclusive corner
open second --surface second exclusive whole
to_a
shut second
look
shut menu
look
on_b
menu exclusive corner
open second --surface second exclusive whole
mouse to 480 10
mouse by 1 0
shut second
look
shut menu
look
why "One on demand over an exclusive one."
on_b
menu exclusive
panel demand
shut panel
look
shut menu
look

why "One on demand is there over an exclusive one and has never had the keyboard. The mouse moves over it."
on_b
menu exclusive
panel none corner
wish panel demand
look
mouse to 900 500
mouse by 1 0
look
shut menu
look
shut panel
look

why "A surface gives way for a question, and comes back when it is answered."
on_b
menu exclusive
wish menu none
look
new
wish menu exclusive
look
shut third
look
shut menu
look
why "The question comes before the surface gives way."
on_b
menu exclusive
new
wish menu none
look
shut third
look
shut menu
look

why "A program asks to come to the front. Hyprland gives a word for that, and only one that was given for a key or a focus counts."
on_b
front alacritty nobody
look
front alacritty alacritty
look
on_b
front alacritty chrome
look
why "A surface on demand has the keyboard, and a program asks."
on_b
panel demand
front alacritty nobody
look
front alacritty panel
look
mouse by 1 0
look
shut panel
look
why "An exclusive one has it, and a program asks."
on_b
menu exclusive
front alacritty menu
look
shut menu
look

why "The active window holds the mouse, as a game does."
on_b
to_b
game chrome hold
mouse by 20 0
look
new
shut third
look
panel demand
shut panel
look
menu exclusive
shut menu
look
front alacritty nobody
look
tab
game chrome free
why "A program is sent to the front while a game holds the mouse."
on_b
to_b
game chrome hold
front alacritty chrome
look
game chrome free

why "One window on the workspace."
on_b
ask "dispatch hl.dsp.window.move({ workspace = \"2\", follow = false, window = \"address:$a\" })"
look
tab
panel demand
tab
shut panel
look
menu exclusive
tab
shut menu
look

why "An empty workspace."
ask 'dispatch hl.dsp.focus({ workspace = "3" })'
look
tab
panel demand
tab
shut panel
look
menu exclusive
tab
shut menu
look
to() { ask "dispatch hl.dsp.window.move({ workspace = \"$1\", follow = false, window = \"address:$a\" })"; }
why "A window comes to it silently. Then Alt+Tab."
to 3
look
tab
why "The same, and back."
to 2
to 3
back_tab
why "The same with a surface on demand there, both ways."
to 2
panel demand
to 3
look
tab
shut panel
look
to 2
panel demand
to 3
back_tab
shut panel
look
why "The same with an exclusive one."
to 2
menu exclusive
to 3
look
tab
shut menu
look

why "A window that is fullscreen has the keyboard, and a new one opens."
ask 'dispatch hl.dsp.focus({ workspace = "1" })'
on_b
key "SUPER + F" 64 33
look
new
shut third
look
