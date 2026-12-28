// The volume of Windows' default output, asked of Windows itself: Vol.exe reads, Vol.exe 0.37 0 sets volume and mute. Vol.exe of 1234 does it for what process 1234 plays.
using System; using System.Globalization; using System.Runtime.InteropServices;
[ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")] class Enumerator { }
[Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IEnumerator { [PreserveSig] int EnumAudioEndpoints(int flow, int states, out ICollection all); [PreserveSig] int GetDefaultAudioEndpoint(int flow, int role, out IDevice device); }
[Guid("0BD7A1BE-7A1A-44DB-8397-CC5392387B5E"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface ICollection { [PreserveSig] int GetCount(out int count); }
[Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IDevice { [PreserveSig] int Activate(ref Guid id, int context, IntPtr p, [MarshalAs(UnmanagedType.IUnknown)] out object o); int OpenPropertyStore(); [PreserveSig] int GetId([MarshalAs(UnmanagedType.LPWStr)] out string id); }
[Guid("5CDF2C82-841E-4546-9722-0CF74078229A"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IVolume { int a(); int b(); int c(); int d(); [PreserveSig] int SetMasterVolumeLevelScalar(float level, IntPtr context); int e(); [PreserveSig] int GetMasterVolumeLevelScalar(out float level); int f(); int g(); int h(); int i(); [PreserveSig] int SetMute([MarshalAs(UnmanagedType.Bool)] bool muted, IntPtr context); [PreserveSig] int GetMute([MarshalAs(UnmanagedType.Bool)] out bool muted); }
[Guid("77AA99A0-1BD6-484F-8BC7-2C654C9A9B6F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface ISessions { int a(); int b(); [PreserveSig] int GetSessionEnumerator(out ISessionList list); }
[Guid("E2F5BB11-0570-40CA-ACDD-3AA01277DEE8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface ISessionList { [PreserveSig] int GetCount(out int count); [PreserveSig] int GetSession(int index, [MarshalAs(UnmanagedType.IUnknown)] out object session); }
[Guid("BFB7FF88-7239-4FC9-8FA2-07C950BE9C6D"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface ISession { int a(); int b(); int c(); int d(); int e(); int f(); int g(); int h(); int i(); int j(); int k(); [PreserveSig] int GetProcessId(out int process); }
[Guid("87CE5498-68D6-44E5-9215-6DA47EF883D8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface ISessionVolume { [PreserveSig] int SetMasterVolume(float level, IntPtr context); [PreserveSig] int GetMasterVolume(out float level); [PreserveSig] int SetMute([MarshalAs(UnmanagedType.Bool)] bool muted, IntPtr context); [PreserveSig] int GetMute([MarshalAs(UnmanagedType.Bool)] out bool muted); }
static class Vol {
  static int Of(IEnumerator e, string[] a) {
    IDevice d; if (e.GetDefaultAudioEndpoint(0, 0, out d) != 0) { Console.WriteLine("none"); return 1; }
    var g = typeof(ISessions).GUID; object o; d.Activate(ref g, 23, IntPtr.Zero, out o); ISessionList list; ((ISessions)o).GetSessionEnumerator(out list); int n; list.GetCount(out n);
    for (int s = 0; s < n; s++) { object x; int p; list.GetSession(s, out x); ((ISession)x).GetProcessId(out p); if (p != int.Parse(a[1])) continue;
      var v = (ISessionVolume)x; if (a.Length == 4) { v.SetMasterVolume(float.Parse(a[2], CultureInfo.InvariantCulture), IntPtr.Zero); v.SetMute(a[3] == "1", IntPtr.Zero); }
      float l; bool q; v.GetMasterVolume(out l); v.GetMute(out q); Console.WriteLine(l.ToString("0.00", CultureInfo.InvariantCulture) + " " + (q ? "muted" : "on")); return 0; }
    Console.WriteLine("none"); return 1; }
  static int Main(string[] a) { var e = (IEnumerator)new Enumerator(); if (a.Length > 0 && a[0] == "of") return Of(e, a); ICollection o, i; int n = 0, m = 0; if (e.EnumAudioEndpoints(0, 1, out o) == 0) o.GetCount(out n); if (e.EnumAudioEndpoints(1, 1, out i) == 0) i.GetCount(out m);
  if (a.Length == 1) { for (int r = 0; r < 3; r++) { IDevice x; string s = "none"; if (e.GetDefaultAudioEndpoint(0, r, out x) == 0) x.GetId(out s); Console.WriteLine(s); } return 0; }
  IDevice d; if (e.GetDefaultAudioEndpoint(0, 0, out d) != 0) { Console.WriteLine("none outputs " + n + " inputs " + m); return 1; }
  var g = typeof(IVolume).GUID; object v; d.Activate(ref g, 23, IntPtr.Zero, out v); var w = (IVolume)v; string id; d.GetId(out id);
  if (a.Length == 2) { w.SetMasterVolumeLevelScalar(float.Parse(a[0], CultureInfo.InvariantCulture), IntPtr.Zero); w.SetMute(a[1] == "1", IntPtr.Zero); }
  float l; bool q; w.GetMasterVolumeLevelScalar(out l); w.GetMute(out q); Console.WriteLine(l.ToString("0.00", CultureInfo.InvariantCulture) + " " + (q ? "muted" : "on") + " " + id + " outputs " + n + " inputs " + m); return 0; } }
