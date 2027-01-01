# Install, update, remove

## What you need

Use Windows 11 on an x64 PC and an ordinary, non-elevated terminal. Winmakase refuses to start as administrator. Close GlazeWM, komorebi and FancyWM first. Turn off any other tool that tries to place the same windows, including FancyZones.

**Git for Windows 2.42 or newer.** Get it from [git-scm.com](https://git-scm.com) or type `winget install Git.Git`. Setup copies Bash and the tools Omarchy's scripts use from it, and changes nothing if Git is missing or too old. Updating or removing Git later doesn't affect a version that's already set up. The next Winmakase update needs Git again. To take the tools from a newer Git without updating Winmakase, stop it and run `winmakase git`.

**Smart App Control.** We haven't verified Winmakase with Smart App Control on, so if it blocks a file, leave protection on and tell us the file name and your Winmakase version.

**Before you start**, check when Windows locks this PC. Winmakase sets no lock timer or screensaver timeout. **Win+L** locks Windows immediately. Learn [how to stop Winmakase](#the-panic-keys) before changing your sign-in settings.

## Install

Run this command in a regular PowerShell window.

```powershell
irm https://winmakase.org/install.ps1 | iex
```

If Git for Windows is missing or older than 2.42 and winget is available, the script asks whether to install or upgrade Git. Press **Enter** to agree or type **N** and press **Enter** to stop. If winget is unavailable, install Git yourself and run the line again in a new terminal.

Once Git is ready, the script downloads the installer from the latest GitHub release, checks that Windows recognizes a valid signature in the developer's name, and opens the installer.

To download it yourself, open [Releases](https://github.com/winmakase/winmakase/releases), choose the file ending in `-setup.exe` and open it as your usual Windows user.

On a fresh installation with no saved settings, the installer offers five choices.

| Choice | Default | Effect |
|---|---|---|
| Add winmakase to PATH | On | Use `winmakase` and `omarchy` in new terminals |
| Start Winmakase when I sign in | Off | Start automatically when you sign in to Windows |
| Use Do Not Disturb while Winmakase runs | On | Ask Windows to silence notification banners and sounds while Omarchy shows notification cards |
| Clipboard history | On | Keep up to 500 text and image copies on this PC. Winmakase skips copies marked as secret. **Unmarked passwords can be saved.** |
| Weather in the bar | On | Share your IP address with three services to get your approximate location and forecast |

For weather, `geo.omarchy.org` estimates your location. The bar requests forecasts from `wttr.in` and `api.open-meteo.com` every 15 minutes by default. Uncheck **Weather in the bar** before installing to skip these requests, or run `winmakase weather off` later. The [world clock](PRIVACY.md#what-goes-out-by-itself) can still make its own requests.

To turn off Winmakase's clipboard history and delete its saved copies, run `winmakase clipboard off`. Windows clipboard history is separate. See [Privacy](PRIVACY.md#what-stays-on-your-pc) for where Winmakase stores copies.

The last page offers to start Winmakase now. You can also choose **Start Winmakase** or **Stop Winmakase** in the Windows Start menu. Leave automatic startup off until you've tried a session. Later, use `winmakase autostart on` or `winmakase autostart off`.

If you skipped PATH, run the executable from its version folder, for example `.\winmakase.exe check` in PowerShell. The command examples in these guides assume it's on PATH.

### From the ZIP instead

Download the Winmakase ZIP from [Releases](https://github.com/winmakase/winmakase/releases). Skip the **Source code** archives. Extract the whole ZIP to its own folder and keep it there. In an ordinary PowerShell window in that folder, run `.\winmakase.exe setup`, then `.\winmakase.exe check`. Read any warnings before running `.\winmakase.exe start`.

To set up a fresh copy without clipboard history or weather and leave Windows banners alone, use this **instead of** the setup command above.

    .\winmakase.exe setup --no-clipboard --no-weather --leave-banners

## The panic keys

| How to stop | What to expect |
|---|---|
| **Ctrl+Alt+Shift+Backspace** | Windows listens for it, even over an administrator window, if Winmakase registered it at startup. |
| **Left Ctrl+Space+Escape** | Uses Winmakase's keyboard handler. It needs an ordinary window in front and a working handler. |
| **Ctrl+Esc**, then **Stop Winmakase** in Start | Use this if the keys fail. |
| `winmakase stop` | Run in a terminal on the same Windows desktop. Read any errors if the session can't be reached. |

If another program owns the first shortcut, Winmakase warns you at startup and leaves the taskbar visible. Stopping ends the tiled desktop and returns your windows to Windows. It can interrupt scripts you launched with a key. Save your work before signing out if you need to end an unresponsive session. [If the taskbar or window borders stay changed](troubleshooting.md#something-was-left-behind).

## Update

Winmakase doesn't check online for a new version. `winmakase update` with no file shows how to update your installation. The desktop menu's Windows Update entry updates Windows.

- **If you used the installer**, save your work and run the newer version's installer. You can leave Winmakase running. Leave **Start Winmakase now** checked and choose **Finish** to switch versions with your settings and windows in place. Reinstalling the same version stops it first.
- **If you used a ZIP**, connect your monitors and run `winmakase update "path\to\new.zip"` using the actual path. It unpacks a separate copy, checks it and switches versions. It starts the replacement if the old session was running. If the replacement fails to start, it attempts to switch back. Check the result before continuing.

`winmakase back` needs the previous version's folder. Keep it until you've checked that the new version works. Back up settings you care about before switching versions.

## Remove

- **If you used the installer**, open **Settings > Apps > Installed apps** and uninstall Winmakase. During an interactive uninstall you can choose whether to delete your settings and themes.
- **If you used a ZIP**, run `winmakase remove`. To delete your settings and themes too, use `winmakase remove --everything` instead. After a successful removal, delete the program folder you unpacked.

Ordinary removal keeps `home` and `config.toml`, including your themes and monitor history. It removes `session.toml`, so copy that first to keep your taskbar, banner and logging preferences. Both choices remove clipboard history, saved notifications, logs and cache. Check the result for anything still in use. Font removal can wait until you sign in again. Delete any report ZIPs you no longer need separately.

## What it changes on your PC

While Winmakase runs, dragging a window to a screen edge won't open Windows Snap. Winmakase temporarily turns Snap off and restores the previous state on exit or crash recovery. It leaves your saved Snap settings alone. Windows controls sleep, screen timeouts and locking.

Setup works for your user account. It installs no service or driver.

| What changes | Where or when |
|---|---|
| Programs | The installer puts version folders under `%LOCALAPPDATA%\Programs\Winmakase`. A ZIP runs where you extracted it. |
| Settings and local data | `%LOCALAPPDATA%\Winmakase` by default. Run `winmakase status` for locations and `winmakase check` for access warnings. |
| Fonts and shortcuts | Registers fonts for your user and adds **Start Winmakase** and **Stop Winmakase** to Start. |
| Commands | Setup can add a folder to your user PATH. |
| Automatic startup | If enabled, a scheduled task for your user, or a startup entry if Windows refuses the task. |
| Recovery | Temporary Windows `RunOnce` entries can restore the taskbar and Do Not Disturb at the next sign-in after an interruption. |

The first `session.toml` shows the defaults as comments. Remove the `#` before a setting to choose it, then restart Winmakase. Updates keep your file. Settings you leave commented out follow the defaults of the version you run.

**Timing logs are off by default.** To record [timings, shortcut names and programs started](PRIVACY.md), set `profile = true` in `session.toml` and restart Winmakase. Set it to `false` and restart to stop recording.

While Winmakase runs, it normally hides the taskbar and shows a bar on each managed monitor. Use `winmakase taskbar leave` to keep the taskbar from the next start. `winmakase taskbar hide` requests the default again.

Omarchy can show cards for notifications Windows lets it read. Do Not Disturb normally suppresses Windows banners and sounds. Alarms can still get through. If access is denied or suppression fails, you may miss a card or see both versions. `winmakase banners leave` leaves Windows banners alone from the next start. `winmakase banners hide` requests suppression again. Winmakase tries to restore the previous state when it stops.

Changing themes can switch the Windows light or dark setting for apps. Winmakase saves the old value and tries to restore it on exit if you haven't changed it since. **Win+I** switches among installed input languages. To change layouts or the lock timer, use Windows settings.

Next, [try the keys](keys.md) or [walk through your first session](living-in-it.md).
