import QtQuick
import Quickshell
import Quickshell.Io

// A bar at the top that can grow, made for each monitor as Omarchy's are, and one at the bottom that comes and goes.
ShellRoot {
    id: root
    property int tall: 32
    property int made: 0
    Variants {
        model: Quickshell.screens
        PanelWindow { required property var modelData; screen: modelData; anchors { top: true; left: true; right: true } implicitHeight: root.tall; color: "black"; Component.onCompleted: root.made++ }
    }
    PanelWindow { id: bottom; visible: false; anchors { bottom: true; left: true; right: true } implicitHeight: 30; color: "goldenrod" }
    IpcHandler {
        target: "space"
        function second(on: bool): void { bottom.visible = on }
        function grow(to: int): void { root.tall = to }
        function made(): int { return root.made }
    }
}
