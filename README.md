<p align="center">
  <img src="docs/banner.png" alt="Winmakase: Omarchy on Windows 11. The real shell. Your Windows apps.">
</p>

# Your Windows apps. Omarchy's desktop.

Winmakase runs [Omarchy](https://omarchy.org)'s real desktop shell on Windows 11 x64: its bar, launcher, menus, themes, panels and key bindings, paired with a quick tiling window manager over the native Windows apps you already use. It runs natively on plain Windows, with no WSL or virtual machine needed. Free, open source, one line to install, and one shortcut (`Ctrl+Alt+Shift+Backspace`) returns plain Windows.

## Install

Open PowerShell as your ordinary Windows user and run:

```powershell
irm https://winmakase.org/install.ps1 | iex
```

This checks for [Git for Windows](https://git-scm.com/) 2.42 or newer, downloads the latest installer from GitHub Releases, verifies the developer's signature, and opens the installer.

Prefer to download by hand? Grab the file ending in `-setup.exe` from [GitHub Releases](https://github.com/winmakase/winmakase/releases) and open it from your ordinary Windows account. The developer signs it in his own name. See [installation details and ZIP instructions](docs/install.md).

![Three ordinary Windows programs (Edge, PowerShell and Calculator) tiled under Omarchy's bar on Windows 11](docs/screenshot.png)

## Your first five minutes

Wait for the Omarchy logo to clear, read **Winmakase is running**, and choose **Close**. The Windows taskbar normally hides so Omarchy's bar takes the top. Everywhere in Omarchy's docs, **Super** means the Windows key and **Return** means Enter. Press **Esc** to close the menu.

1. Press **Win+Space** for the Omarchy menu, or **Win+K** to look up a shortcut. (Tap **Win** by itself to find and launch your Windows apps.)
2. Press **Win+2** to switch to workspace 2. Each monitor starts with ten numbered workspaces (`Win+1` through `Win+0`). Press **Win+Enter** for a terminal, wait for it to open, then press **Win+Enter** again. Two separate windows tile automatically. If your terminal opens a tab instead, use its New Window command.
3. Press **Win+3**, then **Win+Shift+Enter** to open your browser (you may see its first-run setup). **Win+2** takes you back to workspace 2.
4. Press **Win+Ctrl+T** for themes. Choose one with **Left** or **Right**, then press **Enter**.
5. Hold **Win** and press the key below **Esc** on a US keyboard to show or hide the drop-down terminal.

Because Winmakase runs Omarchy's real shell and reads its bindings, [The Omarchy Manual](https://omarchy.org/manual/) is your guide for everything that works the same ([navigation](https://omarchy.org/manual/navigation/), [hotkeys](https://omarchy.org/manual/hotkeys/), [themes](https://omarchy.org/manual/themes/)). For everything that differs on Windows, read [Keys on Windows](docs/keys-on-windows.md).

## Before you install and installer choices

- Close other tiling window managers and turn off FancyZones. If you use Narrator, Magnifier or color filters, [check which shortcuts change](docs/keys-on-windows.md#settings) first.
- **Check your Windows lock settings.** Winmakase sets no idle timer. Press **Win+L** to lock the PC when you step away.
- Offline, Windows may say **"SmartScreen can't be reached right now"** because it couldn't check the file. If you're unsure where it came from or who signed it, choose **Don't Run**.
- Review the checkboxes on the installer's first page. By default, Winmakase saves up to 500 clipboard items on disk, requests your approximate location and weather online, and turns on Windows Do Not Disturb while it runs. **Clipboard history can save passwords copied as plain text.** Uncheck any features you don't want. See [what goes online or stays on disk](docs/PRIVACY.md).
- Leave **Start Winmakase when I sign in to Windows** unchecked while you try it. Choose **Install**. With **Start Winmakase now** checked, **Finish** starts the desktop.

Dialogs and floating windows can overlap the tiles.

**Check focus after Alt+Tab.** It normally cycles windows on this workspace, but it can also select an [administrator window](docs/administrator-programs.md). That window can receive your next shortcut as input. Click an ordinary window to get Winmakase's keys back.

## The way back to plain Windows

Press **Ctrl+Alt+Shift+Backspace** to stop Winmakase. If another app has that shortcut, use **Ctrl+Esc** to open Start and choose **Stop Winmakase**. If you kept **Have winmakase in every terminal** checked, you can also run `winmakase stop` in a new terminal. See [other ways out and recovery](docs/install.md#the-panic-keys).

To start again, choose **Start Winmakase** in Start.

## Uninstall

Removal deletes `session.toml` even if you keep your themes. [Back up any session preferences you want to keep](docs/install.md#remove) first.

If you used the installer, stop Winmakase and open **Settings → Apps → Installed apps**. Find **Winmakase**, choose **Uninstall** from its **…** menu and confirm. Choose **Yes** to remove the program. To keep your themes and personal configuration, choose **No** when asked whether to delete them too.

## Guides

- [The Omarchy Manual](https://omarchy.org/manual/) for workspaces, menus, themes and daily flow
- [Try two windows on an empty workspace](docs/living-in-it.md)
- [Learn the keys](docs/keys.md) and [see which Windows shortcuts change](docs/keys-on-windows.md)
- [Compare the Windows and Linux desktops](docs/limits.md)
- [See what changes on your PC](docs/install.md#what-it-changes-on-your-pc)
- [Troubleshoot a missing bar, shortcuts or displays](docs/troubleshooting.md)

## Source and credits

For a source checkout with Rust and the Windows build tools, run `cargo build --workspace --locked` and `cargo test --workspace --locked` from the repository root. See the [build instructions](CLAUDE.md#build-and-check) and [testing guidance](CLAUDE.md#keep-tests-rich-fast-and-correct) for the Rust workspace. The desktop also needs the [packaged components](docs/components.md).

Winmakase uses [Omarchy](https://github.com/omacom/omarchy) and [Quickshell](https://quickshell.org) with changes to [ShawnChiu's Windows port](https://github.com/ShawnChiu/quickshell-windows). Omarchy targets [Hyprland](https://hypr.land). Winmakase supplies the window management interface on Windows and is independent of the Omarchy project.

Winmakase uses the [MIT license](LICENSE). Bundled software keeps its own licenses.
