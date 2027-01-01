<p align="center">
  <img src="docs/banner.png" alt="Winmakase: Omarchy on Windows 11. The real shell. Your Windows apps.">
</p>

# Your Windows apps. Omarchy's desktop.

Winmakase runs the [Omarchy](https://omarchy.org/) team’s own shell on Windows 11. Open a terminal beside File Explorer and Winmakase tiles them for you. Switch themes and workspaces with the Windows key. Free and open source, with no WSL or virtual machine needed.

Three windows, before and after **Win+Alt+L**.

![A drawing in Chrome half hidden under two terminals, in a pile on Windows 11](docs/pile.png)

![The same three windows side by side, tiled under Omarchy's bar](docs/tiled.png)

## Try Winmakase

**Windows 11 x64** and [Git for Windows 2.42 or newer](https://git-scm.com/). Use your ordinary account. Save your work, close other tiling window managers and turn off FancyZones. If you use Narrator, Magnifier or color filters, [review the shortcuts](docs/keys-on-windows.md#settings) first.

**To stop**, press **Ctrl+Alt+Shift+Backspace**. If another app has that shortcut, press **Ctrl+Esc** and choose **Stop Winmakase** in Start. Your taskbar comes back. Windows Terminal can keep its colors after you stop. [How to restore app colors](docs/living-in-it.md#themes-and-wallpapers).

**[Download the signed setup from the latest release](https://github.com/winmakase/winmakase/releases/latest)** and choose the file ending in `-setup.exe`. Or open regular PowerShell and run the following line.

```powershell
irm https://winmakase.org/install.ps1 | iex
```

[The script](https://winmakase.org/install.ps1) checks Git, downloads setup from GitHub Releases and verifies the developer’s signature before opening it. If Git is missing or too old, it offers to install or update it with winget and asks first. If you download the setup instead, [install Git](https://git-scm.com/) before you open it. [Installation details and ZIP instructions](docs/install.md).

## Setup choices

- Windows controls when the PC locks. Winmakase sets no idle lock timer. Press **Win+L** to lock it now.
- Offline, Windows may say **"SmartScreen can't be reached right now"** because it couldn't check the file. If you're unsure where it came from or who signed it, choose **Don't Run**.
- On a fresh install, PATH, Do Not Disturb, clipboard history and weather start checked. PATH adds the commands to new terminals. Do Not Disturb can silence alerts. **Clipboard history can save unmarked passwords among the last 500 items on disk.** Weather shares your IP address with three services. Uncheck any you don’t want. [What goes online and what stays on disk](docs/PRIVACY.md).
- Leave automatic startup off for your first session. Choose **Install**, then **Finish** with **Start Winmakase now** checked.

## Your first five minutes

Windows can move as Winmakase arranges them, and the taskbar normally hides. Wait for the logo to clear and the bar to appear. Read **Winmakase is running** and choose **Close**. Click an ordinary window if an administrator app has focus.

1. Press **Win+Space** for Omarchy’s menu and **Esc** to close it. Tap **Win** alone to search for Windows apps.
2. Press **Win+2** or choose another empty workspace. **Win+Shift+F** opens File Explorer.
3. Wait for the folder, then press **Win+Enter** for a terminal. The two windows tile. If your terminal reuses a tab elsewhere, choose **New Window**.
4. Press **Win+Ctrl+T**. Choose a different theme with **Left** or **Right**, then press **Enter**. Watch the bar, the window frames and Windows Terminal. A terminal profile with its own color scheme keeps it.

The same two windows in Everforest and Ristretto:

<p>
  <img src="docs/theme-everforest.png" width="49%" alt="File Explorer beside Windows Terminal under Omarchy's bar in Everforest">
  <img src="docs/theme-ristretto.png" width="49%" alt="The same two windows in Ristretto. The terminal, bar, wallpaper and frame have changed color.">
</p>

**Win+1** takes you to workspace 1. Each monitor starts with ten numbered workspaces. **Win+K** lists shortcuts. In the [Omarchy manual](https://omarchy.org/manual/), Super means the Windows key here and Return means Enter. [What differs on Windows](docs/keys-on-windows.md).

Dialogs and floating windows can overlap the tiles.

**Check focus after Alt+Tab.** It normally cycles windows on this workspace, but it can also select an [administrator window](docs/administrator-programs.md). That window can receive your next shortcut as input. Click an ordinary window to get Winmakase's keys back.

## Games

When a game fills a screen, Winmakase leaves that screen to it. The bar and dock step behind the game, and notifications wait in the history. Windows can still show a notice of its own, such as the one for Auto HDR.

Your game keeps its **Ctrl** shortcuts, and tapping **Win** alone does nothing while you play. Win shortcuts such as **Win+Space** still work. Some games minimize while the menu is open.

## The way back to plain Windows

Press **Ctrl+Alt+Shift+Backspace** or use **Ctrl+Esc → Stop Winmakase** in Start. If you added Winmakase to PATH, you can also run `winmakase stop` in a new terminal. Stopping can interrupt scripts launched by a shortcut. [Other ways out and recovery](docs/install.md#the-panic-keys).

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

The [Omarchy team](https://github.com/omacom/omarchy) built the shell. Winmakase runs it unchanged on [Quickshell](https://quickshell.org/) using [our fork](https://github.com/winmakase/quickshell-windows) of the [Windows port](https://github.com/ShawnChiu/quickshell-windows). Our software answers the shell’s [Hyprland](https://hypr.land/) requests and our tiler, Noren, places the windows. [Winakase](https://github.com/lipchanskiy/Winakase) gave us the idea of running Omarchy’s shell unchanged. Winmakase is independent of the Omarchy project.

Winmakase uses the [MIT license](LICENSE). Bundled software keeps its own licenses.
