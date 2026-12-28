# Three monitors that are not there and that Windows takes for real ones (driver/monitors.cpp), so that all of them can go and come in one step, as at a KVM switch.
# Only in a machine that goes back to its checkpoint: the driver is signed in here, with a key that is made in here and that no other PC trusts, and all of it is gone with the machine.
Add-Type -TypeDefinition @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices;
public static class Mon {
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] public struct DD { public int cb; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Name; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string Text; public int Flags; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string Id; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string Key; }
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] public struct DM { [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Device; public short Spec, Driver, Size, Extra; public int Fields, X, Y, Turn, Fixed; public short Color, Duplex, YRes, TT, Collate; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Form; public short LogPixels; public int Bits, W, H, Flags, Hz, a, b, c, d, e, f, g, h; }
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] public struct MI { public int cb; public RECT All, Work; public int Flags; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Name; }
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern bool EnumDisplayDevicesW(string of, int n, ref DD d, int flags);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettingsExW(string name, ref DM m, IntPtr h, int flags, IntPtr p);
  [DllImport("user32", CharSet = CharSet.Unicode, EntryPoint = "ChangeDisplaySettingsExW")] static extern int Apply(string name, IntPtr m, IntPtr h, int flags, IntPtr p);
  delegate bool Each(IntPtr m, IntPtr dc, ref RECT r, IntPtr p); [DllImport("user32")] static extern bool EnumDisplayMonitors(IntPtr dc, IntPtr clip, Each e, IntPtr p); [DllImport("user32", CharSet = CharSet.Unicode)] static extern bool GetMonitorInfoW(IntPtr m, ref MI i);
  // Which monitor is at an output, as RIG1001. The number of an output (DISPLAY2) is no name of it: Windows deals those out anew when monitors come back (monitors-away-1227-063857).
  static string At(string output) { var m = new DD(); m.cb = Marshal.SizeOf(typeof(DD)); if (!EnumDisplayDevicesW(output, 0, ref m, 0)) return "nobody"; var p = m.Id.Split('\\'); return p.Length > 1 ? p[1] : m.Id; }
  // What Windows' desktop lies on now: the monitor, its place and size, from left to right.
  public static string Now() { var l = new List<MI>(); EnumDisplayMonitors(IntPtr.Zero, IntPtr.Zero, delegate(IntPtr m, IntPtr dc, ref RECT r, IntPtr p) { var i = new MI(); i.cb = Marshal.SizeOf(typeof(MI)); if (GetMonitorInfoW(m, ref i)) l.Add(i); return true; }, IntPtr.Zero);
    l.Sort(delegate(MI a, MI b) { return a.All.L.CompareTo(b.All.L); }); var s = new List<string>(); foreach (var i in l) s.Add(string.Format("{0} {1}x{2} at {3},{4}{5}", At(i.Name), i.All.R - i.All.L, i.All.B - i.All.T, i.All.L, i.All.T, (i.Flags & 1) != 0 ? " first" : "")); return string.Join(" ; ", s.ToArray()); }
  // What is reserved on each, from left to right: left, top, right and bottom. Windows' taskbar and our bar each take theirs so.
  public static string Rooms() { var l = new List<MI>(); EnumDisplayMonitors(IntPtr.Zero, IntPtr.Zero, delegate(IntPtr m, IntPtr dc, ref RECT r, IntPtr p) { var i = new MI(); i.cb = Marshal.SizeOf(typeof(MI)); if (GetMonitorInfoW(m, ref i)) l.Add(i); return true; }, IntPtr.Zero);
    l.Sort(delegate(MI a, MI b) { return a.All.L.CompareTo(b.All.L); }); var s = new List<string>(); foreach (var i in l) s.Add(string.Format("{0} {1} {2} {3} {4}", At(i.Name), i.Work.L - i.All.L, i.Work.T - i.All.T, i.All.R - i.Work.R, i.All.B - i.Work.B)); return string.Join(" ; ", s.ToArray()); }
  public static int Count() { return Now().Split(new[] { " ; " }, StringSplitOptions.RemoveEmptyEntries).Length; }
  // Every output a driver has, and whether it is on the desktop.
  public static string Outputs() { var s = new List<string>(); for (int n = 0; ; n++) { var d = new DD(); d.cb = Marshal.SizeOf(typeof(DD)); if (!EnumDisplayDevicesW(null, n, ref d, 0)) break; var m = new DD(); m.cb = d.cb; bool has = EnumDisplayDevicesW(d.Name, 0, ref m, 0); s.Add(d.Name.Replace("\\\\.\\", "") + " " + d.Text + ((d.Flags & 1) != 0 ? " ON" : "") + (has ? " <" + m.Id + ">" : "")); } return string.Join(" ; ", s.ToArray()); }
  // The desktop on ours alone, side by side, left the first; the machine's own screen is taken off it. Written down by Windows, so it does the same when these come again.
  public static string Ours(int w, int h) { int at = 0; var said = new List<string>(); var own = new List<string>(); var ours = new SortedDictionary<string, string>();
    for (int n = 0; ; n++) { var d = new DD(); d.cb = Marshal.SizeOf(typeof(DD)); if (!EnumDisplayDevicesW(null, n, ref d, 0)) break; var o = new DD(); o.cb = d.cb; if (!EnumDisplayDevicesW(d.Name, 0, ref o, 0)) continue; if (d.Text != "Rig monitors") { if ((d.Flags & 1) != 0) own.Add(d.Name); } else ours.Add(At(d.Name), d.Name); }
    foreach (var our in ours) { var m = new DM(); m.Size = (short)Marshal.SizeOf(typeof(DM)); m.Fields = 0x20 | 0x80000 | 0x100000 | 0x400000; m.W = w; m.H = h; m.Hz = 60; m.X = at; said.Add(our.Key + ":" + ChangeDisplaySettingsExW(our.Value, ref m, IntPtr.Zero, 0x10000001 | (at == 0 ? 0x10 : 0), IntPtr.Zero)); at += w; }
    foreach (var name in own) { var m = new DM(); m.Size = (short)Marshal.SizeOf(typeof(DM)); m.Fields = 0x20 | 0x80000 | 0x100000; said.Add(name.Replace("\\\\.\\", "") + " off:" + ChangeDisplaySettingsExW(name, ref m, IntPtr.Zero, 0x10000001, IntPtr.Zero)); }
    said.Add("applied:" + Apply(null, IntPtr.Zero, IntPtr.Zero, 0, IntPtr.Zero)); return string.Join(" ", said.ToArray()); }
  [DllImport("user32")] public static extern bool IsIconic(IntPtr h); [DllImport("user32")] public static extern bool ShowWindow(IntPtr h, int how); [DllImport("user32")] static extern bool GetWindowRect(IntPtr h, out RECT r); [DllImport("user32")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int g, bool paint);
  public static string Lies(IntPtr h) { RECT r; if (!GetWindowRect(h, out r)) return "gone"; return (IsIconic(h) ? "MINIMISED " : "") + string.Format("{0}x{1} at {2},{3}", r.R - r.L, r.B - r.T, r.L, r.T); }
}
'@
# A scenario that lays out a kit moves C:\t aside, and moves it back at its end.
function Mon-Folder { foreach ($d in 'C:\t\monitors', 'C:\t-away\monitors') { if (Test-Path "$d\rig-monitors.exe") { return $d } }; throw 'NOT A RESULT: rig-monitors.exe is in neither of its places' }
function Monitors-Say { [Desk]::OwnChange(); $o = & "$(Mon-Folder)\rig-monitors.exe" @args 2>&1 | Out-String; [Desk]::OwnChange(); $o.Trim() }
# Signs and installs the driver and makes its device. No monitor is there yet.
function Monitors-Make {
  $c = New-SelfSignedCertificate -Type CodeSigningCert -Subject 'CN=Winmakase rig, this machine alone' -CertStoreLocation Cert:\LocalMachine\My -NotAfter (Get-Date).AddDays(2)
  foreach ($s in 'Root', 'TrustedPublisher') { $store = New-Object Security.Cryptography.X509Certificates.X509Store $s, 'LocalMachine'; $store.Open('ReadWrite'); $store.Add((New-Object Security.Cryptography.X509Certificates.X509Certificate2 (, $c.RawData))); $store.Close() }
  $signed = Set-AuthenticodeSignature -FilePath "$(Mon-Folder)\rig-monitors.cat" -Certificate $c -HashAlgorithm SHA256; Must 'set-up: the driver is signed in here' ($signed.Status -eq 'Valid') "$($signed.Status) $($signed.StatusMessage)"
  $said = (pnputil.exe /add-driver "$(Mon-Folder)\rig-monitors.inf" /install 2>&1 | Out-String).Trim() -replace '\s+', ' '; Must 'set-up: Windows takes the driver' ($LASTEXITCODE -in 0, 259, 3010) "exit $LASTEXITCODE $said"
  $w = [Diagnostics.Stopwatch]::StartNew(); $said = Monitors-Say make; Must 'set-up: the driver answers' ($LASTEXITCODE -eq 0) "$said, after $($w.ElapsedMilliseconds) ms"
}
# Bits 1, 2 and 4 say which are to be there. The driver is ready a moment after its device is.
function Monitors-Set([int]$Bits) { $script:monSaid = ''; $ms = Until 20 { $script:monSaid = Monitors-Say set $Bits; $LASTEXITCODE -eq 0 }; if ($ms -lt 0) { Must "set-up: the driver sets $Bits" $false $script:monSaid }; $script:monSaid }
# The rig asks for this when a scenario is over (Finish), so none has to. port-born left its three there, and session-taken was red for them in the same Windows (1227-161555).
function Monitors-Gone { try { $null = Monitors-Say set 0; $ms = Until 10 { [Mon]::Now() -notmatch 'RIG' }; if ($ms -lt 0) { "the rig's monitors are still there: $([Mon]::Now())" } } catch { "the rig's monitors: $_" } }
# All three there, side by side, and the machine's own screen off the desktop. Windows writes that down, so it is so again whenever the three are there.
function Monitors-Desk([int]$Wide, [int]$High) {
  $lies = "$($Wide)x$High at 0,0 first" # Not inside Until, which has a $w of its own.
  $said = Monitors-Set 7; $ms = Until 30 { @([Mon]::Outputs() -split ' ; ' | Where-Object { $_ -match '^DISPLAY\d+ Rig monitors.*<' }).Count -eq 3 }; Must 'set-up: Windows sees three monitors at the driver' ($ms -ge 0) "$said; after $ms ms: $([Mon]::Outputs())"
  [Desk]::OwnChange(); $said = [Mon]::Ours($Wide, $High); $ms = Until 20 { [Mon]::Count() -eq 3 -and [Mon]::Now() -match $lies }; [Desk]::OwnChange(); Must 'set-up: the desktop lies on the three alone' ($ms -ge 0) "$said; after $ms ms: $([Mon]::Now())"
}
function Shot-All([string]$Name) { Add-Type -AssemblyName System.Windows.Forms, System.Drawing; $s = [Windows.Forms.SystemInformation]::VirtualScreen; $i = New-Object Drawing.Bitmap $s.Width, $s.Height; $g = [Drawing.Graphics]::FromImage($i); try { $g.CopyFromScreen($s.X, $s.Y, 0, 0, $i.Size); $i.Save("$Out\$Name.png") } catch { "no shot of $($Name): $_" } finally { $g.Dispose(); $i.Dispose() } }
