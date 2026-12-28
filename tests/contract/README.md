# The contract replay

    pwsh -File tests/contract/replay.ps1 [-Hypr target/debug/winmakase-hypr.exe]

- **Use this** after any change to what `winmakase-hypr` answers or announces, or to what the shell's Hyprland client asks. It takes seconds, needs no Sandbox and touches no window or key. Where Winmakase runs it refuses, as the keeper would stop the session for it.
- **It catches** a field gone or of another type, a missing or misordered event, a reply that never ends, and names the two sides don't agree on (contracts C1 to C3).
- **Use the Sandbox** (`tests/sandbox`) for everything it can't see: what the shell does with an answer, pixels, clicks, keys, time limits, Noren, a display that goes away.
- **The fixtures** are a real session: `session.json` is what the shell asked, `replies.json` what the stand-in answered, and each says which run it came from. The Sandbox's pretend Hyprland serves the same replies.
- **When an answer changes on purpose**, run the `shell` scenario, then `record.ps1 -Run <its results>`, and read the diff before committing it.
