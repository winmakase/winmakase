# Two monitors side by side. record.sh reads this. session.txt is put to
# winmakase-hypr too.

begin session.txt "Two monitors, two windows on the first: Alacritty, then chrome, which has the focus."
why "The bar on the other monitor, workspace 1."
ask 'dispatch o.workspaces.focus(1, "KEY-2")'
ask j/monitors
ask j/activeworkspace
ask 'dispatch o.workspaces.focus(2, "KEY-2")'
ask j/workspaces
ask 'dispatch o.workspaces.focus(1, "KEY-1")'
ask 'dispatch hl.dsp.focus({ monitor = "KEY-2" })'
ask 'dispatch hl.dsp.focus({ monitor = "+1" })'
ask "dispatch hl.dsp.focus({ window = \"address:$b\" })"
why "Super+Shift+Ctrl+Right sends the window to the other monitor."
ask 'dispatch o.workspaces.move_window_to_monitor("r")'
ask j/clients
ask j/workspaces
ask 'dispatch o.workspaces.move_window_to_monitor("l")'
why "Super+Shift+Alt+Right sends the workspace there."
ask 'dispatch o.workspaces.move_to_monitor("r")'
ask j/workspaces
ask 'dispatch o.workspaces.move_to_monitor("l")'
why "The scratchpad on one monitor, then on the other."
ask 'dispatch hl.dsp.window.move({ workspace = "special:scratchpad", follow = false })'
ask 'dispatch hl.dsp.workspace.toggle_special("scratchpad")'
ask 'dispatch hl.dsp.focus({ monitor = "KEY-2" })'
ask j/monitors
ask 'dispatch hl.dsp.workspace.toggle_special("scratchpad")'
ask 'dispatch hl.dsp.workspace.toggle_special("scratchpad")'
ask "dispatch hl.dsp.window.move({ workspace = \"1\", window = \"address:$b\" })"
