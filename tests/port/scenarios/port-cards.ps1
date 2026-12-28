# The keeper takes Windows' own banners away once Omarchy's cards come. The shell tells it so by an event that the keeper has made, and not before: Windows' list has been read, and the config listens. So a notification of a moment later has its card.
# Red on e7c1844: the event is never set, and the keeper has to ask again and again (lane2 showed both for 10 s, 27 December).
# It alone catches banners beside the cards, and a notification that neither of them shows.
# Must have run: quickshell
. C:\t\port\Signals.ps1
[void][Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]; [void][Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime]
$from = '{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe'
function Toast([string]$Text) { $x = New-Object Windows.Data.Xml.Dom.XmlDocument; $x.LoadXml("<toast><visual><binding template=""ToastGeneric""><text>$Text</text></binding></visual></toast>"); [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($from).Show((New-Object Windows.UI.Notifications.ToastNotification $x)) }
function Config([string]$Name, [string]$Server, [string]$Said) { New-Item -ItemType Directory -Force "C:\t\run\$Name" | Out-Null; [IO.File]::WriteAllText("C:\t\run\$Name\shell.qml", @"
import Quickshell
import Quickshell.Io
import Quickshell.Services.Notifications
import Quickshell.Windows as W
ShellRoot {
	$Server
	IpcHandler {
		target: "cards"
		function allowed(): string { return W.Toasts.allowed ? "yes" : "no" }
		function said(): string { return $Said }
	}
}
"@) }
function Tell([string]$Name, [string]$What) { (& C:\t\qs\bin\qs.exe --no-color ipc -n -p "C:/t/run/$Name" call -- cards $What 2>&1 | Out-String).Trim() }
function Begin([string]$Name) { $script:shell = Start-Process C:\t\qs\bin\quickshell.exe -ArgumentList "--no-color -n -p C:/t/run/$Name" -PassThru -NoNewWindow -RedirectStandardOutput "$Out\$Name.txt" -RedirectStandardError "$Out\$Name.err.txt"; $null = [Desk]::Keep($shell) }
Config listens 'NotificationServer { id: server; onNotification: n => n.tracked = true }' 'server.trackedNotifications.values.map(n => n.summary).join(", ")'; Config deaf '' '""'
$come = New-Object Threading.EventWaitHandle $false, ([Threading.EventResetMode]::ManualReset), 'Local\WinmakaseCardsCome'
try {
  # Windows' list is read here too, but the config has nobody that notifications go to.
  Begin deaf; Must 'set-up: Windows lets the shell read notifications' ((Until 30 { (Tell deaf allowed) -match 'yes' }) -ge 0) (Tell deaf allowed)
  Check 'a config that shows no cards does not say that they come' (-not $come.WaitOne(4000)) ''; End-Shell; $null = $come.Reset()
  Begin listens; $w = [Diagnostics.Stopwatch]::StartNew(); $said = $come.WaitOne(20000); $ms = $w.ElapsedMilliseconds
  Toast 'the first after it'; $shown = Until 10 { (Tell listens said) -match 'the first after it' }
  Check 'it says so once they come, and nobody has asked' $said "after $ms ms"
  Check 'and the next notification has its card' ($shown -ge 0) "$(Tell listens said), after $shown ms"
  $null = $come.Reset(); End-Shell; $come.Dispose(); Begin listens
  Check 'where nobody waits for it the shell runs as ever' ((Until 20 { (Tell listens allowed) -match 'yes' }) -ge 0 -and (Shell-Alive)) (Tell listens allowed)
} finally { [Windows.UI.Notifications.ToastNotificationManager]::History.Clear($from); End-Shell }
