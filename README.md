# Winmakase

Winmakase tiles windows on Windows 11 x64. It runs [Omarchy](https://omarchy.org)'s bar, menu and themes with a Windows window manager. Each monitor starts with ten workspace numbers. Dialogs and floating windows can overlap the tiles.

## Install

Close other tiling window managers. If you use Narrator, Magnifier or color filters, [check which shortcuts change](docs/keys-on-windows.md#settings) first.

**Check your Windows lock settings.** Winmakase sets no idle timer. Press **Win+L** to lock the PC when you step away.

If you have the Windows installer, open the file ending in `-setup.exe` from your ordinary account. The developer signs it in his own name. [Installation details and ZIP instructions](docs/install.md).

Offline, Windows may say **“SmartScreen can't be reached right now”** because it couldn't check the file. If you're unsure where it came from or who signed it, choose **Don't Run**.

Review the checkboxes on the first page. By default, Winmakase saves up to 500 clipboard items on disk, requests your approximate location and weather online, and turns on Windows Do Not Disturb while it runs. **Clipboard history can save passwords copied as plain text.** Uncheck any features you don't want. [What goes online or stays on disk](docs/PRIVACY.md).

Leave **Start Winmakase when I sign in to Windows** unchecked while you try it. Choose **Install**. With **Start Winmakase now** checked, **Finish** starts the desktop.

## The way back to plain Windows

Press **Ctrl+Alt+Shift+Backspace** to stop Winmakase. If another app has that shortcut, use **Ctrl+Esc** to open Start and choose **Stop Winmakase**. If you kept **Have winmakase in every terminal** checked, you can also run `winmakase stop` in a new terminal. [Other ways out and recovery](docs/install.md#the-panic-keys).

To start again, choose **Start Winmakase** in Start.

## First start

Wait for the Omarchy logo to clear. Read the **Winmakase is running** message and choose **Close**. The Windows taskbar normally hides.

Press **Win+K** to look up a shortcut or **Win+Space** for the menu. Press **Esc** to close either. In the guide, **Super** means the Windows key and **Return** means Enter.

1. Press **Win+2** to switch to workspace 2. Press **Win+Enter** for a terminal. Wait for it to open, then press **Win+Enter** again. Two separate windows tile automatically. If your terminal opens tabs instead, use its New Window command.
2. Press **Win+3**, then **Win+Shift+Enter** to open your browser. You may see its first-run setup. **Win+2** takes you back to workspace 2.
3. Press **Win+Ctrl+T** for themes. Choose one with **Left** or **Right**, then press **Enter**.
4. Hold **Win** and press the key below **Esc** on a US keyboard to show or hide the drop-down terminal.

**Check focus after Alt+Tab.** It normally cycles windows on this workspace, but it can also select an [administrator window](docs/administrator-programs.md). That window can receive your next shortcut as input. Click an ordinary window to get Winmakase's keys back.

## Uninstall

Removal deletes `session.toml` even if you keep your themes. [Back up any session preferences you want to keep](docs/install.md#remove) first.

If you used the installer, stop Winmakase and open **Settings → Apps → Installed apps**. Find **Winmakase**, choose **Uninstall** from its **…** menu and confirm. Choose **Yes** to remove the program. To keep your themes and personal configuration, choose **No** when asked whether to delete them too.

## Guides

- [Try two windows on an empty workspace](docs/living-in-it.md)
- [Learn the keys](docs/keys.md) and [see which Windows shortcuts change](docs/keys-on-windows.md)
- [Compare the Windows and Linux desktops](docs/limits.md)
- [See what changes on your PC](docs/install.md#what-it-changes-on-your-pc)
- [Troubleshoot a missing bar, shortcuts or displays](docs/troubleshooting.md)

## Source and credits

For a source checkout with Rust and the Windows build tools, run `cargo build --workspace --locked` and `cargo test --workspace --locked` from the repository root. See the [build instructions](CLAUDE.md#build-and-check) and [testing guidance](CLAUDE.md#keep-tests-rich-fast-and-correct) for the Rust workspace. The desktop also needs the [packaged components](docs/components.md).

Winmakase uses [Omarchy](https://github.com/omacom/omarchy) and [Quickshell](https://quickshell.org) with changes to [ShawnChiu's Windows port](https://github.com/ShawnChiu/quickshell-windows). Omarchy targets [Hyprland](https://hypr.land). Winmakase supplies the window management interface on Windows and is independent of the Omarchy project.

Winmakase uses the [MIT license](LICENSE). Bundled software keeps its own licenses.
