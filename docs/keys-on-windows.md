# Keys on Windows

**Super is the Windows key only.** This guide explains which shortcuts change and how to change them back. [Keys](keys.md) lists the everyday bindings.

## What changes about the Windows key

Tap Win to open your apps. During a full-screen game that tap is suppressed. Without the apps binding, or over an elevated window, you may get Windows Start. **Ctrl+Esc** opens Start directly.

| Keys | Default behavior in Winmakase |
|---|---|
| Win+A, C, X or V | Select all, copy, cut or paste. Use Win+Ctrl+V for clipboard history. |
| Win+I | Switch among installed input languages. Open Settings through Start. |
| Win+K, Win+Space | Shortcut list and menu |
| Win+M, Win+O, Win+T | Minimize to dock, float and pin, or toggle floating |
| Win+W or Win+Q | Close the focused window |
| Win+S, Win+U | Toggle the scratchpad or the hidden agent workspace |
| Win+1 through Win+0, Win+Tab | Choose a workspace or advance to the next one |
| Win+arrows, Win+Shift+arrows | Focus another window or swap tiles |
| Win+Shift+S | Request the region's maps shortcut. Use Win+Ctrl+Alt+C for screen clipping. |
| Win+Shift+T | Request Task Manager |
| Win+Ctrl+D | Show displays. Change arrangement, resolution and scaling in Windows settings. |
| Win+F | Toggle full screen. Winmakase leaves title bars intact. |
| Win+Ctrl+F | Shows a message about full screen inside a tile. Use Win+F instead. |
| Win+J, Win+Home | Turn the split or restore the saved width |
| Win+minus, Win+equals | Resize a tile. These keys usually control Magnifier in Windows. |
| Win+Esc | Open the system menu |
| Win+Print Screen, Win+Ctrl+C | Pick a color or open the capture menu |
| Win+comma | Act on the last notification |
| Win+N | Open Windows' notifications |
| Win+Z | Nothing. Snap layouts can take the keyboard even while snapping is off. |
| Win+slash, Win+Alt+slash, Win+Ctrl+Delete | Open Windows display settings |
| Win+Ctrl+Z, Win+Ctrl+Alt+Z | Zoom in with Windows Magnifier or exit it |
| Win+Ctrl+R, also with Alt or Shift | Open Windows Clock for timers and alarms |
| Win+Ctrl+H | Open Windows Settings |
| Win+Alt+Enter | Start tmux if installed, otherwise open a tab in the last Windows Terminal or launch a terminal |
| Win+Shift+Alt+M | Start cliamp if installed, otherwise request Spotify or its web page |
| Win+Shift+D | Start lazydocker if installed, otherwise request Docker Desktop |
| Win+Shift+A, Win+Shift+M | Request ChatGPT or music. These can open websites. |
| Win+Shift+number | Move the active window to a workspace and follow it |
| Win+Shift+Space, Win+Shift+Enter | Toggle the bar or request the browser |
| Copilot key | Open the Omarchy menu on keyboards that send the Copilot shortcut |
| Win+Ctrl+number, Win+Ctrl+Space | Select a bar panel by number or open the wallpaper picker |
| Win+Ctrl+Enter | Request Herdr, which requires a separate installation. Windows normally uses this shortcut for Narrator. |

Window groups aren't available in v1. The group shortcuts such as Win+Alt+number and Win+Ctrl+Left or Right can still take the key without moving anything. **Win+G** and **Win+Alt+G** stay with Windows by default, so Game Bar may respond.

