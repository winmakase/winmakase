// Pretend Hyprland for the rig, over Hyprland's two IPC pipes (contract C1). Its answers are the ones recorded from the
// real stand-in (tests/contract/fixtures/replies.json, beside this program), so the shell is tested against what that really
// says. Only the monitor, read live, and which windows and workspaces there are get filled in.
// Built twice: fakehypr.exe is the server, hyprctl.exe the client.
//   emit NAME>>DATA   (a request of the rig's own) sends the event to every subscriber, contract C2
using System;
using System.Collections.Generic;
using System.IO;
using System.IO.Pipes;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using System.Web.Script.Serialization;
using Microsoft.Win32.SafeHandles;

static class FakeHypr
{
    [StructLayout(LayoutKind.Sequential)] struct RECT { public int L, T, R, B; }
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct MONITORINFOEX { public int Size; public RECT Monitor, Work; public uint Flags; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Device; }
    delegate bool EnumMonitorsProc(IntPtr m, IntPtr dc, IntPtr r, IntPtr l);
    [DllImport("user32")] static extern bool SetProcessDPIAware();
    [DllImport("user32")] static extern bool EnumDisplayMonitors(IntPtr dc, IntPtr clip, EnumMonitorsProc f, IntPtr l);
    [DllImport("user32", CharSet = CharSet.Unicode)] static extern bool GetMonitorInfoW(IntPtr m, ref MONITORINFOEX i);
    [DllImport("kernel32", CharSet = CharSet.Unicode, SetLastError = true)] static extern SafePipeHandle CreateNamedPipeW(string n, uint open, uint mode, uint max, uint o, uint i, uint t, IntPtr sa);
    [DllImport("kernel32", CharSet = CharSet.Unicode, SetLastError = true)] static extern IntPtr CreateFileW(string n, uint access, uint share, IntPtr sa, uint disposition, uint flags, IntPtr template);

    static readonly string Dir = Environment.GetEnvironmentVariable("XDG_RUNTIME_DIR") + "/hypr/" + Environment.GetEnvironmentVariable("HYPRLAND_INSTANCE_SIGNATURE");
    static readonly string LogPath = Environment.GetEnvironmentVariable("FAKEHYPR_LOG");
    static readonly object LogGate = new object(), StateGate = new object();
    static readonly List<NamedPipeServerStream> Subscribers = new List<NamedPipeServerStream>();
    static int active = 1, full = 0; // full: whether the active window covers the screen. "rig/fullscreen 2" says so, and 0 ends it
    static MONITORINFOEX monitor;
    // What the shell calls the display, once it has said so. The real stand-in takes its name too (contract C3), and the shell
    // finds a screen's workspace by it: without that it has no dock where a monitor has a name of its own.
    static string given;
    static string Name { get { return given ?? monitor.Device; } }

    // address, class, title, workspace
    static readonly string[][] Clients = {
        new[] { "1001", "muxel", "muxel - winmakase", "1" },
        new[] { "1002", "Chrome", "OwnerRez - Google Chrome", "2" },
        new[] { "1003", "msedge", "UAT - Microsoft Edge", "3" },
    };

    static void Log(string s)
    {
        if (LogPath == null) return;
        lock (LogGate) File.AppendAllText(LogPath, DateTime.Now.ToString("HH:mm:ss.fff ") + s + "\r\n");
    }

    static readonly JavaScriptSerializer Json = new JavaScriptSerializer();
    static Dictionary<string, object> recorded;

    // A recorded answer, or the first item of a recorded list, as a copy to fill in.
    static Dictionary<string, object> Like(string request)
    {
        var all = Json.Deserialize<object>(Json.Serialize(recorded[request])); var list = all as object[];
        return (Dictionary<string, object>)(list == null ? all : list[0]);
    }
    static void Set(Dictionary<string, object> o, params object[] pairs) { for (var i = 0; i < pairs.Length; i += 2) o[(string)pairs[i]] = pairs[i + 1]; }
    static Dictionary<string, object> Named(int id) { var o = (Dictionary<string, object>)Like("j/monitors")["activeWorkspace"]; Set(o, "address", id.ToString(), "id", id, "name", id.ToString()); return o; }

    static MONITORINFOEX Primary()
    {
        var found = new MONITORINFOEX();
        EnumDisplayMonitors(IntPtr.Zero, IntPtr.Zero, delegate(IntPtr m, IntPtr dc, IntPtr r, IntPtr l)
        {
            var i = new MONITORINFOEX { Size = Marshal.SizeOf(typeof(MONITORINFOEX)) };
            if (GetMonitorInfoW(m, ref i) && (found.Device == null || (i.Flags & 1) != 0)) found = i;
            return true;
        }, IntPtr.Zero);
        return found;
    }

