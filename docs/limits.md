# Known limits

If you're coming from Omarchy on Linux, check these differences first.

## Locking and privacy

Windows also controls the screensaver and when the display turns off. Choose **Trigger → Toggle → Screen Saver** in the menu to open the Windows screensaver dialog. **System → Lock** locks the PC.

**Windows controls the lock screen and its timer.** Winmakase sets no timeout. A five-minute value in an Omarchy file won't lock your PC. **Win+L** locks it now. Stay Awake requests that Windows stay awake. Allow Sleep releases that request.

Screen-sharing rules that would exclude a window on Linux don't protect it here. Check what you're sharing, including any password manager windows. [Privacy and local history](PRIVACY.md).

We haven't verified Winmakase with Smart App Control on, so if it blocks a file, leave protection on and tell us the file name and your Winmakase version.

## Programs that run as administrator

Winmakase can't tile or hide an elevated window. It can stay visible across workspaces and block normal shortcuts while focused. **Alt+Tab goes to it as to any other window.** Click an ordinary window to get Winmakase's keys back. The separate **Ctrl+Alt+Shift+Backspace** stop shortcut can still work [if registered](administrator-programs.md).

## Windows and tiling

**Click a window to give it the keyboard.** Omarchy normally moves focus with the pointer. Winmakase keeps it with your selection so you can move toward another window before pressing Ctrl+C. Click the destination, then press Ctrl+V. Win+Space still opens on the monitor under the pointer, and interactive bar popups can take the keyboard on hover.

To restore Omarchy's behavior, add this line to `~/.config/hypr/input.lua` and save. With automatic reload enabled, it takes effect within a few seconds.

```lua
hl.config({ input = { follow_mouse = 1 } })
```

Remove the line to return to click-to-focus. Winmakase treats modes 2 and 3 like 0.

- **No window groups or title-bar removal in v1.** Full screen can cover the bar while leaving the app's own title bar visible. Full screen inside a tile is unavailable.
- **No scrolling layout.** Win+Alt+L switches the workspace between tiling and floating. Use Win+T to float individual windows.
- **Click a dialog before typing** if something minimized its parent window. The window can reappear with focus in the wrong place.
- **A minimize button that a program draws below the top of its window does nothing.** The window comes up again. Win+M puts it in the dock.
- **A window that is always on top is seen on every workspace,** and so is a tool window that its program keeps on top.
- **No resizing with Win and the right mouse button.** The app can receive the click. [Resize with keys](keys.md#windows). A window that refuses a smaller size can overlap a neighbor.
- **Windows draws the border.** Apps with their own frames can ignore border colors and requests for square corners. Theme animations, blur and shadows don't carry over to window management.
- **Missing monitors can change the layout.** A minimized window can reappear or a workspace can move when restarting with screens disconnected. [KVM switches and docks](kvm-and-docks.md).

## Keys and apps

- **Super means the Windows key only.** By default Alt+Tab cycles through this workspace and the console opens a terminal. [Change either setting](keys-on-windows.md#settings).
- **Wait for focus before typing.** The first letters can reach the previous window or be dropped. If the Windows key opens Start instead of your apps, [check the keyboard handler](troubleshooting.md#keys-do-nothing).
- **If a Windows panel stays open after you switch workspaces,** pressing Enter on a notification for a window on another workspace can leave you where you are. Click the notification instead.
- **No app installation in v1.** Install opens Microsoft Store and Remove opens Windows' installed apps. A shortcut to an app or site needs an available program or browser. Winmakase won't fetch a missing one for you.
- Closing Winmakase can interrupt a script running in its own Bash. [Run long jobs separately](keys-on-windows.md#bind-a-script-of-your-own).

## Panels and commands

| Feature | What to expect |
|---|---|
| Tray icons after an Explorer crash | When Explorer restarts, your tray icons can stay in the Windows tray. Run `winmakase stop`, then `winmakase start` to bring them back to the bar. |
| Display | Display changes open Windows settings. Use that page for layout, scale, resolution, refresh, rotation and mirroring. |
| Brightness and night light | The slider in the monitor panel sets a laptop's own screen, and no other. Use Windows for night light. |
| Wi-Fi and DNS | Use Windows for DNS and for hotel or guest network sign-in if the panel doesn't offer it. |
| Capture | Screenshot and recording requests go to Windows. Stop recordings in the recorder even if the bar shows none in progress. No webcam overlay. |
| Reminders | The keys open Windows Clock. The terminal command reports that it didn't set a reminder. |
| Zoom | Win+Ctrl+Z opens Windows Magnifier. Win+Ctrl+Alt+Z closes it. |
| Voice typing, Share and Transcode | These Omarchy actions are unavailable. |
| Clipboard | Closely spaced copies can leave only the last entry. History covers text and pictures, not files copied in Explorer. |
| Touchpad and keyboard | Configure gestures, repeat, pointer acceleration and layouts in Windows. Win+I can switch installed input languages. |

Check [what changes on your PC](install.md#what-it-changes-on-your-pc) before enabling automatic startup.
