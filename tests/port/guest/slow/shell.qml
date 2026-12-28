import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Services.Notifications
import Quickshell.Services.Pipewire
import Quickshell.Services.UPower
import Quickshell.Bluetooth
import Quickshell.Windows as W

ShellRoot {
	NotificationServer {}

	IpcHandler {
		target: "slow"

		function known(): string {
			return JSON.stringify({
				audio: Pipewire.ready,
				sink: Pipewire.defaultAudioSink !== null,
				rows: Pipewire.nodes.values.length,
				toasts: W.Toasts.allowed,
				adapter: Bluetooth.defaultAdapter !== null,
				onBattery: UPower.onBattery
			});
		}
	}
}
