# Living in it

If you've never used a tiling desktop, try two windows on a quiet workspace first. **Super is the Windows key only.** To stop Winmakase, press **Ctrl+Alt+Shift+Backspace** or choose **Stop Winmakase** in Start with **Ctrl+Esc**. [If a shortcut doesn't work](install.md#the-panic-keys).

## Your first session

Winmakase can take in windows that were already open. It divides the available space among tiles. Dialogs, floating windows and apps that insist on a minimum size can overlap them.

1. Press **Super+Space** to open the menu. Try typing a search, then press **Esc**.
2. Press **Super+1**. If workspace 1 already has windows, choose an unused number and use that number for the rest of this exercise.
3. Press **Super+Enter** twice. If your terminal opens two separate windows, they'll share the workspace. A terminal configured to open tabs may reuse the first window.
4. Use **Super+Left** and **Super+Right** to move between the tiles. **Alt+Tab** cycles through the windows on this workspace by default. Check which window has focus before typing.
5. Pick a different workspace with **Super+2** or another free number. **Super+Shift+Enter** requests your browser. Go back with **Super** and the first number.
6. Check which terminal is active before pressing **Super+W** to close it. **Super+K** shows your shortcuts.

Tap Super or press **Super+Alt+Space** to search for another app. For a terminal you can show and hide, hold Super and press the key below Esc on a US keyboard. That's the drop-down console.

## Things that surprise people

- **The Windows taskbar usually hides.** Press Ctrl+Esc for Start. To keep the taskbar next time, run `winmakase taskbar leave`.
- **Windows may show Do Not Disturb.** Winmakase requests it by default to avoid duplicate banners. To leave Windows banners alone next time, run `winmakase banners leave`. [How notifications work](install.md#what-it-changes-on-your-pc).
- **Drag a tile by its title bar** or hold Super and drag anywhere in it with the left mouse button. Drop over another tile to split the space. To position a window by hand, press **Super+T** to float it. Press again to tile it.
- **Super+M minimizes to the dock.** Move the pointer to the bottom edge to reveal the dock. Click the app's icon to return to it.
- **Lock the PC with Super+L.** If you're used to an automatic lock after five minutes, check Windows settings before relying on it. Winmakase sets no timer.

## Your first week

Try keeping mail on workspace 1 and your browser on 2. Use **Super+Shift+number** to take the active window with you. Add **Alt** to send it while staying where you are. **Super+Shift+arrow** swaps tiles. **Super+J** changes the direction of a split.

Send a notes window to the scratchpad with **Super+Alt+S**. Toggle it over your work with **Super+S**.

When you're ready to start automatically at sign-in, run `winmakase autostart on`. [Install, update, remove](install.md) explains how to undo it.

## Monitors and workspaces

Each monitor normally gets a block of ten workspaces. Super+3 selects the third one on the focused monitor. Internally the blocks are numbered 1–10, 11–20 and so on. A moved workspace can take another number.

| Action | Shortcut |
|---|---|
| Focus the next monitor | Ctrl+Alt+Tab |
| Send a window to the monitor on the right | Super+Shift+Ctrl+Right |
| Move the workspace to the monitor on the right | Super+Shift+Alt+Right |

When a screen disappears, its workspaces can move to another display. Winmakase uses the monitor description and saved assignments to match returning screens. Identical descriptions and restarts with missing screens can change the result. [KVM switches and docks](kvm-and-docks.md) explains how to check.

## Themes and wallpapers

**Super+Ctrl+T** opens the theme picker. **Super+Ctrl+Space** opens the wallpaper picker. The package includes 24 Omarchy themes. Themes affect the bar, menu, cards and supported window borders. They can also change Windows' light or dark preference for apps. An app may follow that preference or keep its own colors.

Windows controls use the desk accent until you stop Winmakase. Windows Backup can sync that color to other PCs. Windows Terminal uses the desk colors for its default profile settings and tab strip. It keeps those colors when you stop Winmakase. Set `theme_apps = false` in [session.toml](install.md) and restart Winmakase to return to your previous choices. See [app limits](limits.md#keys-and-apps).

Run `omarchy theme list` to see available themes. To add a theme from a repository, use `omarchy theme install <URL>` with the actual public HTTPS repository URL. Repository actions need Git. Use `omarchy theme update` to check installed themes for changes or `omarchy theme remove <name>` to remove one you added.

Repository themes are limited to data such as colors and pictures. **A local theme you explicitly trust can run commands as you.** Inspect its files before using `omarchy theme trust <name>`. Changing files that can run commands requires a fresh decision. Use `omarchy theme trust --forget <name>` to revoke trust.

## Plugins

Plugins can change the bar or menu. **A plugin can read your files and use the network.** Read its code before enabling it. Plugins that need Linux tools may not work here.

Use `omarchy plugin list` to find plugin IDs. Substitute the repository URL or plugin ID in these examples.

    omarchy plugin add <URL>
    omarchy plugin enable <id>
    omarchy plugin disable <id>
    omarchy plugin update
    omarchy plugin remove <id>

Adding a plugin can offer to enable it immediately. If the desktop fails to load, stop Winmakase and run `winmakase start --without-plugins` to turn off added plugins.

## Make it fit you

- Look under Setup in the menu for **default apps**. Browser selection opens Windows' default apps settings.
- [Add a binding](keys.md#your-own-keys) to make your own shortcut.
- **Super+U** toggles the hidden workspace for windows Winmakase can identify as a coding agent's. [When a window stays on your desktop](keys-on-windows.md#agent-windows).
