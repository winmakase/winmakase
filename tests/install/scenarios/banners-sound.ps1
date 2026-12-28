# What somebody hears of a notification while Windows' own banners are away: nothing, or what they always heard. Windows' own meter of the output says it, for a notice with the switch off, with it as
# the keeper sets it, and for an alarm. Beside them stands how loud it is while nothing comes.
# Not in the gate, as it asks what Windows does and nothing of the kit. It runs on lane2, the one lane with sound.
# Red means: this machine plays no sound for a notice, so it can say nothing.
. C:\kit\rig\session-tools.ps1
. C:\t\install\session.ps1
. C:\t\install\banners.ps1
Add-Type @'
using System; using System.Runtime.InteropServices;
[ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")] class Enumerator { }
[ComImport, Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IEnumerator { void All(int flow, int state, out IntPtr all); void Default(int flow, int role, out IDevice device); }
[ComImport, Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IDevice { void Activate(ref Guid id, int context, IntPtr with, [MarshalAs(UnmanagedType.IUnknown)] out object it); }
[ComImport, Guid("C02216F6-8C67-4B5B-9D00-D008E73E0064"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IMeter { void Peak(out float loud); }
public static class Heard {
  static IMeter meter;
  public static float Now() { if (meter == null) { IDevice d; ((IEnumerator)new Enumerator()).Default(0, 1, out d); object o; var id = typeof(IMeter).GUID; d.Activate(ref id, 23, IntPtr.Zero, out o); meter = (IMeter)o; } float f; meter.Peak(out f); return f; }
}
'@
# The loudest of 5 s, and when it began.
function Listen([scriptblock]$Do) {
  $w = [Diagnostics.Stopwatch]::StartNew(); & $Do | Out-Null; $most = 0.0; $from = -1; while ($w.ElapsedMilliseconds -lt 5000) { $p = [Heard]::Now(); if ($p -gt 0.001 -and $from -lt 0) { $from = $w.ElapsedMilliseconds }; if ($p -gt $most) { $most = $p }; Start-Sleep -Milliseconds 5 }
  [pscustomobject]@{ Loud = $most; Said = "loudest $([math]::Round($most, 3)) of 1$(if ($from -ge 0) { ", from $from ms on" }), Do Not Disturb $([Quiet]::Is()), banner $([bool][Keyboard]::Notices())" }
}
function Notice([string]$More = '', [string]$As = '') { $script:sent++; $x = New-Object Windows.Data.Xml.Dom.XmlDocument; $x.LoadXml("<toast $As><visual><binding template=`"ToastGeneric`"><text>Notice $sent</text></binding></visual>$More</toast>"); [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($sender).Show((New-Object Windows.UI.Notifications.ToastNotification $x)) }
$alarm = '<audio src="ms-winsoundevent:Notification.Looping.Alarm" loop="true"/><actions><action content="Stop" arguments="stop"/></actions>'
$was = [Quiet]::Is()
# The rig has Windows' own sounds off in every scenario, and a notice plays one of them (banners-sound-1226-185923 heard nothing with the switch off).
Windows-Sounds 'on'
try {
  $null = [Quiet]::Set('Unrestricted'); Must 'set-up: Windows is not in Do Not Disturb' ([Quiet]::EndMoment() -eq 'Unrestricted') ([Quiet]::Is())
  $r = Listen { }; Note 'while nothing comes' $r.Said; Must 'set-up: nothing else plays' ($r.Loud -lt 0.001) $r.Said
  foreach ($n in 1, 2) { $r = Listen { Notice }; Note "a notice as Windows has it, time $n" $r.Said; $history.Clear($sender); $null = Until 12 { -not [Keyboard]::Notices() } }; Must 'set-up: a notice is heard with the switch off' ($r.Loud -gt 0.001) $r.Said
  $null = [Quiet]::Set('AlarmsOnly'); foreach ($n in 1, 2) { $r = Listen { Notice }; Note "a notice with the banners away, time $n" $r.Said; $history.Clear($sender) }
  $r = Listen { Notice $alarm 'scenario="alarm"' }; Shot 'alarm'; Note 'an alarm with the banners away' $r.Said; $history.Clear($sender)
  $null = [Quiet]::Set('Unrestricted'); $r = Listen { Notice }; Note 'a notice after it was put back' $r.Said; Check 'the runs before it say something' ($r.Loud -gt 0.001) $r.Said
} finally { $null = [Quiet]::Set($(if ($was -match '^FAILED') { 'Unrestricted' } else { $was })); $history.Clear($sender) }
