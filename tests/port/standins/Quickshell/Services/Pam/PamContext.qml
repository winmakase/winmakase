import QtQml

QtObject {
	property bool active: false
	property string config: "login"
	property string configDirectory: "/etc/pam.d"
	property string user: ""
	readonly property string message: ""
	readonly property bool messageIsError: false
	readonly property bool responseRequired: false
	readonly property bool responseVisible: false

	signal completed(int result)
	signal error(int error)
	signal pamMessage

	function start() { return false; }
	function abort() { active = false; }
	function respond(response) {}
}
