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
- **Hold Win and drag with the right mouse button to resize.** This moves the split between tiles or resizes a floating window from the nearest corner. A window that refuses a smaller size can overlap a neighbor. You can also [resize with keys](keys.md#windows).
- **Window frames.** The frame keeps its color with **Window Opacity → Glassy**. While you drag a window or resize a split, Windows draws its own thin line and it fades with the window. Set `frame = false` under `[windows]` in `config.toml` to use that line throughout. Windows keeps its shadows. An inactive floating window’s frame can disappear where it crosses another floating window. If Windows prevents placement of the active frame, its window has no line for that turn. Apps can ignore requests for square corners. The rounded corner radius at 200% scale is unmeasured. A forced exit can leave a window without a border until Winmakase restarts or you run `--give-back`.
- **Window Opacity → Glassy** blurs the wallpaper under transparent tiles. Gaps stay sharp. Floating, pinned and scratchpad windows stay solid until you switch back to Transparent. With Hyprland’s blur off, Glassy only changes opacity. Tiles show the unblurred wallpaper while you resize a split, when Noren can’t read the picture, or when you set `frame = false`. Fullscreen windows have no blur. When every processor is busy, the blur can take up to a minute to appear after you choose Glassy and several seconds after a wallpaper change. Tiles show the unblurred wallpaper until then.
- **Standard title bars follow the theme.** Explorer folders keep their own colors so the new-tab button stays visible. High contrast takes priority. Some apps draw their own bars. A normal stop restores Windows colors on the windows Winmakase changed. A forced exit loses that list and can leave the last colors in place. Restart with app colors enabled to recolor open windows. Running `--give-back` resets all eligible title bars to Windows defaults, including custom colors an app set itself.
- **Git Bash keeps its own opacity.** Set it in mintty’s Options.
- **Missing monitors can change the layout.** A minimized window can reappear or a workspace can move when restarting with screens disconnected. [KVM switches and docks](kvm-and-docks.md).

## Keys and apps

- **App colours** follow the theme by default. Set `theme_apps = false` in [session.toml](install.md) and restart Winmakase to return to your own settings. The shell, wallpaper and window outlines still change.
- **VS Code and Cursor** use a local **Winmakase** colour theme in an existing default profile. If you already chose a theme called Omarchy, select Winmakase to follow the desk. Your own colour overrides still apply. Pick another theme to stop following. Turning off app colours restores the earlier name if Winmakase is still selected. [Settings sync can carry that choice](PRIVACY.md).
- If Settings Sync sends the Winmakase name to a PC without the theme, VS Code keeps its current colours until restart, then uses a built-in theme without syncing that fallback to your other PCs.
- **Obsidian** — Open your local vault and go to **Settings → Appearance**.
  Under **[Themes](https://obsidian.md/help/settings#Themes)**, choose **Winmakase** from the dropdown that shows your current theme. Do this once per vault. Winmakase is installed locally and does not appear in the gallery. The gallery’s Omarchy is a separate theme.
  Winmakase updates the theme files even in closed vaults. Turning app colours off removes unchanged files and leaves your selection alone.
- **Claude Code** needs an existing local config folder. Choose Omarchy in [`/theme`](https://code.claude.com/docs/en/terminal-config#create-a-custom-theme) yourself. An ordinary stop keeps the theme. Turning app colours off or uninstalling removes the file only if it is still ours. Choose a built-in theme if you want to change your saved selection.
- **Alacritty** gets a colours-only `omarchy.toml` in an existing `%APPDATA%/alacritty` folder. Add `general.import = ["omarchy.toml"]` once at the top of `alacritty.toml`, or add the file to your [existing import list](https://alacritty.org/config-alacritty.html). Your explicit colours win. Reopen Alacritty if live reload is off. Disabling app colours or removing Winmakase removes its unchanged file. Alacritty skips missing imports.
- **muxel** needs build 81 or newer, `muxel.exe` on PATH and Outside control allowed, even when closed. Missing installations and older clients are skipped quietly. Pick a theme in Settings to stop following. Turn app colours off and on to follow again. Winmakase leaves other local overrides alone. If cleanup is refused, allow Outside control and run `muxel ctl theme --clear` to return to your saved theme.
- **Windows Terminal** uses the existing stable Store settings file. Its default scheme and tab strip stay themed after an ordinary stop. Profiles with their own scheme keep it. Windows' light or dark app mode goes back on stop. Close conflicting settings editors before disabling app colours or uninstalling. Winmakase skips invalid files, competing saves and existing schemes or themes named `Winmakase`.
- **Windows controls** use shades of the accent. Classic text selection and focus rings can keep their system colours. Winmakase skips the accent in high contrast and leaves Start, taskbar and title bar switches alone. Windows can mirror the accent to captions. An ordinary stop restores each Windows colour value that still matches. After an interrupted session, a later stop can finish the return.

- **Super means the Windows key only.** By default Alt+Tab cycles through this workspace and the console opens a terminal. [Change either setting](keys-on-windows.md#settings).
- **Wait for focus before typing.** The first letters can reach the previous window or be dropped. If the Windows key opens Start instead of your apps, [check the keyboard handler](troubleshooting.md#keys-do-nothing).
- **Clipboard history and emoji.** Your pick goes into the window you were using. If another window takes the keyboard at that instant, some or all of the pick can land there. In a test that made another window take the keyboard right after the pick 200 times, it happened twice. Winmakase sends only the selected text or characters and never adds Enter. If it sees the switch in time, it types nothing and shows a card. A pick from clipboard history stays on the clipboard.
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
