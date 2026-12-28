import QtQml

QtObject {
	property string path: "/org/quickshell/Polkit"
	readonly property bool isRegistered: false
	readonly property bool isActive: false
	readonly property var flow: null

	signal authenticationRequestStarted
}
