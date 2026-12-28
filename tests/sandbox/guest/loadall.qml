import QtQuick
import Quickshell

ShellRoot {
	Component.onCompleted: {
		for (const f of String(Quickshell.env("LOAD_FILES")).split("|")) {
			const c = Qt.createComponent("file://" + Quickshell.env("OMARCHY_PATH") + "/shell/" + f);
			console.log("LOAD|" + f + "|" + (c.status === Component.Ready ? "ok" : "fail") + "|" + c.errorString().trim().replace(/\n/g, " // "));
		}
		console.log("LOADED");
	}
}
