# How Winmakase runs a desktop

**Noren with Omarchy’s shell, or plain Windows.** Those are the two states.
If startup or recovery fails, return to Windows. A keyboard hook left running on its own
could swallow the very keys someone needs to get out.

## Four programs

| Program | What it owns | Where to start reading |
|---|---|---|
| Keeper (`winmakase-session.exe`) | The lifetime of the desktop, the Windows settings it changes and the way out | [keeper.rs](../crates/winmakase-session/src/keeper.rs) and [session.rs](../crates/winmakase-session/src/session.rs) |
| Hyprland stand-in (`winmakase-hypr.exe`) | Key bindings, Hyprland requests and events. Noren runs inside it and manages windows. | [winmakase-hypr](../crates/winmakase-hypr/src/) |
| Omarchy’s shell (`quickshell.exe`) | Bars, menus, panels, tray and notification cards | [The shell and the Windows port](components.md) |
| Commands (`winmakase-omarchy.exe`) | Individual actions that Omarchy invokes by name | [winmakase-omarchy](../crates/winmakase-omarchy/src/main.rs) |

`winmakase.exe start` launches the keeper, which stays up when the terminal closes.
Commands run on demand. One executable chooses its action by the name it was launched under.
The remaining scripts use Bash and the tools that setup copies from Git for Windows.

## Follow a workspace switch

**Win+2** selects the second workspace on the [current monitor](living-in-it.md#monitors-and-workspaces).

1. [The keyboard hook](../crates/winmakase-hypr/src/hook.rs) sees the keys.
   [winmakase-hypr-core](../crates/winmakase-hypr-core/src/) interprets the binding from Omarchy’s Lua configuration.
2. The stand-in passes the action through [Backend](../crates/winmakase-hypr-core/src/backend/mod.rs) to Noren.
   [noren-core](../crates/noren-core/src/) decides which windows belong on the screen, their rectangles and their stacking order.
3. Noren’s [reconciler](../crates/noren-core/src/reconcile.rs) compares that layout with what Windows reports.
   [noren-win](../crates/noren-win/src/) makes the Windows calls and reports what actually changed.
4. The stand-in speaks Hyprland’s protocol over [two named pipes](../crates/winmakase-hypr/src/pipes.rs).
   The shell asks questions on one and gets events on the other. The bar can now show the selected workspace.

Neither core calls Windows. A test can give Noren a [desk in memory](../crates/noren-core/src/fake.rs)
where a window refuses to move and check what Noren does next.

## Who decides

**Focus.** Open the menu over an editor. The editor can stay active on its workspace while the menu
gets the next letter. The shell marks which window wants the keyboard. Noren requests focus and Windows
decides whether it moves. A shortcut to close the foreground window must check where focus landed.
If the requested move failed, close nothing.

**Space on a monitor.** The shell asks Windows to reserve a strip for its bar. Windows reports the usable area.
Noren fits the tiles into that area. Subtracting the bar’s height again would leave a gap.

**Other apps’ windows.** Ask Noren. Keep Windows calls in `noren-win`.
Each program places its own windows. The shell handles the tray.
The keeper can recover Explorer and the taskbar even when Noren is gone.
[The ownership test](../crates/noren-win/tests/one_place.rs) records where those calls live today.

**Omarchy behavior.** If the workspace changes but the bar shows the old one, check the stand-in’s replies
and events. Keep Omarchy’s files unchanged. Record differences in [Known limits](limits.md) or [Keys on Windows](keys-on-windows.md).

## Getting back to Windows

The keeper starts the stand-in, checks that the window manager answers and the keyboard hook works,
then brings up the shell. It records each step so it can undo a partial start.

The keeper manages Windows snapping, the taskbar and Do Not Disturb. Save the original setting before
changing it. If the user had taskbar auto-hide on before starting, it must still be on after a stop.

- `winmakase stop` signals the keeper. Windows delivers **Ctrl+Alt+Shift+Backspace** directly to the keeper
  if registration succeeded. If someone else owns that shortcut, the keeper leaves the taskbar visible.
- **Left Ctrl+Space+Escape** reaches the stand-in through its keyboard handler. It needs a working handler
  and an ordinary window in front. [The panic keys](install.md#the-panic-keys) include other ways out.
- The keeper watches the stand-in and shell. The [stand-in watches the keeper](../crates/winmakase-hypr/src/keeper.rs).
  If the keeper dies, the stand-in calls the keeper’s recovery code so there is still one owner for restoration.
- If all of them die, the saved [taskbar](../crates/winmakase-session/src/taskbar.rs) and
  [notification](../crates/winmakase-session/src/banners.rs) settings have a recovery path at the next sign-in.
  [Troubleshooting](troubleshooting.md#something-was-left-behind) covers anything left behind.
