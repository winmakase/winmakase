# Where Hyprland puts the only tile of a workspace when it is to have a shape, as Omarchy's Super+Ctrl+Backspace has it.
# record.sh reads this; $a and $b are the two windows' addresses.

where() { # what is so now
  why "$1"
  ask 'eval local said = {}; for _, w in ipairs(hl.get_windows()) do said[#said + 1] = string.format("%s%s %s,%s %sx%s", w.class, w.floating and " floating" or "", w.at.x, w.at.y, w.size.x, w.size.y) end; table.sort(said); error(table.concat(said, "; "))'
}
shape() { # width, height, and how much too little each side may be
  ask "eval hl.config({ layout = { single_window_aspect_ratio = { $1, $2 }, single_window_aspect_ratio_tolerance = $3 } })"
}
screen() { ask "eval hl.monitor({ output = \"KEY-1\", mode = \"$1@60\", position = \"0x0\", scale = $2, transform = ${3:-0} })"; }

begin lone.txt "One monitor with a bar of 26 along the top. Alacritty and chrome beside each other, then chrome alone."
ask "getoption layout:single_window_aspect_ratio"
ask "getoption layout:single_window_aspect_ratio_tolerance"
screen 1920x1080 1
where "Two tiles, and no shape is asked for."
ask 'eval hl.config({ layout = { single_window_aspect_ratio = { 4, 1 } } })'
where "Two tiles, and a shape that is far from what they have."
ask 'eval hl.config({ layout = { single_window_aspect_ratio = { 1, 1 } } })'
where "Two tiles, and a square is asked for, as Omarchy does it."
ask "getoption layout:single_window_aspect_ratio"
ask "j/getoption layout:single_window_aspect_ratio"
shut alacritty
where "Chrome alone."
for size in "1920x1080 1" "2560x1440 1" "3840x2160 1.5" "3440x1440 1" "1920x1080 1 1" "1280x1024 1" "1280x1024 1 1"; do
  screen $size
  where "On $size: width, height, scale and how it is turned."
done
screen 1920x1080 1
for ratio in "4 3" "16 9" "21 9" "1 2" "0 1" "1 0" "0 0"; do
  shape $ratio 0.1
  where "The shape is $ratio."
done
for much in 0 0.05 0.2 0.22 0.3 0.5; do
  shape 1 1 $much
  where "A square, and each side may be $much too little."
done
shape 1 1 0.1
ask "dispatch hl.dsp.window.fullscreen({ mode = \"maximized\" })"
where "Maximized."
ask "dispatch hl.dsp.window.fullscreen({ mode = \"maximized\" })"
ask "dispatch hl.dsp.window.float({ action = \"toggle\" })"
where "It floats."
ask "dispatch hl.dsp.window.float({ action = \"toggle\" })"
open second Second Two
where "A second tile."
ask "dispatch hl.dsp.window.float({ action = \"toggle\" })"
where "The second one floats, over the only tile."
ask "dispatch hl.dsp.window.float({ action = \"toggle\" })"
where "It is a tile again."
ask 'dispatch hl.dsp.window.move({ workspace = "special:scratchpad" })'
where "The second one is on the scratchpad, and the scratchpad is open."
shut second
ask 'eval hl.config({ general = { gaps_in = 0, gaps_out = 0 } })'
where "No gaps."
ask 'eval hl.config({ general = { gaps_out = { top = 5, right = 40, bottom = 80, left = 10 } } })'
where "Another gap on each side."
