use winmakase_profile::program::{UTF8, describe};

fn main() {
    winmakase_profile::bake();
    // Lua opens files by narrow names, and what it hands over is UTF-8.
    describe(
        "winmakase-hypr",
        "winmakase-hypr.exe",
        "Winmakase window manager and keys",
        UTF8,
    );
    describe(
        "hyprctl",
        "hyprctl.exe",
        "Winmakase: ask the window manager",
        UTF8,
    );
}