If you rely on **Narrator, Magnifier or color filters**, [check the settings](#settings) before enabling automatic startup. You can stop Winmakase from Start.

## Keys that stay with Windows

- **Win+L** locks the PC. Windows owns the idle timer. **Win+Ctrl+I** controls a stay-awake request. Releasing it doesn't schedule a lock.
- **Ctrl+Alt+Delete** opens the Windows security screen. To request that all windows close, open **Win+Esc** and choose **Close All Windows**. Save your work first.
- Unbound shortcuts such as **Win+E**, **Win+R**, **Win+P** and **Win+period** pass through. **Win+D** shows the desktop by default. **Win+Alt+K** stays available to Windows for microphone control. **Ctrl+Space** stays available to apps.
- **Print Screen** goes to Windows or your capture program. **Alt+Print Screen** requests recording if no other program owns it. Stop recording in the recorder itself.
- Plain Play, Pause, Next, Previous and Calculator go to Windows. Omarchy handles volume and modified Play shortcuts. Windows and your hardware handle brightness keys and the power button.

## When a window runs as administrator

Click an ordinary window to restore keyboard handling. **Left Ctrl+Space+Escape** relies on that handler too. **Ctrl+Alt+Shift+Backspace** uses a separate Windows registration and works over an elevated app if registration succeeded. If unavailable, use **Stop Winmakase** in Start. [Why administrator windows behave differently](administrator-programs.md).

## Settings

Edit `%LOCALAPPDATA%\Winmakase\config.toml`. If a section already exists, add the setting under its heading instead of creating it twice. Use only the changes you want.

**Alt+Tab** defaults to `"omarchy"`, cycling on the current workspace without previews. **The console** defaults to `"terminal"`. Win plus the key below Esc on a US keyboard toggles it. To use the Windows switcher and keep the terminal, set the following.

    [keys]
    alt_tab = "windows"
    console = "terminal"

For the Omarchy agent picker, use `console = "agent"` instead. The setting applies when opening an empty console. Close its current program first. [Read about agent permissions](PRIVACY.md#what-goes-out-when-you-ask-for-it).

To return Snap layouts, screen clipping, Narrator, Magnifier and color filters to Windows, add entries for the ones you need.

    [keys.chords]
    "Super+Z" = "windows"
    "Super+Shift+S" = "windows"
    "Super+Ctrl+Return" = "windows"
    "Super+equal" = "windows"
    "Super+minus" = "windows"
    "Super+Escape" = "windows"
    "Super+Ctrl+C" = "windows"

You can choose `"omarchy"` instead, or remove the entry to restore the default. A personal Lua binding takes precedence. Windows reservations such as Win+L still apply.

### Agent windows

Winmakase tries to send windows it can trace to configured agent programs to `special:agent` without taking focus. Press **Win+U** to see them. A launcher that exits early, an app that reuses an existing window or a Windows Terminal window with your own tab can leave the window on your desktop. This rule doesn't protect private content.

Under `[agents]`, set `programs = []` to turn off this placement rule. The `env` list names agent environment variables to remove from programs Winmakase starts. It doesn't restrict access to files.

## Change one of them

Your bindings in `%LOCALAPPDATA%\Winmakase\home\.config\hypr\bindings.lua` load after the defaults. For example, to ask for text recognition instead of the normal Print Screen action, add this line.

    o.bind("PRINT", "Text from the screen", "omarchy-capture-text")

Save and check `winmakase keys PRINT`. Remove the line to undo it.

### A program with rules of its own

If you already have Alacritty and Neovim on PATH, you can ask for a floating editor on the scratchpad.

    o.bind("SUPER + F9", "Notes", hl.dsp.exec_cmd("alacritty -e nvim notes.md", { workspace = "special:scratchpad", float = true }))

Placement depends on identifying the first new window from that command. A script that exits before its child opens a window, or a program that reuses a running instance, can break the connection.

## Bind a script of your own

    o.bind("SUPER + F9", "Back up", "bash ~/back-up.sh")

Here `~` is Winmakase's home folder. Stopping the session can interrupt a script running in Winmakase's own Bash and the tools it starts. Run jobs that must finish independently in a separate terminal outside that environment.

## What you type right behind a Super key

Wait until you see the intended window take focus before typing, especially after launching a terminal or switching to a chat. Letters can reach the old window or be dropped if the menu can't get focus. Release Win and press it again after returning from the lock screen or an elevated window.

## See what is in force

After the first start, run `winmakase keys ALT+TAB` from a terminal with Winmakase on PATH. It loads the configuration without moving a window. `0 binds` means there's no active Winmakase binding for that combination. Without an argument, `winmakase keys` lists changed Windows shortcuts, bindings and errors. This shows what the shortcut requests. It can't tell you whether an external program is installed or will open successfully.
