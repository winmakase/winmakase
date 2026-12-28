# Working on Winmakase

Winmakase brings Omarchy’s keyboard-driven desktop to Windows 11.
The keeper (`winmakase-session`) starts the desktop, watches it and gives Windows back.
The Hyprland stand-in (`winmakase-hypr`) handles shortcuts and answers the shell’s requests.
Noren, the window manager inside the stand-in, tiles windows and manages focus.
Omarchy’s own shell runs unchanged on the Windows port of Quickshell.
The commands (`winmakase-omarchy`) do the work behind many of the menu items and shortcuts.

## Before you change a behavior

Read [the design](docs/DESIGN.md) to find who owns the behavior. Check what Omarchy does first.
**Stick to Omarchy patterns everywhere we can. Call out every difference for review.**

- A difference nobody listed is a defect. In the same change, explain what differs and why in
  [Known limits](docs/limits.md) or [Keys on Windows](docs/keys-on-windows.md). Update the [key list](docs/keys.md) if a binding changes.
- Prefer an opinionated default over another setting. Super is the Windows key.
  Win+L stays with Windows so people can always lock their PC.
- Never edit Omarchy’s files. Fix the port, the stand-in or the command, or use the configuration Omarchy reads.
  If a shell query gets the wrong monitor, fix the answer where the stand-in produces it.

## One owner per decision

The owner checks the facts when it acts. A copy may show or explain. It may never decide.

- **Simplify first. No barnacles.** Ask who owns the fact and what you can cut before adding a rule.
  Reproduce the failure before removing a guard. Measure the result. Harden against a one-off fault if the fix is simple.
- **No special cases for focus.** If two places decide where the next letter goes, remove the second decision.
- **Use events, signals and locks.** Never infer intent or readiness from a timer or a sleep.
  An app can repaint its own border after the focus event. Write the color immediately and, if needed, repeat
  the same write later. Nothing waits for the repeat and it decides nothing.
- Keep decisions in `winmakase-hypr-core` and `noren-core`, where a test can exercise them without Windows.
  Route changes to other applications’ windows through `noren-win`.
  [The ownership test](crates/noren-win/tests/one_place.rs) lists the existing exceptions by function.

## Leave the desktop safe

- Run as the user. No elevation, UIAccess, driver or system service.
- Never read another program’s memory, even as a fallback. Never open another application with more than
  `PROCESS_QUERY_LIMITED_INFORMATION` (`0x1000`), just enough to ask its name. This applies to scripts and tests too.
  In PowerShell, avoid process properties such as `.Path`, `.MainModule`, `.Modules` and `.Handle`.
- Save the previous value before changing a Windows setting. Give it back on stop, on either panic shortcut
  and after a kill. Test with the original setting both on and off. Leave no window hidden and no key held down.
- Treat imported themes as data. Validate palette values and allowed images. Never run a theme’s code,
  install its extensions or pass its configuration through to another program.
- Keep window titles, typed text, command arguments and file contents out of normal logs.
  Check [Privacy](docs/PRIVACY.md) before changing what gets recorded or sent.
- Pin dependencies in [Cargo.lock](Cargo.lock) and packaged components in [parts.txt](installer/v2/parts.txt).
  Record the version or commit, source and license. Verify downloaded archives by hash.

## Build and check

Use x64 Windows 11, the MSVC C++ build tools with a Windows SDK, Rust via rustup and PowerShell 7.
[rust-toolchain.toml](rust-toolchain.toml) pins the compiler, target, rustfmt and Clippy.
From the repository root, run these commands in PowerShell and check each exit code.

```powershell
cargo fmt --all --check
cargo build --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
pwsh -NoProfile -File tests/install/licences-test.ps1
```

Cargo builds the Rust programs. A working desktop also needs the [packaged components](docs/components.md).
For an assembled build, follow [Install](docs/install.md) on a disposable Windows desktop.

## Keep tests rich, fast and correct

- Get the expected result from outside the code under test. Use a recording of Hyprland, an observation on Windows
  or a documented promise. With the [default workspace numbers](docs/living-in-it.md#monitors-and-workspaces),
  Win+2 on the monitor assigned 11–20 should select 12. Use 12 directly in the test.
- Pick the few cases that distinguish correct behavior from the bug. See the check fail on the fault or a planted
  example, then pass on the fix. Drop a check that can’t catch a wrong outcome.
- Start with a fast core test, such as `cargo test --locked -p noren-core`. Use a desktop for what only Windows can show.
  [The scenario list](tests/gate.txt) says what a packaged build must pass.
- Never test on someone’s working desktop. The recording scripts in `tests/contract` and `tests/hyprkey` start
  the window manager. Use an isolated machine with no running Winmakase. Send input only to test windows.
- Report the revision, what ran, what failed and what remains untested. A broken setup gives no result.
  For a visible change, update [CHANGELOG.md](CHANGELOG.md) and the affected guide.
