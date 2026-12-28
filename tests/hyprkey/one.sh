# One monitor. record.sh reads this; $a and $b are the two windows' addresses.
# compare.ps1 puts every ">" and "$" step in session.txt, options.txt and
# hyprctl.txt to winmakase-hypr, so nothing in those may need a real window.

begin options.txt "Each option the shell and Omarchy's scripts ask for."
for option in general.layout input:kb_layout input:kb_variant decoration:rounding general:gaps_out animations:enabled; do
  ask "j/getoption $option"
done
ask "getoption general:gaps_out"
ask "getoption input:kb_layout"
ask "j/getoption no:such_option"
why "Shell: Commons/Style.qml"
ask "[[BATCH]]j/getoption decoration:rounding;j/getoption general:gaps_out;j/getoption animations:enabled"

begin session.txt "Two windows on workspace 1: Alacritty, then chrome, which has the focus."
why "A click on workspace 2 in the bar."
ask 'dispatch o.workspaces.focus(2, "KEY-1")'
ask j/activeworkspace
ask j/workspaces
ask j/activewindow
why "The same again."
ask 'dispatch o.workspaces.focus(2, "KEY-1")'
why "The port's own forms: a workspace by name, and a monitor."
ask 'dispatch hl.dsp.focus({ workspace = "3" })'
ask 'dispatch hl.dsp.focus({ workspace = "1" })'
ask j/activewindow
ask 'dispatch hl.dsp.focus({ monitor = "KEY-1" })'
why "The dock and a notification focus a window by address."
ask "dispatch hl.dsp.focus({ window = \"address:$a\" })"
ask j/activewindow
ask "dispatch hl.dsp.focus({window = hl.get_window(\"address:$b\")})"
ask "dispatch function()
      local window = hl.get_window(\"address:$b\")
      if window and window.floating then
        hl.dispatch(hl.dsp.window.alter_zorder({ mode = \"top\", window = window }))
      end
    end"
why "A window that has gone."
ask 'dispatch hl.dsp.focus({ window = "address:0x5e00000000ff" })'
ask 'dispatch hl.dsp.focus({window = hl.get_window("address:0x5e00000000ff")})'
ask 'dispatch hl.dsp.window.close({ window = "address:0x5e00000000ff" })'

why "Super+M minimizes, and the dock brings it back."
ask "dispatch hl.dsp.window.move({ workspace = \"special:minimized\", follow = false, window = \"address:$a\" })"
ask j/clients
ask j/workspaces
ask "dispatch hl.dsp.window.set_prop({ prop = \"no_anim\", value = \"1\", window = \"address:$a\" })"
ask "dispatch hl.dsp.window.move({ workspace = \"1\", window = \"address:$a\" })"
ask "dispatch hl.dsp.window.set_prop({ prop = \"no_anim\", value = \"unset\", window = \"address:$a\" })"

why "Super+arrows, then Super+Shift+arrow."
ask 'dispatch hl.dsp.focus({ direction = "l" })'
ask j/activewindow
ask 'dispatch hl.dsp.focus({ direction = "r" })'
ask 'dispatch hl.dsp.focus({ direction = "u" })'
ask 'dispatch hl.dsp.window.swap({ direction = "l" })'
ask j/clients
ask 'dispatch hl.dsp.window.swap({ direction = "r" })'

why "Super+Shift+2 takes the window along, Super+Shift+Alt+1 sends it alone."
ask 'dispatch o.workspaces.move_window(2)'
ask j/activeworkspace
ask j/clients
ask 'dispatch o.workspaces.move_window(1, false)'
ask j/workspaces
ask 'dispatch o.workspaces.focus(1)'
ask "dispatch hl.dsp.focus({ window = \"address:$b\" })"

why "Super+Tab, Super+Shift+Tab, Super+Ctrl+Tab."
ask 'dispatch hl.dsp.focus({ workspace = "m+1" })'
ask 'dispatch o.workspaces.focus(4)'
ask 'dispatch hl.dsp.focus({ workspace = "m-1" })'
ask 'dispatch hl.dsp.focus({ workspace = "previous_per_monitor" })'
ask 'dispatch o.workspaces.focus(1)'

why "Super+F and Super+Alt+F, each on and off."
ask 'dispatch hl.dsp.window.fullscreen({ mode = "fullscreen" })'
ask j/activewindow
ask j/activeworkspace
ask 'dispatch hl.dsp.window.fullscreen({ mode = "fullscreen" })'
ask 'dispatch hl.dsp.window.fullscreen({ mode = "maximized" })'
ask j/activewindow
ask 'dispatch hl.dsp.window.fullscreen({ mode = "maximized" })'

why "Super+T, on and off."
ask 'dispatch hl.dsp.window.float({ action = "toggle" })'
ask j/activewindow
ask 'dispatch hl.dsp.window.float({ action = "toggle" })'

why "Alt+Tab."
ask 'dispatch hl.dsp.window.cycle_next()'
ask 'dispatch hl.dsp.window.cycle_next({ next = false })'
ask 'dispatch hl.dsp.window.bring_to_top()'

why "Super+J, Super+Equal and Super+G."
ask 'dispatch hl.dsp.layout("togglesplit")'
ask j/clients
ask 'dispatch hl.dsp.layout("togglesplit")'
ask 'dispatch hl.dsp.window.resize({ x = 100, y = 0, relative = true })'
ask j/clients
ask 'dispatch hl.dsp.window.resize({ x = -100, y = 0, relative = true })'
ask 'dispatch hl.dsp.group.toggle()'
ask j/activewindow
ask 'dispatch hl.dsp.group.toggle()'

why "The scratchpad: Super+Alt+S puts the window there, Super+S shows it and hides it."
ask 'dispatch hl.dsp.window.move({ workspace = "special:scratchpad", follow = false })'
ask 'dispatch hl.dsp.workspace.toggle_special("scratchpad")'
ask j/monitors
ask j/workspaces
ask j/activeworkspace
ask j/activewindow
ask 'dispatch hl.dsp.workspace.toggle_special("scratchpad")'
ask j/activewindow
why "With the scratchpad showing, a switch to workspace 2 hides it."
ask 'dispatch hl.dsp.workspace.toggle_special("scratchpad")'
ask 'dispatch o.workspaces.focus(2)'
ask 'dispatch o.workspaces.focus(1)'
ask "dispatch hl.dsp.window.move({ workspace = \"1\", window = \"address:$b\" })"

why "The Quake console, empty: Omarchy starts its agent, which is not here."
ask 'dispatch hl.dsp.workspace.toggle_special("qconsole")'
ask j/workspaces
ask 'dispatch hl.dsp.workspace.toggle_special("qconsole")'

why "Shell: services/remote-session/Service.qml"
ask 'eval omarchy_closed_capture_owners = omarchy_closed_capture_owners or {}; if not omarchy_closed_capture_owners["1797976329018-sypnxf1bvr7hb6i5h607c"] then omarchy_capture_owner = "1797976329018-sypnxf1bvr7hb6i5h607c"; hl.window_rule({ name = "omarchy-remote-screen-share", match = { class = ".*" }, no_screen_share = false, enabled = false }); end'
ask 'eval omarchy_closed_capture_owners = omarchy_closed_capture_owners or {}; omarchy_closed_capture_owners["1797976329018-sypnxf1bvr7hb6i5h607c"] = true; if omarchy_capture_owner == "1797976329018-sypnxf1bvr7hb6i5h607c" then hl.window_rule({ name = "omarchy-remote-screen-share", match = { class = ".*" }, no_screen_share = false, enabled = false }); end'
why "The keyboard layout widget."
ask 'switchxkblayout all 0'
ask 'switchxkblayout nokeyboard 1'

why "What is wrong is answered, and how."
ask 'dispatch workspace 2'
why "Nothing moved. Asked again the way that works, for a stand-in that did move."
ask 'dispatch hl.dsp.focus({ workspace = "1" })'
ask "dispatch hl.dsp.focus({ window = \"address:$b\" })"
why "More that is wrong."
ask 'dispatch focuswindow address:0x5e00000000ff'
ask 'dispatch nonsense'
ask 'dispatch hl.dsp.nope()'
ask 'dispatch hl.dsp.focus('
ask 'dispatch hl.dsp.focus({ nope = 1 })'
ask 'dispatch'
ask 'eval return 1'
ask 'eval error("boom")'
ask 'eval this is not lua'
ask 'keyword general:gaps_in 5'
ask 'seterror disable'
ask 'nonsense'
ask 'j/nonsense'
ask 'j/plugin list'
ask 'j/configerrors'
ask 'configerrors'
ask 'cursorpos'
ask 'j/cursorpos'
ask 'j/activewindow extra words'
ask 'clients'
ask 'activewindow'
ask 'workspaces'
ask 'monitors'
ask 'j/monitors all'

why "Reload."
ask reload

why "The dock closes both windows."
ask "dispatch hl.dsp.window.close({ window = \"address:$b\" })"
ask j/activewindow
ask "dispatch hl.dsp.window.close({ window = \"address:$a\" })"
ask j/activewindow
ask j/clients
ask j/workspaces

begin hyprctl.txt "What Omarchy's scripts get from hyprctl, and the exit codes they branch on."
ctl dispatch 'hl.dsp.focus({ workspace = "2" })'
ctl dispatch 'hl.dsp.focus({ workspace = "1" })'
ctl dispatch 'hl.dsp.focus({ window = "address:0x5e00000000ff" })'
ctl dispatch workspace 1
ctl dispatch 'hl.dsp.nope()'
ctl eval 'error("boom")'
ctl eval 'return 1'
ctl nonsense
ctl -j getoption no:such_option
ctl hyprsunset temperature
ctl hyprsunset temperature 4000
ctl hyprsunset identity
ctl keyword cursor:invisible false
ctl -j activewindow
ctl -j --batch 'getoption decoration:rounding ; getoption animations:enabled'
ctl --batch 'j/getoption input:kb_layout ; j/getoption input:kb_variant'

begin keys.txt "Keys, from a keyboard, on the same config. One new window, on workspace 1."
open third Alacritty "~"
key "SUPER + code:11 (2)" 64 3
key "SUPER + code:10 (1)" 64 2
key "SUPER + SHIFT + code:11 (2)" 65 3
key "SUPER + SHIFT + ALT + code:10 (1)" 73 2
key "SUPER + code:10 (1)" 64 2
key "SUPER + S" 64 31
key "SUPER + S" 64 31
key "SUPER + F" 64 33
key "SUPER + F" 64 33
why "Reaches the shell as a global shortcut, over Wayland. There is no shell here."
key "SUPER + SPACE" 64 57
key "SUPER + W" 64 17
ask 'j/devices'
