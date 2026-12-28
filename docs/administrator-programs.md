# Programs that run as administrator

An installer, Registry Editor or a terminal opened with **Run as administrator** may have more privileges than Winmakase. Winmakase itself refuses to start from an elevated terminal. Programs launched through it would otherwise inherit those privileges.

## What you'll notice

Winmakase can't tile or hide the elevated window. It may stay visible as you change workspaces. While it's in front, ordinary Winmakase shortcuts and **Left Ctrl+Space+Escape** can stop working. Windows or the elevated program may handle a shortcut instead. Click an ordinary window to get Winmakase's keys back.

## If you have to get out

**Ctrl+Alt+Shift+Backspace** uses a separate Windows registration. It works over an elevated app when registration succeeded. If another program took that shortcut, Winmakase warns you at startup and leaves the taskbar visible.

Press **Ctrl+Esc**, then choose **Stop Winmakase** in Start. You can also run `winmakase stop` in an ordinary terminal. [More ways out](install.md#the-panic-keys).

## Is that what happened to me?

Check `%LOCALAPPDATA%\Winmakase\run\hypr\winmakase\hyprland.log` in a default installation. Look for `runs as administrator` and the program name. Winmakase warns when it sees an elevated window in front and can suppress repeated warnings. The log isn't a list of every administrator program you opened.
