# What Hyprland says of monitors that are turned or scaled, and of the windows on them.
# record.sh reads this; $a and $b are the two windows' addresses.

both() { # what KEY-1 and KEY-2 are set to
  why "$1"
  ask "eval hl.monitor({ output = \"KEY-1\", mode = \"1920x1080@60\", position = \"0x0\", $2 }); hl.monitor({ output = \"KEY-2\", mode = \"1920x1080@60\", position = \"auto-right\", $3 })"
  ask j/monitors
  ask 'eval local said = ""; for _, m in ipairs(hl.get_monitors()) do local size = {}; for name, value in pairs(type(m.size) == "table" and m.size or { [type(m.size)] = "" }) do size[#size + 1] = name .. " " .. value end; table.sort(size); said = said .. string.format("%s: width %s height %s, x %s y %s, position %s %s, size %s, scale %s, transform %s; ", m.name, m.width, m.height, m.x, m.y, m.position.x, m.position.y, table.concat(size, " "), m.scale, m.transform) end; error(said)'
  ask j/clients
}

begin turned.txt "Two monitors, a window on each: Alacritty on the left one, chrome on the right one."
ask 'dispatch o.workspaces.move_window_to_monitor("r")'
both "Neither is turned, both at 100 %." "scale = 1, transform = 0" "scale = 1, transform = 0"
both "The right one is turned by 90 degrees." "scale = 1, transform = 0" "scale = 1, transform = 1"
ask monitors
both "By 180, and by 270." "scale = 1, transform = 2" "scale = 1, transform = 3"
both "The left one is at 150 %." "scale = 1.5, transform = 0" "scale = 1, transform = 0"
both "Both are, and the right one is turned." "scale = 1.5, transform = 0" "scale = 1.5, transform = 1"
ask 'j/monitors all'
