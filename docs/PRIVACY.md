# Privacy

You don't need a Winmakase account. Winmakase has no automatic report upload or online version check. Its default setup **keeps clipboard history on disk and requests weather online**. You can decline both during [setup](install.md#install).

**Windows controls when the PC locks.** Check your Windows settings or workplace policy. Winmakase sets no idle lock timer, even if an Omarchy configuration file shows a timeout. Use **Win+L** when you step away.

## What goes out by itself

Services you contact can see your internet address.

| Feature | Requests | Control |
|---|---|---|
| Weather in the bar | Automatic location uses `geo.omarchy.org` to estimate your location. Forecast requests to `wttr.in` and `api.open-meteo.com` include location information. The default refresh interval is 15 minutes. Startup, reconnects and retries can also trigger requests. | Set a place manually to skip automatic location, or run `winmakase weather off` to turn off bar weather. |
| World clock | Looks up cities with `geocoding-api.open-meteo.com` and requests forecasts for their coordinates from `api.open-meteo.com`. It can refresh missing or stale data on startup with weather enabled, or while you use the clock. | Turn off weather **and** avoid opening the world clock. The weather switch alone doesn't block these requests. |

## What goes out when you ask for it

- **Place search** sends the search text to `geocoding-api.open-meteo.com`.
- **People in the world clock** can trigger a lookup of a GitHub handle through `api.github.com` and an image request to `avatars.githubusercontent.com`. The clock caches profiles on disk for a week.
- **Internet speed test** downloads and uploads test data through `speed.omarchy.org`. This can use considerable data on a metered connection.
- **Themes and plugins** from repositories contact the repository host through Git when you add or update them. A plugin runs with your account's access to files and the network. Its separate settings folder doesn't isolate it. Enable only plugins you trust.
- **Local themes** can run commands, including Lua code, if you [explicitly trust them](living-in-it.md#themes-and-wallpapers). Themes installed directly from a Git repository are limited to data.
- **Coding agents** can read files, send prompts and context to their provider and act as your Windows user. Some Omarchy launch commands skip approval prompts. Check your agent's settings before starting it. The drop-down console opens a terminal by default. You can [configure it to start an agent](keys-on-windows.md#settings).
- **Websites, apps and network sign-in** can make their own requests. The captive portal command opens the supplied sign-in URL in a separate browser profile. Use Windows network controls if the panel offers no sign-in.

## What stays on your PC

The default data folder is `%LOCALAPPDATA%\Winmakase`. `winmakase status` shows the actual location. Winmakase relies on Windows file permissions and adds no encryption. Administrators can read the data. Run `winmakase check` and look for warnings about other accounts with access.

| Data | What's stored | Control |
|---|---|---|
| Clipboard | Up to 500 text and image entries under `home\.local\state\omarchy`. Copies flagged as secret are skipped. **An unmarked password can be saved.** Rapid copies can displace one another. | `winmakase clipboard off` turns off Winmakase history and deletes its saved copies. Windows clipboard history is separate. |
| Notifications | Notification content under `home\.local\state\omarchy\notifications`, including open notifications. History keeps up to 100 closed entries from the last 24 hours. | Leaving Windows banners on doesn't disable this storage. Removal clears it. |
| Monitors | Descriptions can include serial numbers. Last-seen times go in `home\.local\state\winmakase\monitors.json`. Screen identities, workspace assignments and moves are kept under `home\.local\state\omarchy\monitors`. | Ordinary removal keeps the home folder. Treat the output of `winmakase monitors` as private too. |
| Preferences | Themes, wallpapers, weather settings and other shell data under `home`, plus `config.toml` and `session.toml` in the data folder. | [Removal](install.md#remove) can delete your saved settings and themes as well. Ordinary removal deletes `session.toml`. |
| Logs | Startup, shutdown and diagnostic messages under `logs`, `run` and `home\.local\state\winmakase\logs`. | Removal clears these logs. |
| Timing logs | Off by default. They can show Ctrl, Alt and Windows shortcuts, including shortcuts passed to other apps, what Winmakase did, which modifiers Winmakase and Windows saw, window classes, programs started and timings. Shortcut records exclude ordinary typing, Shift alone, right Alt, Ctrl+Alt (AltGr) and Alt with number pad digits. They contain no typed text, clipboard contents or window titles. Cleanup uses limits of 14 days and 256 MiB per producer. | Set `profile = true` in `session.toml` and restart Winmakase to record timings. Set it to `false` and restart to stop recording. Earlier logs can remain. |
| Detailed shell logs | With `full_logs = true` in `session.toml`, files in `run\quickshell` can include window titles, notifications and replies. | Off by default. `winmakase status` reports when enabled. Remove that line and restart to clear the detailed logs. |
| Window manager trace | Enabling `WINMAKASE_HYPR_TRACE` can record titles and command lines in the window manager log. | Leave this environment variable unset. Clearing it and restarting stops tracing. Review old files separately. |
| Crash files | Shell memory under `cache\quickshell\crashes` can include copied content. Windows may keep its own crash dumps and send error reports to Microsoft. | Removing Winmakase clears its cache. Windows manages its own reports separately. |

## Before sharing a screen or report

Don't rely on window rules to exclude password managers from screen sharing. Check what's visible before starting a recording or share.

`winmakase report` writes files into `report` in the data folder **before** it asks whether to create a ZIP. It lists them so you can inspect them. They can include the complete `session.toml` with comments, session state, display details, check results, shortcuts, program names and recent logs.

The report skips `config.toml`, crash dumps, the shell's own log and files carrying the detailed trace marker. It replaces a few exact spellings of your user folder with `~` if the profile path is available. Other spellings, names and personal text can remain. **Review the actual files before sharing.** [How to inspect or decline a report](troubleshooting.md#collect-the-logs).