    // Windows renames the display when it comes back (contract C3), so say so as Hyprland would. While there is none it
    // shows a placeholder called WinDisc, also for a moment during a resize; that isn't a monitor.
    static void WatchMonitor()
    {
        while (true)
        {
            Thread.Sleep(250);
            var now = Primary();
            if (now.Device == null || now.Device == "WinDisc" || now.Device == monitor.Device && now.Monitor.R == monitor.Monitor.R && now.Monitor.B == monitor.Monitor.B) continue;
            var was = Name; var old = monitor; monitor = now;
            Log("MONITOR " + now.Device + " " + now.Monitor.R + "x" + now.Monitor.B);
            if (now.Device == old.Device) continue;
            given = null; Renamed(was);
        }
    }

    static void Renamed(string was)
    {
        if (was == Name) return;
        Emit("monitoradded>>" + Name); Emit("monitoraddedv2>>0," + Name + ",Pretend display");
        for (var i = 1; i <= 4; i++) Emit("moveworkspacev2>>" + i + "," + i + "," + Name);
        Emit("monitorremoved>>" + was); Emit("focusedmonv2>>" + Name + "," + active);
    }

    static void TakeNames(string list)
    {
        foreach (Dictionary<string, object> s in Json.Deserialize<object[]>(list))
            if ((string)s["device"] == monitor.Device) { var was = Name; given = (string)s["name"]; Log("NAMED " + given); ThreadPool.QueueUserWorkItem(delegate { Renamed(was); }); }
    }

    static object Monitor()
    {
        var o = Like("j/monitors"); int w = monitor.Monitor.R, h = monitor.Monitor.B;
        Set(o, "id", 0, "name", Name, "description", "Pretend display", "width", w, "height", h, "x", 0, "y", 0, "activeWorkspace", Named(active), "focused", true, "availableModes", new[] { w + "x" + h + "@60.00Hz" });
        return o;
    }

    static object Workspace(int id)
    {
        var o = Like("j/workspaces"); var on = Array.FindAll(Clients, delegate(string[] c) { return c[3] == id.ToString(); });
        Set(o, "address", id.ToString(), "id", id, "name", id.ToString(), "monitor", Name, "monitorID", 0, "windows", on.Length, "lastwindow", "0x" + (on.Length > 0 ? on[0][0] : "0"), "lastwindowtitle", on.Length > 0 ? on[0][2] : "", "hasfullscreen", full != 0 && id == active);
        return o;
    }

    static object Client(string[] c)
    {
        var o = Like("j/clients");
        Set(o, "address", "0x" + c[0], "at", new[] { 10, 50 }, "size", new[] { monitor.Monitor.R - 20, monitor.Monitor.B - 60 }, "workspace", Named(int.Parse(c[3])), "monitor", 0, "class", c[1], "title", c[2], "initialClass", c[1], "initialTitle", c[2], "fullscreen", c[3] == active.ToString() ? full : 0, "fullscreenClient", c[3] == active.ToString() ? full : 0);
        return o;
    }

    static object Reply(string q)
    {
        q = q.Trim();
        if (q.StartsWith("emit ")) { Emit(q.Substring(5)); return "ok"; }
        if (q.StartsWith("j/monitors")) return new[] { Monitor() };
        if (q == "j/workspaces") return new[] { Workspace(1), Workspace(2), Workspace(3), Workspace(4) };
        if (q == "j/activeworkspace") return Workspace(active);
        if (q == "j/clients") return Array.ConvertAll(Clients, Client);
        if (q == "j/activewindow") { var on = Array.Find(Clients, delegate(string[] c) { return c[3] == active.ToString(); }); return on == null ? new Dictionary<string, object>() : Client(on); }
        if (q == "reload") { ThreadPool.QueueUserWorkItem(delegate { Emit("configreloaded>>"); }); return "ok"; }
        if (q.StartsWith("rig/fullscreen ")) { full = int.Parse(q.Substring(15)); Emit("fullscreen>>" + (full == 0 ? 0 : 1)); return "ok"; }
        if (q.StartsWith("winmakase/screens")) { TakeNames(q.Substring("winmakase/screens".Length)); return "ok"; }
        if (q.StartsWith("dispatch"))
        {
            var name = Regex.Match(q, "global\\(\"(.+?)\""); var to = Regex.Match(q, "workspace[^0-9]*([0-9]+)");
            if (name.Success) { Emit("globalshortcut>>" + name.Groups[1].Value + ",1"); Emit("globalshortcut>>" + name.Groups[1].Value + ",0"); }
            else if (to.Success) { active = int.Parse(to.Groups[1].Value); ThreadPool.QueueUserWorkItem(delegate { Emit("workspace>>" + active); Emit("workspacev2>>" + active + "," + active); }); }
            return "ok";
        }
        if (recorded.ContainsKey(q)) return recorded[q];
        Log("UNKNOWN " + q);
        return "unknown request";
    }

