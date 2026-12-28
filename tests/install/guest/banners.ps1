# Windows' own notification banners and its Do Not Disturb, for the installer's scenarios. Dot-sourced before Lay-Out, which takes C:\t away.
Add-Type -Path C:\t\port\Keyboard.cs
# Nobody has documented these. They are the port's, from its port-banner, which saw them work on 26 December.
Add-Type @'
using System; using System.Runtime.InteropServices;
[ComImport, Guid("b0217783-87b7-422c-b902-5c148c14f150"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IQuietMomentsManager { IntPtr GetAll(out uint n); IntPtr Get(uint id); void TurnOff(); }
[ComImport, Guid("6bff4732-81ec-4ffb-ae67-b6c1bc29631f"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IQuietHoursSettings {
  [return: MarshalAs(UnmanagedType.LPWStr)] string GetChosen(); void SetChosen([MarshalAs(UnmanagedType.LPWStr)] string id);
  IntPtr GetProfile([MarshalAs(UnmanagedType.LPWStr)] string id); void GetAll(out uint n, out IntPtr data); [return: MarshalAs(UnmanagedType.LPWStr)] string NameOf([MarshalAs(UnmanagedType.LPWStr)] string id);
  IQuietMomentsManager Moments();
}
public static class Quiet {
  static IQuietHoursSettings It() { return (IQuietHoursSettings)Activator.CreateInstance(Type.GetTypeFromCLSID(new Guid("f53321fa-34f8-4b7f-b9a3-361877cb94cf"))); }
  public static string Is() { try { return It().GetChosen().Replace("Microsoft.QuietHoursProfile.", ""); } catch (Exception e) { return "FAILED " + e.Message; } }
  public static string Set(string id) { try { It().SetChosen("Microsoft.QuietHoursProfile." + id); return Is(); } catch (Exception e) { return "FAILED " + e.Message; } }
  // Windows is quiet by itself for a new user's first hour, and then no banner says nothing about us.
  public static string EndMoment() { try { It().Moments().TurnOff(); return Is(); } catch (Exception e) { return "FAILED " + e.Message; } }
}
'@
# Windows' own record of it, and the name in it.
$quietKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\CloudStore\Store\DefaultAccount\Current\default$windows.data.donotdisturb.quiethourssettings\windows.data.donotdisturb.quiethourssettings'
function Quiet-Record { $d = [BitConverter]::ToString([byte[]](Get-ItemProperty -LiteralPath $quietKey).Data); $n = @('Unrestricted', 'PriorityOnly', 'AlarmsOnly' | Where-Object { $d.Contains([BitConverter]::ToString([Text.Encoding]::Unicode.GetBytes($_))) }); if ($n) { $n[0] } else { "no name: $d" } }
# What Windows 22631 had there on 27 December, after a start of ours: five characters that name nothing. Windows takes such a name from nobody. But told once more what it has already, it reads its record again and believes that (tmp-dnd2-1227-163138).
function Plant-Rubbish {
  $is = [Quiet]::Is(); $null = [Quiet]::Set($is); Start-Sleep -Milliseconds 300; [byte[]]$d = (Get-ItemProperty -LiteralPath $quietKey).Data; $hex = [BitConverter]::ToString($d).Replace('-', ''); $size = $hex.IndexOf('2A2B0E') / 2 + 3; $at = $hex.IndexOf('C20A01D214') / 2 + 5; $long = $d[$at]
  if ($size -lt 3 -or $at -lt 5) { throw "NOT A RESULT: Windows' record of Do Not Disturb is another one: $hex" }
  $d[$size] -= 2 * ($long - 5); Set-ItemProperty -LiteralPath $quietKey Data ([byte[]]($d[0..($at - 1)] + 5, 0x6D, 5, 0xB9, 0xC5, 0xD0, 0xE0, 0xD4, 0x12, 5, 0 + $d[($at + 1 + 2 * $long)..($d.Length - 1)])); $null = [Quiet]::Set($is)
  Must 'set-up: Windows has rubbish in the place of a name' ((Until 5 { $now = [Quiet]::Is(); $now -notin 'Unrestricted', 'PriorityOnly', 'AlarmsOnly' -and $now -notlike 'FAILED*' }) -ge 0 -and (Quiet-Record) -like 'no name*') "$([Quiet]::Is()), $(Quiet-Record)"
}
[void][Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]; [void][Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime]
[void][Windows.UI.Notifications.Management.UserNotificationListener, Windows.UI.Notifications.Management, ContentType = WindowsRuntime]
# Whether Windows lets programs read notifications. It is one answer for all that come without a package, our shell and this one.
function May-Read { try { "$([Windows.UI.Notifications.Management.UserNotificationListener]::Current.GetAccessStatus())" } catch { "FAILED $_" } }
# The shell keeps what it has shown, by its own word and not by a colour on the screen.
function Shell-Has([string]$Text) { [bool](Get-ChildItem "$data\home\.local\state\omarchy\notifications" -Recurse -File -ErrorAction SilentlyContinue | Where-Object { try { $s = [IO.File]::Open($_.FullName, 'Open', 'Read', 'ReadWrite, Delete'); $r = New-Object IO.StreamReader $s; $r.ReadToEnd().Contains($Text) } catch { $false } finally { if ($r) { $r.Dispose() } } }) }
# Not $from: Lay-Out has one of that name, and notices sent by the name of a folder came nowhere (session-banners-1226-092009).
$sender = '{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe'; $history = [Windows.UI.Notifications.ToastNotificationManager]::History; $sent = 0
# Where Omarchy's cards come, as one number.
function Card-Corner { $s = [Desk]::Screen()[0]; $i = New-Object Drawing.Bitmap 400, 60; $g = [Drawing.Graphics]::FromImage($i); $m = New-Object IO.MemoryStream; try { $g.CopyFromScreen($s.R - 440, $s.T + 60, 0, 0, $i.Size); $i.Save($m, [Drawing.Imaging.ImageFormat]::Bmp); [BitConverter]::ToString([Security.Cryptography.MD5]::Create().ComputeHash($m.ToArray())) } finally { $g.Dispose(); $i.Dispose(); $m.Dispose() } }
# One notification, and for 8 s whether Windows' banner and our card come. Its second line has its number, as the corner shows that line alone, and Omarchy brings a card that was still up back after a start: two cards with the same second line looked like none (session-banners-1226-201730). A card is a change in its corner of something that the shell has in its list: the corner alone changed once with no card there (session-banners-1226-091618).
function Send-One([string]$Name) {
  $null = [Quiet]::EndMoment(); $history.Clear($sender); $null = Until 12 { -not [Keyboard]::Notices() }; $null = Until 10 { $now = Card-Corner; Start-Sleep -Milliseconds 700; $now -eq (Card-Corner) }; $bare = Card-Corner
  $script:sent++; $x = New-Object Windows.Data.Xml.Dom.XmlDocument; $x.LoadXml("<toast><visual><binding template=`"ToastGeneric`"><text>Notice $sent</text><text>line two of $sent</text></binding></visual></toast>")
  $clock = [Diagnostics.Stopwatch]::StartNew(); $met = @{ banner = -1; card = -1; has = -1 }; [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($sender).Show((New-Object Windows.UI.Notifications.ToastNotification $x))
  $null = Until 8 { if ($met.banner -lt 0 -and [Keyboard]::Notices()) { $met.banner = $clock.ElapsedMilliseconds }; if ($met.has -lt 0 -and (Shell-Has "Notice $sent")) { $met.has = $clock.ElapsedMilliseconds }; if ($met.has -ge 0 -and $met.card -lt 0 -and (Card-Corner) -ne $bare) { $met.card = $clock.ElapsedMilliseconds }; $met.banner -ge 0 -and $met.card -ge 0 }
  Shot "notice-$sent-$($Name -replace '\W+', '-')"; [pscustomobject]@{ Banner = $met.banner -ge 0; Card = $met.card -ge 0; Said = "Windows' banner after $($met.banner) ms, our card after $($met.card) ms, in the shell's list after $($met.has) ms (-1 is never), Do Not Disturb $([Quiet]::Is()), programs may read: $(May-Read)" }
}
# Twelve notices, 150 ms apart, from the very moment that Windows' banners are away, and which of them the shell has shown. Whoever calls it has something under way that hides them.
# A single one, sent once the start had ended, had its card with a keeper that never asked the shell too (session-banners-1226-193756).
function Send-From-Then-On {
  $show = [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($sender); $n = 0
  $many = @(foreach ($i in 1..12) { $script:sent++; $x = New-Object Windows.Data.Xml.Dom.XmlDocument; $x.LoadXml("<toast><visual><binding template=`"ToastGeneric`"><text>Early $sent.</text></binding></visual></toast>"); [pscustomobject]@{ Name = "Early $sent."; Toast = New-Object Windows.UI.Notifications.ToastNotification $x; At = -1; Has = $false } })
  $hid = Until 60 { [Quiet]::Is() -eq 'AlarmsOnly' }; $w = [Diagnostics.Stopwatch]::StartNew()
  foreach ($m in $many) { while ($w.ElapsedMilliseconds -lt 150 * $n) { Start-Sleep -Milliseconds 5 }; $m.At = $w.ElapsedMilliseconds; $show.Show($m.Toast); $n++ }
  $null = Until 10 { foreach ($m in $many) { if (-not $m.Has) { $m.Has = Shell-Has $m.Name } }; -not @($many | Where-Object { -not $_.Has }) }
  $lost = @($many | Where-Object { -not $_.Has }); $history.Clear($sender)
  [pscustomobject]@{ All = $hid -ge 0 -and -not $lost; Said = "hidden after $hid ms; sent from then until $($many[-1].At) ms later; no card for those at: $(if ($lost) { ($lost | ForEach-Object At) -join ', ' } else { 'none' })" }
}
