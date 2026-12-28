//! Loading shell32 and friends costs a few milliseconds on every start, and most
//! of these commands never call them. Load each one on its first use instead.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    winmakase_profile::program::describe(
        "winmakase-omarchy",
        "winmakase-omarchy.exe",
        "Winmakase: Omarchy's commands on Windows",
        "",
    );
    println!("cargo:rustc-link-lib=delayimp");
    for dll in [
        "advapi32.dll",
        "api-ms-win-core-winrt-l1-1-0.dll",
        "bluetoothapis.dll",
        "dwmapi.dll",
        "gdi32.dll",
        "gdiplus.dll",
        "iphlpapi.dll",
        "ole32.dll",
        "oleaut32.dll",
        "powrprof.dll",
        "shell32.dll",
        "shlwapi.dll",
        "user32.dll",
        "userenv.dll",
        "wlanapi.dll",
    ] {
        println!("cargo:rustc-link-arg-bins=/DELAYLOAD:{dll}");
    }
    // A listed DLL that nothing imports is only worth a linker warning.
    println!("cargo:rustc-link-arg-bins=/IGNORE:4199");
}
