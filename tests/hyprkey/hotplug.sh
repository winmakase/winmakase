# A monitor goes and comes back, as with a KVM. record.sh reads this.
# winmakase-hypr can't be asked for it: its pretend monitors stay put.

begin hotplug.txt "Two monitors, two windows on the first: Alacritty, then chrome, which has the focus."
why "Super+Shift+Ctrl+Right sends chrome to the other monitor, which then goes."
ask 'dispatch o.workspaces.move_window_to_monitor("r")'
ask 'output remove KEY-2'
ask j/monitors
ask j/workspaces
ask j/clients
why "It comes back."
ask 'output create headless KEY-2'
ask j/monitors
ask j/workspaces
ask j/clients
why "Both go."
ask 'output remove KEY-2'
ask 'output remove KEY-1'
ask j/monitors
ask j/activeworkspace
ask j/activewindow
why "The first comes back, then the second."
ask 'output create headless KEY-1'
ask j/monitors
ask j/workspaces
ask 'output create headless KEY-2'
ask j/workspaces
ask j/clients
