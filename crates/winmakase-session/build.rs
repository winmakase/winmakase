use winmakase_profile::program::{CONTROLS, describe};

fn main() {
    winmakase_profile::bake();
    describe(
        "winmakase-session",
        "winmakase-session.exe",
        "Winmakase session: starts it, and puts Windows back",
        CONTROLS,
    );
    describe(
        "winmakase",
        "winmakase.exe",
        "Winmakase in a terminal",
        CONTROLS,
    );
    describe(
        "winmakase-launcher",
        "winmakase.exe",
        "Winmakase in a terminal: finds the version that is set up",
        "",
    );
}
