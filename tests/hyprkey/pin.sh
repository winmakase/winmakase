# Where a pinned window goes, and who has the keyboard then, as Omarchy's Super+O has it.
# record.sh reads this; $a and $b are the two windows' addresses.

where() { # what is so now, and who hears a letter
  why "$1"
  ask 'eval local said = {}; for _, m in ipairs(hl.get_monitors()) do said[#said + 1] = string.format("%s shows %s%s", m.name, m.active_workspace.name, m.active_special_workspace and " and " .. m.active_special_workspace.name or "") end; for _, w in ipairs(hl.get_windows()) do said[#said + 1] = string.format("%s on %s%s%s%s", w.class, w.workspace.name, w.floating and " floating" or "", w.pinned and " pinned" or "", w.fullscreen ~= 0 and " fullscreen " .. tostring(w.fullscreen) or "") end; table.sort(said); error(table.concat(said, "; "))'
  look
}
go() { ask "dispatch hl.dsp.focus({ workspace = \"$1\" })"; }
pin() { ask "dispatch hl.dsp.window.pin({ window = \"address:$1\" })"; }

begin pin.txt "Two monitors, KEY-1 with workspace 1 and KEY-2 with 11. Alacritty and chrome are tiles on 1, and chrome has the focus."
where "Before."
pin "$b"
where "A tile is asked to be pinned."
# What omarchy-hyprland-window-pop does, in one batch.
ask "[[BATCH]]dispatch hl.dsp.window.float({ window = \"address:$b\", action = \"on\" }) ; dispatch hl.dsp.window.resize({ window = \"address:$b\", x = 1300, y = 900 }) ; dispatch hl.dsp.window.center({ window = \"address:$b\" }) ; dispatch hl.dsp.window.pin({ window = \"address:$b\" }) ; dispatch hl.dsp.window.alter_zorder({ window = \"address:$b\", mode = \"top\" }) ; dispatch hl.dsp.window.tag({ window = \"address:$b\", tag = \"+pop\" })"
where "Popped out."
go 2
where "An empty workspace on the same monitor."
go 1
where "And back."
ask "dispatch hl.dsp.focus({ window = \"address:$a\" })"
where "The tile has the focus."
go 2
where "To the empty workspace, from the tile."
go 1
where "Back with the pinned one in the focus."
ask "dispatch hl.dsp.focus({ window = \"address:$a\" })"
go 2
open second Second Two
where "Another window opens on workspace 2."
go 1
where "Back to 1."
go 2
where "And to 2 again."
ask 'dispatch hl.dsp.focus({ monitor = "KEY-2" })'
where "The other monitor, which is empty."
go 12
where "Another workspace of the other monitor."
go 1
where "Back to 1."
ask 'dispatch hl.dsp.workspace.toggle_special("scratchpad")'
where "The scratchpad opens."
ask 'dispatch hl.dsp.workspace.toggle_special("scratchpad")'
where "And closes."
ask "dispatch hl.dsp.focus({ window = \"address:$b\" })"
ask 'dispatch hl.dsp.window.move({ workspace = "2" })'
where "The pinned one is moved to workspace 2, and 1 is shown."
go 1
where "Workspace 1."
ask "dispatch hl.dsp.focus({ window = \"address:$b\" })"
ask 'dispatch hl.dsp.window.move({ monitor = "KEY-2" })'
where "The pinned one is moved to the other monitor."
go 13
where "Another workspace of that one."
ask "dispatch hl.dsp.focus({ window = \"address:$b\" })"
ask 'dispatch hl.dsp.window.move({ workspace = "special:scratchpad", silent = true })'
where "The pinned one is put on the scratchpad."
ask "dispatch hl.dsp.window.move({ window = \"address:$b\", workspace = \"1\" })"
where "And on workspace 1."
ask "dispatch hl.dsp.focus({ window = \"address:$b\" })"
ask 'dispatch hl.dsp.window.fullscreen({ mode = "fullscreen" })'
where "The pinned one is to be fullscreen."
ask 'dispatch hl.dsp.window.fullscreen({ mode = "fullscreen" })'
where "And no more."
ask 'dispatch hl.dsp.window.float({ action = "off" })'
where "The pinned one is to be a tile."
go 2
where "Workspace 2 after that."
ask "dispatch hl.dsp.window.float({ window = \"address:$b\", action = \"on\" })"
pin "$b"
where "It floats and is pinned, on a workspace nobody sees."
go 1
where "Workspace 1."
pin "$b"
where "Pinned once more, which lets it go."
go 2
where "Workspace 2."
go 1
ask "dispatch hl.dsp.focus({ window = \"address:$b\" })"
pin "$b"
where "Pinned again on workspace 1, with the focus."
go 2
ask "dispatch hl.dsp.focus({ window = \"class:Second\" })"
where "To 2, and there the other window has the focus."
go 1
where "Back to 1, where the pinned one was the last."
ask 'dispatch hl.dsp.workspace.toggle_special("scratchpad")'
open third Third Three
where "A window on the scratchpad, which has the focus."
ask 'dispatch hl.dsp.workspace.toggle_special("scratchpad")'
where "The scratchpad closes."
ask 'dispatch hl.dsp.workspace.move({ workspace = "1", monitor = "KEY-2" })'
where "Workspace 1 goes to the other monitor."