    static string Answer(string q) { var r = Reply(q); return r as string ?? Json.Serialize(r); }

    static void Emit(string e)
    {
        Log("EVENT " + e);
        var bytes = Encoding.UTF8.GetBytes(e + "\n");
        lock (Subscribers) for (var i = Subscribers.Count - 1; i >= 0; i--)
            try { Subscribers[i].Write(bytes, 0, bytes.Length); Subscribers[i].Flush(); } catch { Subscribers.RemoveAt(i); }
    }

    static NamedPipeServerStream Listen(string name)
    {
        var pipe = CreateNamedPipeW("\\\\.\\pipe\\" + name, 3u | 0x40000000u, 0u, 255, 65536, 65536, 0, IntPtr.Zero);
        if (pipe.IsInvalid) throw new IOException("CreateNamedPipe " + Marshal.GetLastWin32Error() + " " + name);
        return new NamedPipeServerStream(PipeDirection.InOut, true, false, pipe);
    }

    static void Serve(NamedPipeServerStream s)
    {
        try
        {
            var buffer = new byte[65536]; var n = s.Read(buffer, 0, buffer.Length); var q = Encoding.UTF8.GetString(buffer, 0, n);
            Log("REQUEST " + q);
            var reply = q.StartsWith("[[BATCH]]") ? string.Join("\n\n\n", Array.ConvertAll(q.Substring(9).Split(';'), Answer)) : Answer(q);
            var bytes = Encoding.UTF8.GetBytes(reply); s.Write(bytes, 0, bytes.Length); s.Flush(); s.WaitForPipeDrain();
            s.Disconnect(); // the client reads until the connection closes
        }
        catch (Exception e) { Log("ERROR " + e.Message); }
        finally { s.Dispose(); }
    }

    static int Ctl(string[] args)
    {
        var json = false; var batch = false; var rest = new List<string>();
        foreach (var a in args) { if (a == "-j") json = true; else if (a == "--batch") batch = true; else rest.Add(a); }
        var q = string.Join(" ", rest); var prefix = json ? "j/" : "";
        q = batch ? "[[BATCH]]" + string.Join(";", Array.ConvertAll(q.Split(';'), delegate(string p) { return prefix + p.Trim(); })) : prefix + q;
        using (var pipe = new FileStream(new SafeFileHandle(CreateFileW("\\\\.\\pipe\\" + Dir + "/.socket.sock", 0xC0000000u, 0, IntPtr.Zero, 3, 0, IntPtr.Zero), true), FileAccess.ReadWrite, 1))
        {
            var bytes = Encoding.UTF8.GetBytes(q); pipe.Write(bytes, 0, bytes.Length); pipe.Flush();
            var all = new MemoryStream(); var buffer = new byte[8192];
            try { int n; while ((n = pipe.Read(buffer, 0, buffer.Length)) > 0) all.Write(buffer, 0, n); } catch (IOException) { }
            Console.Out.Write(Encoding.UTF8.GetString(all.ToArray()));
        }
        return 0;
    }

    static int Main(string[] args)
    {
        if (Path.GetFileNameWithoutExtension(System.Reflection.Assembly.GetExecutingAssembly().Location).ToLower() == "hyprctl") return Ctl(args);
        SetProcessDPIAware();
        monitor = Primary();
        recorded = (Dictionary<string, object>)Json.Deserialize<Dictionary<string, object>>(File.ReadAllText(Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "replies.json")))["replies"];
        Directory.CreateDirectory(Dir);
        new Thread(WatchMonitor).Start();
        new Thread(delegate() { while (true) { var s = Listen(Dir + "/.socket2.sock"); s.WaitForConnection(); Log("SUBSCRIBER"); lock (Subscribers) Subscribers.Add(s); } }).Start();
        for (var i = 0; i < 6; i++) new Thread(delegate() { while (true) { var s = Listen(Dir + "/.socket.sock"); s.WaitForConnection(); Serve(s); } }).Start();
        Thread.Sleep(Timeout.Infinite);
        return 0;
    }
}
