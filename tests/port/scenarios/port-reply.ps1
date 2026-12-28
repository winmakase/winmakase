# A notification with a field for a reply, as messengers send. Omarchy's cards have no such field, so the button that sends what was typed must not be there: it sent an empty reply. The other buttons stay, also one that sends a choice, as it has one from the start.
# Red on 8a3dbe39: the card offers Reply, and sends nothing (checks-shell-replies-1227-100325).
# It alone catches an empty message to somebody, and a snooze that is gone.
# Not in the gate, as nobody has said yet that it should be.
# Must have run: quickshell
. C:\t\port\Signals.ps1
[void][Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]; [void][Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime]
$from = '{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe'
function Toast([string]$Text, [string]$Actions) { $x = New-Object Windows.Data.Xml.Dom.XmlDocument; $x.LoadXml("<toast launch=""open""><visual><binding template=""ToastGeneric""><text>$Text</text></binding></visual><actions>$Actions</actions></toast>"); [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($from).Show((New-Object Windows.UI.Notifications.ToastNotification $x)) }
$of = 'C:/t/run/reply'; New-Item -ItemType Directory -Force C:\t\run\reply | Out-Null
[IO.File]::WriteAllText('C:\t\run\reply\shell.qml', 'import Quickshell
import Quickshell.Io
import Quickshell.Services.Notifications
import Quickshell.Windows as W
ShellRoot {
	NotificationServer { id: server; actionsSupported: true; onNotification: n => n.tracked = true }
	IpcHandler {
		target: "reply"
		function allowed(): string { return W.Toasts.allowed ? "yes" : "no" }
		function said(): string { return server.trackedNotifications.values.map(n => n.summary + ": " + n.actions.map(a => a.text || a.identifier).join(", ")).join(" | ") }
	}
}
')
function Tell([string]$What) { (& C:\t\qs\bin\qs.exe --no-color ipc -n -p $of call -- reply $What 2>&1 | Out-String).Trim() }
$script:shell = Start-Process C:\t\qs\bin\quickshell.exe -ArgumentList "--no-color -n -p $of" -PassThru -NoNewWindow -RedirectStandardOutput "$Out\reply.txt" -RedirectStandardError "$Out\reply.err.txt"; $null = [Desk]::Keep($shell)
Must 'set-up: Windows lets the shell read notifications' ((Until 30 { (Tell allowed) -match 'yes' }) -ge 0) (Tell allowed)
try {
  Toast 'typed' '<input id="text" type="text" placeHolderContent="Say something"/><action content="Reply" arguments="reply" hint-inputId="text"/><action content="Later" arguments="later"/>'
  Toast 'chosen' '<input id="time" type="selection" defaultInput="5"><selection id="5" content="5 minutes"/><selection id="60" content="1 hour"/></input><action content="Snooze" arguments="snooze" hint-inputId="time"/>'
  Must 'set-up: both came to the shell' ((Until 15 { $s = Tell said; $s -match 'typed: ' -and $s -match 'chosen: ' }) -ge 0) (Tell said); $said = Tell said
  Check 'there is no button that would send an empty reply' ($said -notmatch 'Reply') $said
  Check 'the button beside it is there, and a click on the card opens the program' ($said -match 'typed: Open, Later') $said
  Check 'and so is one that sends a choice' ($said -match 'chosen: [^|]*Snooze') $said
} finally { [Windows.UI.Notifications.ToastNotificationManager]::History.Clear($from) }
Check 'the shell is alive' (Shell-Alive); End-Shell
