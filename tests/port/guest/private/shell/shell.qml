import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Hyprland
import Quickshell.Services.Notifications

// Does what the shell warns of, each time with a word that must not be in any log.
ShellRoot {
    // Hears of windows only from here on.
    Component.onCompleted: Hyprland.refreshToplevels()
    Process { id: missing; command: ["zw7-no-program", "zw7argument"] }
    NotificationServer { onNotification: console.log("a toast came") }
    Timer {
        running: true
        interval: 3000
        onTriggered: {
            missing.running = true;
            Quickshell.execDetached(["omarchy-shell", "zw7-no-target", "none", "zw7call"]);
            Hyprland.dispatch("zw7-no-dispatcher zw7dispatch");
            console.log("windows " + Hyprland.toplevels.values.length + " asked");
        }
    }
}
