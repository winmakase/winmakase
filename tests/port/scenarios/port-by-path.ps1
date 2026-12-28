# Red means: a command looking for the shell as it starts can leave it unreachable until the next start.
# Must have run: quickshell, qs, winmakase-hypr
# A ping can catch the directory before it becomes a junction, leaving no link as in cmds-type-this.
# Hold the same right as a directory search until the bar comes up. No shell changes or extra privileges.
Start-Hypr
Add-Type @'
using System;
using System.Runtime.InteropServices;
using System.Threading;
using Microsoft.Win32.SafeHandles;
public sealed class PathReader : IDisposable {
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)]
    static extern SafeFileHandle CreateFile(string path, uint access, uint share, IntPtr sa, uint creation, uint flags, IntPtr template);
    readonly Thread worker;
    volatile bool stop;
    SafeFileHandle dir;
    public int Error { get; private set; }
    public PathReader(string path) {
        worker = new Thread(() => {
            while (!stop) {
                // FILE_LIST_DIRECTORY, share read/write/delete, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS.
                dir = CreateFile(path, 1, 7, IntPtr.Zero, 3, 0x02000000, IntPtr.Zero);
                if (!dir.IsInvalid) { Error = 0; return; }
                Error = Marshal.GetLastWin32Error();
                dir.Dispose();
                if (Error != 2 && Error != 3 && Error != 32) return;
            }
        });
        worker.IsBackground = true;
        worker.Start();
    }
    public bool Held { get { return !worker.IsAlive && dir != null && !dir.IsInvalid; } }
    public void Dispose() {
        stop = true;
        worker.Join();
        if (dir != null) dir.Dispose();
    }
}
'@
# The path ID is the MD5 of the absolute config name, with forward slashes.
$hash = [Security.Cryptography.MD5]::Create()
try { $id = [BitConverter]::ToString($hash.ComputeHash([Text.Encoding]::UTF8.GetBytes('C:/t/omarchy/shell/shell.qml'))).Replace('-', '').ToLowerInvariant() } finally { $hash.Dispose() }
$link = "C:\t\run\quickshell\by-path\$id"
Must 'set-up: a fresh runtime directory' (!(Test-Path -LiteralPath $link))
$reader = [PathReader]::new($link)
try {
    $script:shell = Start-Process C:\t\qs\bin\quickshell.exe -ArgumentList '--no-color -n -p /t/omarchy/shell' -PassThru -NoNewWindow -RedirectStandardOutput "$Out\shell.txt" -RedirectStandardError "$Out\shell.err.txt"
    $null = [Desk]::Keep($script:shell)
    $shown = Until 45 { !(Shell-Alive) -or (Select-String -LiteralPath "$Out\shell.txt" -SimpleMatch 'startup-reveal-done' -Quiet) }
    Must 'shell drew the bar and uncovered the desktop' ($shown -ge 0 -and (Shell-Alive) -and (Strip) -gt 0) "$(Strip) px"
    Check 'a reader opened the directory during startup' $reader.Held "open error $($reader.Error)"
} finally { $reader.Dispose() }
Check 'by-path leads to an instance' (Test-Path "$link\*\instance.lock")
$pong = Ipc shell ping
Check 'ping reaches the shell after the reader exits' ($pong -match 'ok|pong') $pong
$ready = Ipc shell desktopReady
Check 'desktopReady reaches the shell' ($ready -match 'true') $ready
