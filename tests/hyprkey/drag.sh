# What Super does with the mouse: the left button moves a window, the right one sizes it, and
# the wheel goes through the workspaces. record.sh reads this; $a and $b are the two windows'
# addresses, side by side on the first of two monitors.

mouse_on 1920 540
where() { # what is so now
  why "$1"
  ask 'eval local said = {}; for _, m in ipairs(hl.get_monitors()) do said[#said + 1] = string.format("%s shows %s", m.name, m.active_workspace.name) end; for _, w in ipairs(hl.get_windows()) do said[#said + 1] = string.format("%s on %s%s%s%s %s,%s %sx%s", w.class, w.workspace.name, w.floating and " floating" or "", w.pinned and " pinned" or "", w.fullscreen ~= 0 and " fullscreen " .. tostring(w.fullscreen) or "", w.at.x, w.at.y, w.size.x, w.size.y) end; table.sort(said); error(table.concat(said, "; "))'
}
drag() { # with which button, from where, to where, and what that is
  mouse to "$2" "$3"
  held SUPER 64
  button down "$1"
  where "$6: the button is down."
  mouse to $((($2 + $4) / 2)) $((($3 + $5) / 2))
  mouse to "$4" "$5"
  where "$6: on the way."
  button up "$1"
  where "$6: the button is up."
  held nothing 0
}
move() { drag 272 "$@"; }
size() { drag 273 "$@"; }
go() { ask "dispatch hl.dsp.focus({ workspace = \"$1\" })"; }

begin drag.txt "Two monitors of 960x540, KEY-1 with workspace 1 and KEY-2 with 11. Alacritty and chrome are tiles on 1, and chrome has the focus."
ask "getoption binds:scroll_event_delay"
ask "getoption binds:drag_threshold"
ask "getoption general:resize_corner"
ask "getoption dwindle:force_split"
where "Before."

move 717 283 760 300 "Chrome a little way, over its own place"
move 717 283 100 283 "Chrome onto the left half of Alacritty"
move 717 283 400 283 "The right one onto the right half of the left one"
move 717 283 243 60 "The right one onto the upper edge of the left one"
move 717 283 243 520 "The right one onto the lower edge of the left one"
open second Second Two
where "A third window."
move 243 283 717 150 "The left one onto the upper of the right ones"
move 243 283 717 420 "The left one onto the lower of the right ones"
move 717 400 100 283 "The lower right one onto the left one"
move 243 100 1500 283 "One onto the empty monitor"
move 243 283 1300 283 "One onto the left half of the only window there"
move 1200 283 1700 500 "One onto the lower right of the other there"
move 1200 283 243 283 "One back to the first monitor"
move 1440 283 500 283 "The last one back, onto the line between two"
move 243 283 480 10 "One onto the bar"

size 200 200 260 200 "The left one, by 60 to the right at its upper left"
size 300 400 340 440 "The left one, by 40 and 40 at its lower right"
size 717 100 680 140 "The upper right one, by -37 and 40 at its middle"
size 717 500 717 440 "The lower right one, by 60 upwards at its bottom"
size 500 500 100 540 "The lower right one, by -400 at its lower left"
size 700 300 1900 300 "Much farther than there is room"

ask "dispatch hl.dsp.focus({ window = \"address:$b\" })"
ask "dispatch hl.dsp.window.float({ window = \"address:$b\", action = \"on\" })"
ask "dispatch hl.dsp.window.resize({ window = \"address:$b\", x = 400, y = 300 })"
ask "dispatch hl.dsp.window.center({ window = \"address:$b\" })"
where "Chrome floats in the middle, 400x300."
move 480 283 560 303 "The floating one"
size 400 200 380 190 "The floating one, at its upper left"
size 700 200 720 180 "The floating one, at its upper right"
size 400 400 390 430 "The floating one, at its lower left"
size 700 400 730 440 "The floating one, at its lower right"
size 700 420 100 100 "The floating one, to less than nothing"
where "The floating one after that."
ask "dispatch hl.dsp.window.resize({ window = \"address:$b\", x = 400, y = 300 })"
ask "dispatch hl.dsp.window.center({ window = \"address:$b\" })"
move 480 283 1440 283 "The floating one to the other monitor"
ask "dispatch hl.dsp.window.pin({ window = \"address:$b\" })"
move 1440 283 480 283 "The floating one, pinned, and back"
ask "dispatch hl.dsp.window.pin({ window = \"address:$b\" })"

ask "dispatch hl.dsp.focus({ window = \"address:$a\" })"
ask 'dispatch hl.dsp.window.fullscreen({ mode = "fullscreen" })'
where "Alacritty fills the screen."
move 200 283 1440 283 "The one that fills the screen"
size 1400 283 1300 283 "The only window of a workspace"
move 480 10 700 283 "Nothing, as the bar is under the mouse"

why "Super comes up before the button."
mouse to 100 283
held SUPER 64
button down 272
mouse to 400 283
held nothing 0
mouse to 1500 283
where "Super is up and the button is not."
button up 272
where "And now the button."

why "The button without Super."
mouse to 100 283
button down 272
mouse to 700 283
button up 272
where "It moves nothing."

why "The wheel, a notch at a time, with workspaces 1, 2 and 4 on the first monitor."
mouse to 100 283
go 4
open third Third Three
go 2
open fourth Fourth Four
where "On 2."
held SUPER 64
for notches in 1 1 1 -1 -1 -1; do
  wheel $notches
  where "The wheel by $notches."
done
wheel 3
where "Three at once."
mouse to 1440 283
wheel 1
where "Over the other monitor."
held nothing 0
wheel 1
where "Without Super."
