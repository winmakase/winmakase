<p align="center"><img src="docs/assets/winmakase-social.png" alt="Winmakase: Omarchy on Windows 11. The real shell, not a clone." width="720"></p>

# Winmakase

**Omarchy on Windows 11. The real shell, not a clone.**

Winmakase puts [Omarchy](https://omarchy.org)'s own desktop on top of Windows 11, every file untouched, and tiles your Windows apps underneath. Same bar, same menu and launcher, same keys.

Explorer keeps running. Stop Winmakase and every window is back where it was.

## Install

Landing soon: one line in a terminal, on Windows 11 with Intel or AMD. The code lands here the same day. Follow [@winmakase](https://x.com/winmakase) or watch [winmakase.org](https://winmakase.org) and you'll have it the day it's out.

## We didn't imitate Omarchy. We run it.

A lookalike is a guess. This is the real thing, and the part we wrote underneath is tested against the original.

- **2,362 of Omarchy's own files run untouched, byte for byte.** Our tests check every hash on every run.
- **257 of 257 of Omarchy's key bindings do exactly what they do in real Hyprland.** We built Hyprland, recorded its answers and hold ours to them.

Want Linux itself? [Try Omarchy](https://github.com/omacom/try-omarchy-windows) runs the whole Omarchy desktop in a window, Linux apps and all. Winmakase is for the rest of the day, when the work is in Windows apps.

## How it works

Four layers. The top one isn't ours and we don't touch it.

| Layer | Whose |
|---|---|
| Omarchy's shell, unmodified | DHH and contributors. MIT. |
| Quickshell, on ShawnChiu's Windows port | LGPL-3.0, plus our fixes: [winmakase/quickshell-windows](https://github.com/winmakase/quickshell-windows) |
| Our stand-in for Hyprland | Loads Omarchy's own key config, answers the shell in Hyprland's protocol, and catches the keys. |
| Our tiler | Arranges your Windows windows. Then Windows itself. |

## Credits

- [Omarchy](https://github.com/omacom/omarchy), by DHH and contributors. MIT. Everything you see is theirs.
- [Quickshell](https://quickshell.org), LGPL-3.0, and its Windows port by [ShawnChiu](https://github.com/ShawnChiu/quickshell-windows), without which none of this runs.
- [Hyprland](https://hyprland.org), whose protocol and config format we answer to.
- Winakase, by Alexey Lipchanskiy, which ran Omarchy's shell unmodified on Windows before we did and is where we got the idea.
- [Qt](https://www.qt.io), LGPL-3.0.

## License

MIT for what is ours. Bundled components keep their own licenses.
