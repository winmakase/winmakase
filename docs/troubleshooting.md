# When something is wrong

To get the ordinary Windows desktop back, press **Ctrl+Alt+Shift+Backspace**. If that doesn't work, press **Ctrl+Esc** and choose **Stop Winmakase** in Start, or type `winmakase stop` in an ordinary terminal. [When each way out works](install.md#the-panic-keys).

Run `winmakase status` for the current session and file locations. Run `winmakase check` for startup checks and permissions. If the command isn't on PATH, [run it from the program folder](install.md#install).

## The first start is slow

The first start after setup or an update can take longer while the desktop loads. If startup fails, read the message, run `winmakase check` and try again. If you added plugins, stop the session and run `winmakase start --without-plugins`. This disables added plugins. If it still fails, [inspect the logs](#collect-the-logs).

## The bar is missing on a monitor

1. Leave full screen with **Win+F** if a window is covering the bar.
2. If you hid the bar, press **Win+Shift+Space** to toggle it.
3. After switching displays, wait for Windows to detect them. Run `winmakase monitors` while the session is up. Check for `disabled = true` in `%LOCALAPPDATA%\Winmakase\home\.config\hypr\monitors.lua`.
4. To restart the shell, try `omarchy restart shell`. If you need to restart the whole session, save your work and run `winmakase stop`, then `winmakase start`.

## Keys do nothing

- Click an ordinary window first. [Administrator windows](administrator-programs.md) can block most shortcuts.
- If the Windows key still opens Start instead of your apps outside a game, stop and restart Winmakase. Windows can disable the keyboard handler.
- After the first start, run `winmakase keys SUPER+W`, substituting the shortcut you want to check. Look at the active bindings and any errors. [How to change a binding](keys-on-windows.md#change-one-of-them).

## A KVM switch or a dock

A switch can temporarily remove your displays or substitute another one. Connect the real screens before a restart or update if possible. If a window reappears on the wrong screen, check [the list of current and remembered displays](kvm-and-docks.md#find-the-screen) before changing any rules.

## It will not start

| Message | What to try |
|---|---|
| Another window manager is running | Close GlazeWM, komorebi or FancyWM. |
| The terminal runs as administrator | Open an ordinary terminal. |
| This copy isn't set up | If you unpacked a ZIP, run `.\winmakase.exe setup` in that folder. |
| Someone else can change the programs or settings | Check the reported folder and its permissions. Run setup again from a copy you trust, then repeat `winmakase check`. |

## Something was left behind

After a crash, try starting Winmakase once and stopping it normally. Check the taskbar, Do Not Disturb, window borders and app colors. If recovery is incomplete, read the stop message. Windows may retry taskbar or notification recovery at your next sign-in. Save your work before signing out.

## Collect the logs

1. Run `winmakase report` in an ordinary terminal. It prepares local copies and prints their names and the staging folder. **It sends nothing.**
2. Leave the prompt open. Inspect those files, especially `session.toml`, its comments and any paths in logs. [What the report includes](PRIVACY.md#before-sharing-a-screen-or-report).
3. Answer **N** to cancel. Winmakase tries to remove the staged copies. Answer **Y** to create a ZIP in the data folder. It prints the path.
4. Open the ZIP and check the contents again. Share only what you're comfortable making available to the recipient. Delete the ZIP when you're finished.

The original logs normally live under `%LOCALAPPDATA%\Winmakase` in `logs`, `run\hypr\winmakase` and `home\.local\state\winmakase\logs`. Keep raw shell logs and crash dumps private. They can contain personal content.
