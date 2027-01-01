# Keys

**Super means the Windows key only**, written as Win here. Tap Win to open your apps outside a game. **Ctrl+Esc** opens Start. **Win+L** locks the PC. Windows controls automatic locking. Winmakase sets no timer.

Some shortcuts temporarily release Ctrl, Shift or Alt to send a different shortcut to Windows. For example, Win+Ctrl+Alt+Z sends Win+Esc to close Magnifier. You can keep holding Ctrl for the next shortcut while Win stays down. Once you release Win, press Ctrl again for the next shortcut. The same goes for Shift and Alt.

To stop Winmakase, press **Ctrl+Alt+Shift+Backspace**. If another program has that shortcut, choose **Stop Winmakase** in Start. [All the ways out](install.md#the-panic-keys).

## Start here

| What you want | Default shortcut |
|---|---|
| Search the menu | Win+Space, then type |
| Find an app | Win alone or Win+Alt+Space |
| Search shortcuts by what they do on Windows | Win+K |
| Open a terminal | Win+Enter |
| Show or hide the drop-down console | Win and the key below Esc on a US keyboard. An empty console starts a terminal. |
| Request your browser | Win+Shift+Enter |
| Open the file manager | Win+Shift+F |
| Open the system menu | Win+Esc |
| Cycle windows on this workspace | Alt+Tab or Alt+Shift+Tab |

## Windows

| Action | Keys |
|---|---|
| Focus a neighbor | Win+arrow |
| Swap with a neighbor | Win+Shift+arrow |
| Close the focused window | Win+W or Win+Q |
| Toggle full screen over the bar | Win+F |
| Toggle maximized size below the bar | Win+Alt+F |
| Float a window or tile it again | Win+T |
| Move a tile | Drag its title bar or hold Win and drag with the left mouse button |
| Turn the split between windows | Win+J |
| Change width | Win+minus or Win+equals |
| Change height | Win+Shift+minus or Win+Shift+equals |
| Minimize to the dock | Win+M |

**Hold Win and drag with the right mouse button to resize.** This moves the split between tiles or resizes a floating window from the nearest corner.

For smaller resize steps with the keys add Alt. For larger steps add Ctrl. To find the dock when it's hidden, move the pointer to the bottom edge.

## Workspaces

| Action | Keys |
|---|---|
| Choose a workspace on this monitor | Win+1 through Win+0, where 0 means 10 |
| Move a window and follow it | Win+Shift+number |
| Send a window and stay here | Win+Shift+Alt+number |
| Next or previous workspace | Win+Tab or Win+Shift+Tab |
| Return to the previous selection | Win+Ctrl+Tab |
| Send a window to the scratchpad | Win+Alt+S |
| Show or hide the scratchpad over your work | Win+S |

## Monitors

| Action | Keys |
|---|---|
| Focus the next monitor | Ctrl+Alt+Tab |
| Send the window to a neighboring monitor | Win+Shift+Ctrl+arrow |
| Move the whole workspace there | Win+Shift+Alt+arrow |

See [Monitors and workspaces](living-in-it.md#monitors-and-workspaces) for numbering.

## Text and pictures

| Action | Keys |
|---|---|
| Copy, cut, paste, select all | Win+C, Win+X, Win+V, Win+A |
| Open clipboard history | Win+Ctrl+V |
| Choose an emoji | Win+Ctrl+E |
| Open the capture menu | Win+Ctrl+C |
| Ask Windows to capture a screenshot | Win+Ctrl+Alt+C |
| Request text recognition from the screen | Win+Ctrl+Print Screen |
| Pick a color | Win+Print Screen |

Text recognition needs a supported Windows OCR language. Check the result before using it, especially for code or addresses. To record, try **Alt+Print Screen** if another app hasn't claimed it. Stop the recording in Windows' recorder. Pressing the same shortcut again doesn't stop it.

## Looks and panels

| Action | Keys |
|---|---|
| Choose theme or wallpaper | Win+Ctrl+T or Win+Ctrl+Space |
| Toggle the bar | Win+Shift+Space |
| Audio, network or Bluetooth | Win+Ctrl+A, Win+Ctrl+N or Win+Ctrl+B |
| View displays | Win+Ctrl+D. Use Windows settings to change them. |
| Dismiss all notifications | Win+Shift+comma |
| Read notification history | Win+Shift+Alt+comma |
| Toggle Omarchy notification silencing | Win+Ctrl+Alt+comma |

## What is different on Windows

**Alt+Tab** uses Omarchy's switcher by default, without thumbnails. To use the Windows switcher instead, [change the setting](keys-on-windows.md#settings).

| Windows habit | Here | Alternative |
|---|---|---|
| Win+Shift+S for clipping | Maps shortcut, normally Google Maps or Amap in the China region | Win+Ctrl+Alt+C |
| Win+V for history | Paste | Win+Ctrl+V |
| Win+Tab for Task View | Next workspace | [Choose which shortcuts Windows keeps](keys-on-windows.md#settings) |
| Win+arrow for snapping | Focus a neighbor | Win+Shift+arrow swaps tiles |
| Win+Z for Snap layouts | Nothing | [Give Win+Z back to Windows](keys-on-windows.md#settings) |
| Win+I for Settings | Switch input language | Open Settings from Start |

Win+L stays with Windows. Win+Alt+L switches the workspace between tiling and floating. Scrolling, window groups, voice typing, Share and Transcode are unavailable. [Known limits](limits.md) covers the differences.

## If a key does not arrive

After the first start, run `winmakase keys SUPER+W` in a terminal with Winmakase on PATH. Replace `SUPER+W` with your shortcut. Run `winmakase keys` for the current bindings and errors. [If all shortcuts stop working](troubleshooting.md#keys-do-nothing).

## Your own keys

Edit `%LOCALAPPDATA%\Winmakase\home\.config\hypr\bindings.lua`. For example, to bind F9 with Super to the text capture command, add this line.

    o.bind("SUPER + F9", "Text from the screen", "omarchy-capture-text")

Save the file, then check `winmakase keys SUPER+F9`. Delete the line to undo it. [Keys on Windows](keys-on-windows.md) explains precedence and how scripts behave.
