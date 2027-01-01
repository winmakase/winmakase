# The Explorer operation windows and the windows a general rule must leave tiled.
# Must have run: winmakase-hypr
# Wants a new Windows: disposable scratch repository, recycle bin, clipboard and inbox programs
# Takes long: several thousand real file operations and cold app starts.
if (!(Test-Path C:\box\winmakase-test-machine.txt)) { throw 'NOT A RESULT: guest only' }
if (!$rigPerson) { throw 'NOT A RESULT: needs -Person for ordinary windows' }
. C:\t\tiler\behind.ps1
. C:\t\hypr\tools.ps1
. $asNoren
Add-Type -AssemblyName System.Windows.Forms
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class CopyFrame {
    [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("kernel32")] static extern uint GetCurrentProcessId();
    [DllImport("kernel32")] static extern IntPtr OpenProcess(uint rights, bool inherit, uint pid);
    [DllImport("kernel32")] static extern bool CloseHandle(IntPtr h);
    [DllImport("advapi32")] static extern bool OpenProcessToken(IntPtr p, uint rights, out IntPtr t);
    [DllImport("advapi32")] static extern bool GetTokenInformation(IntPtr t, int what, out int value, int length, out int used);
    [DllImport("user32")] static extern bool IsHungAppWindow(IntPtr h);
    [DllImport("user32")] static extern int GetSystemMetrics(int index);
    [DllImport("user32")] static extern bool SystemParametersInfoW(int action,int n,out Rect rect,int flags);
    [StructLayout(LayoutKind.Sequential)] struct Rect { public int x,y,r,b; }
    [StructLayout(LayoutKind.Sequential)] struct Limits {
        public int reservedX,reservedY,fullX,fullY,atX,atY,minX,minY,maxX,maxY;
    }
    [DllImport("user32")] static extern IntPtr SendMessageTimeoutW(IntPtr h,uint msg,IntPtr w,ref Limits data,uint flags,uint ms,out IntPtr result);
    static bool Ordinary(IntPtr h) {
        uint pid;
        if(GetWindowThreadProcessId(h,out pid)==0 || pid==GetCurrentProcessId()) return false;
        IntPtr p=OpenProcess(0x1000,false,pid), t=IntPtr.Zero;
        if(p==IntPtr.Zero) return false;
        try {
            int high,used;
            return OpenProcessToken(p,8,out t) && GetTokenInformation(t,20,out high,4,out used) && high==0;
        } finally { if(t!=IntPtr.Zero) CloseHandle(t); CloseHandle(p); }
    }
    static Limits Defaults() {
        Rect r;
        SystemParametersInfoW(48,0,out r,0);
        return new Limits { fullX=r.r-r.x, fullY=r.b-r.y, atX=r.x, atY=r.y,
            minX=GetSystemMetrics(34), minY=GetSystemMetrics(35), maxX=GetSystemMetrics(59), maxY=GetSystemMetrics(60) };
    }
    static bool Send(IntPtr h,uint msg,ref Limits data) {
        IntPtr result;
        return SendMessageTimeoutW(h,msg,IntPtr.Zero,ref data,0x23,5,out result)!=IntPtr.Zero;
    }
    static long Micros(long start) {
        return (System.Diagnostics.Stopwatch.GetTimestamp()-start)*1000000/System.Diagnostics.Stopwatch.Frequency;
    }
    public static string Track(long handle) {
        var h=new IntPtr(handle);
        if(!Ordinary(h)) return "track=skipped-high-or-unknown";
        var data=Defaults();
        if(IsHungAppWindow(h) || !Send(h,0,ref data)) return "track=busy";
        long start=System.Diagnostics.Stopwatch.GetTimestamp();
        bool ok=Send(h,0x24,ref data);
        long us=Micros(start);
        if(!ok) return "track=timeout us="+us;
        return String.Format("min={0}x{1} max={2}x{3} fixedAxis={4} us={5}", data.minX,data.minY,data.maxX,data.maxY,
            (data.minX>1 && data.minX==data.maxX)||(data.minY>1 && data.minY==data.maxY),us);
    }
    public static string Batch(long[] handles) {
        var defaults=Defaults();
        int ok=0, busy=0, high=0, control=0;
        long total=0,worst=0, check=0;
        long begin=System.Diagnostics.Stopwatch.GetTimestamp();
        foreach(long handle in handles) {
            var h=new IntPtr(handle);
            if(!Ordinary(h)) { high++; continue; }
            var data=defaults;
            long pre=System.Diagnostics.Stopwatch.GetTimestamp();
            if(IsHungAppWindow(h) || !Send(h,0,ref data)) { busy++; continue; }
            check+=Micros(pre);
            long start=System.Diagnostics.Stopwatch.GetTimestamp();
            bool sent=Send(h,0x24,ref data);
            long us=Micros(start);
            total+=us; worst=Math.Max(worst,us);
            if(sent) ok++;
            if(sent && data.minX==487 && data.maxX==487 && data.maxY>data.minY) control++;
        }
        return String.Format("tried={0} answered={1} busy={2} skipped={3} knownWidth={4} trackUs={5} worstUs={6} checkUs={7} allUs={8}",
            handles.Length,ok,busy,high,control,total,worst,check,Micros(begin));
    }
    [DllImport("user32")] static extern uint GetWindowLongW(IntPtr h, int index);
    [DllImport("user32")] static extern IntPtr GetWindow(IntPtr h, int which);
    [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32")] static extern IntPtr GetSystemMenu(IntPtr h, bool revert);
    [DllImport("user32")] static extern uint GetMenuState(IntPtr menu, uint id, uint by);
    public static string Bits(long handle) {
        var h = new IntPtr(handle);
        uint s = GetWindowLongW(h,-16), ex = GetWindowLongW(h,-20);
        var owner = GetWindow(h,4);
        uint m = Ordinary(h) ? GetMenuState(GetSystemMenu(h,false),0xf030,0) : UInt32.MaxValue;
        return String.Format("style={0:X8} ex={1:X8} owner={2:X} visibleOwner={3} thick={4} maxBox={5} maxMenu={6}",
            s,ex,owner.ToInt64(),owner!=IntPtr.Zero && IsWindowVisible(owner),
            (s & 0x40000)!=0, (s & 0x10000)!=0, m==UInt32.MaxValue?"absent":(m & 3)==0?"enabled":"disabled");
    }
}
'@
function Copy-Client([long]$H) {
    Hyprctl clients | ForEach-Object { $_ } | Where-Object { $_.address -eq ('0x' + $H.ToString('x')) } | Select-Object -First 1
}
$tracks = @{}
function Record-Frame($Label, $Win) {
    $h = [long]$Win.Handle
    $identity = "$h/$($Win.Process)"
    if (!$tracks.ContainsKey($identity)) { $tracks[$identity] = [CopyFrame]::Track($h) }
    $facts = "$([CopyFrame]::Bits($h)) $($tracks[$identity])"
    $null = Until 2 { (Copy-Client $h) -or -not [Desk]::Describe([IntPtr]$h).Class }
    $client = Copy-Client $h
    $listedOwner = if ($facts -match 'owner=([0-9A-F]+) ' -and $Matches[1] -ne '0') { [bool](Copy-Client ([Convert]::ToInt64($Matches[1],16))) } else { $false }
    $script:frameResult = $client
    Note $Label ("hwnd={0:X} native={1} {2} listedOwner={3} client={4} float={5} size={6}x{7}" -f $h,$Win.Class,$facts,$listedOwner,$client.class,$client.floating,$Win.W,$Win.H)
}
function Visit-Folder($Folder) {
    $browser.Open($Folder)
    $ms = Until 12 {
        $script:folderView = @($browser.Windows() | Where-Object { $_.Document.Folder.Self.Path -eq $Folder })[0]
        $folderView -and (Front).Handle -eq [long]$folderView.HWND -and (Copy-Client $folderView.HWND)
    }
    if ($ms -lt 0) { throw 'NOT A RESULT: scratch folder did not come to the front' }
}
function Return-ToFolder($Folder) {
    # Closing a progress window can put the rig console in front. Return to
    # the original Explorer window before starting another operation.
    if ($folderView.Document.Folder.Self.Path -ne $Folder) { throw 'NOT A RESULT: scratch folder changed' }
    $h = [long]$folderView.HWND
    if ((Front).Handle -eq $h) { return }
    $w = [Desk]::Describe([IntPtr]$h)
    if ($w.Class -ne 'CabinetWClass' -or (Copy-Client $h).class -ne 'explorer') { throw 'NOT A RESULT: scratch folder gone' }
    # A non-elevated focus request can be refused while the admin console
    # is in front. Click the exposed title strip as a person would.
    $x = [int]($w.X + $w.W * 0.6)
    $y = $w.Y + 24
    if ([Desk]::At($x,$y).Handle -ne $h) { throw 'NOT A RESULT: scratch folder covered' }
    Note 'return to folder' "after progress, target hwnd=$h at $x,$y"
    Click $x $y
    if ((Until 4 { (Front).Handle -eq $h -and $folderView.Document.Folder.Self.Path -eq $Folder }) -lt 0) {
        throw 'NOT A RESULT: scratch folder did not regain focus'
    }
}
function Send-Files($Folder, [string[]]$Items, [bool]$Cut) {
    $files = New-Object Collections.Specialized.StringCollection
    $files.AddRange($Items)
    $data = New-Object Windows.Forms.DataObject
    $data.SetFileDropList($files)
    $effect = New-Object IO.MemoryStream
    $effect.WriteByte($(if ($Cut) { 2 } else { 1 }))
    $effect.SetLength(4)
    $effect.Position = 0
    $data.SetData('Preferred DropEffect', $effect)
    [Windows.Forms.Clipboard]::SetDataObject($data,$true)
    if ((Front).Handle -ne $folderView.HWND -or $folderView.Document.Folder.Self.Path -ne $Folder) { throw 'NOT A RESULT: wrong paste target' }
    Chord @(0x11,0x56)
}
function Explorer-Frames {
    $ids = @(Get-Process explorer | ForEach-Object { $_.Id })
    [Desk]::Visible() | Where-Object { $_.Process -in $ids -and $_.W -gt 150 -and $_.H -gt 70 -and $_.Class -ne 'CabinetWClass' }
}
function Observe-Operation($Label, [scriptblock]$Act, [scriptblock]$Done, [switch]$Question) {
    $oldWindows = @((Explorer-Frames) | ForEach-Object { $_.Handle })
    $script:observed = @{}
    $script:managed = @()
    & $Act
    $ms = Until 65 {
        foreach ($item in (Explorer-Frames)) {
            if ($item.Handle -in $oldWindows -or $observed.ContainsKey($item.Handle)) { continue }
            $observed[$item.Handle] = $item.Class
            Record-Frame $Label $item
            if ($frameResult) { $script:managed += $frameResult }
        }
        if ($Question) { return (Front) -and $observed.ContainsKey((Front).Handle) }
        & $Done
    }
    if ($Question -and $ms -ge 0) {
        if (!$observed.ContainsKey((Front).Handle)) { throw 'NOT A RESULT: question lost focus' }
        Chord @(0x1b)
    }
    $gone = Until 12 { -not @(Explorer-Frames | Where-Object { $observed.ContainsKey($_.Handle) }) }
    Check "$Label completed or cancelled" ($ms -ge 0 -and $gone -ge 0) "after $ms ms, closed $gone ms"
    Check "$Label had an Explorer window" ($observed.Count -gt 0) "$($observed.Values -join ', ')"
    $tiles = @($managed | Where-Object { !$_.floating })
    Check "$Label leaves the tiles alone" (!$tiles.Count -and ($Label -ne 'copy' -or $managed.Count -gt 0)) "$($tiles.Count) tiles among $($managed.Count) clients"
}
$freeMB = [int]((Get-PSDrive C).Free / 1MB)
Note 'free MB before' $freeMB
Must 'set-up: room for a large copy' ($freeMB -gt 1600)
$bench = Join-Path 'C:\t\run' ('transfer-' + [guid]::NewGuid().ToString('N'))
$null = New-Item -ItemType Directory -Path $bench
# Scratch Git repository for items that Explorer moves or recycles.
$gitApp = (Get-Command git.exe -ErrorAction SilentlyContinue).Source
if (!$gitApp -and (Test-Path C:\git\cmd\git.exe)) { $gitApp = 'C:\git\cmd\git.exe' }
if (!$gitApp -and (Test-Path C:\t\cmds\git\git-2.56.1.tar.gz)) {
    $null = New-Item -ItemType Directory -Path "$bench\portable"
    & "$env:SystemRoot\System32\tar.exe" -xf C:\t\cmds\git\git-2.56.1.tar.gz -C "$bench\portable"
    if (Test-Path "$bench\portable\cmd\git.exe") { $gitApp = "$bench\portable\cmd\git.exe" }
}
$inGit = $false
if ($gitApp) {
    & $gitApp -C $bench init -q
    $inGit = $LASTEXITCODE -eq 0 -and (Test-Path "$bench\.git\HEAD")
}
Note 'scratch git' $inGit
# One foreign UI thread with sixty independent windows, one locking its width only.
# Measure the query separately from creation, the safety checks and PowerShell.
Add-Type -ReferencedAssemblies System.Windows.Forms,System.Drawing -OutputType WindowsApplication -OutputAssembly "$bench\sample.exe" -TypeDefinition @'
using System;
using System.IO;
using System.Windows.Forms;
using System.Runtime.InteropServices;
class TestFrame : Form {
    [DllImport("kernel32", CharSet=CharSet.Unicode, SetLastError=true)]
    static extern Microsoft.Win32.SafeHandles.SafeFileHandle CreateFileW(string name, uint access, uint share, IntPtr sa, uint action, uint flags, IntPtr template);
    public static bool Denied(string path) {
        using (var dir = CreateFileW(path,2,7,IntPtr.Zero,3,0x02000000,IntPtr.Zero)) {
            int reason = Marshal.GetLastWin32Error();
            return dir.IsInvalid && reason==5;
        }
    }
    bool fixedX;
    protected override void WndProc(ref Message m) {
        base.WndProc(ref m);
        if(fixedX && m.Msg==0x24) {
            Marshal.WriteInt32(m.LParam,24,487);
            Marshal.WriteInt32(m.LParam,32,487);
        }
    }
    [STAThread] static void Main() {
        string dir=AppDomain.CurrentDomain.BaseDirectory;
        if(Denied(Environment.GetFolderPath(Environment.SpecialFolder.Windows)))
            File.WriteAllText(Path.Combine(dir,"denied.txt"),"denied");
        string[] ids=new string[60];
        for(int i=0;i<60;i++) {
            var frame=new TestFrame { fixedX=i==0, Width=487,Height=260,ShowInTaskbar=false };
            frame.Show();
            ids[i]=frame.Handle.ToInt64().ToString();
        }
        // The first handle is the only fixed-width control. Do not expose it
        // until this thread has entered its pump and drained startup messages.
        EventHandler ready=null;
        ready=delegate {
            Application.Idle-=ready;
            File.WriteAllLines(Path.Combine(dir,"windows.txt"),ids);
        };
        Application.Idle+=ready;
        Application.Run();
    }
}
'@
$batchProcess = Start-Process "$bench\sample.exe" -PassThru
try {
    $ready = Until 12 { (Test-Path "$bench\windows.txt") -and @(Get-Content "$bench\windows.txt").Count -eq 60 }
    if ($ready -ge 0) {
        $handles60 = [long[]](Get-Content "$bench\windows.txt")
        $batchResult = [CopyFrame]::Batch($handles60)
        Note 'sixty' $batchResult
        Check 'one known width reported across processes' ($batchResult -match 'knownWidth=1 ') $batchResult
    } else { Note 'sixty' 'fixture did not appear' }
} finally {
    if (!$batchProcess.HasExited) { $batchProcess.Kill(); $null = $batchProcess.WaitForExit(5000) }
}
$fromDir = "$bench\from"; $toDir = "$bench\to"; $movedDir = "$bench\moved"
$null = New-Item -ItemType Directory -Path $fromDir,$toDir,$movedDir
$buf = New-Object byte[] 1MB
(New-Object Random).NextBytes($buf)
$large = [IO.File]::Create("$fromDir\large.bin")
try { for ($i = 0; $i -lt 256; ++$i) { $large.Write($buf,0,$buf.Length) } } finally { $large.Dispose() }
# A large file alone can finish before Explorer shows progress even on a VM.
for ($i = 1; $i -le 3000; ++$i) { [IO.File]::WriteAllText("$fromDir\$i.txt",'fixture') }
$browser = New-Object -ComObject Shell.Application
Start-Hypr
Visit-Folder $toDir
Record-Frame 'folder' (Front)
Check 'Explorer folder tiles' ($frameResult -and !$frameResult.floating)
$copyItems = [IO.Directory]::GetFiles($fromDir)
Observe-Operation 'copy' { Send-Files $toDir $copyItems $false } { [IO.Directory]::GetFiles($toDir).Length -eq $copyItems.Length }
Must 'large file arrived intact' ((Test-Path "$toDir\large.bin") -and (Get-FileHash "$fromDir\large.bin").Hash -eq (Get-FileHash "$toDir\large.bin").Hash)
Return-ToFolder $toDir
Observe-Operation 'replace or skip' { Send-Files $toDir @("$fromDir\1.txt") $false } {} -Question
Visit-Folder $movedDir
$moveItems = [IO.Directory]::GetFiles($toDir)
Observe-Operation 'move' { Send-Files $movedDir $moveItems $true } { [IO.Directory]::GetFiles($movedDir).Length -eq $moveItems.Length -and ![IO.Directory]::GetFiles($toDir).Length }
if ($inGit) { Return-ToFolder $movedDir }
if ($inGit -and $folderView.Document.Folder.Self.Path -eq $movedDir -and (Front).Handle -eq $folderView.HWND) {
    $null = Until 15 { $folderView.Document.Folder.Items().Count -eq $moveItems.Length }
    $folderView.Document.SelectItem($folderView.Document.Folder.ParseName('1.txt'),21)
    Chord @(0x11,0x41)
    $allSelected = Until 8 { $folderView.Document.SelectedItems().Count -eq $moveItems.Length }
    if ($allSelected -ge 0 -and $moveItems.Length -eq 3001 -and $folderView.Document.Folder.Self.Path -eq $movedDir -and (Front).Handle -eq $folderView.HWND) {
        Observe-Operation 'delete' { Chord @(0x2e) } { ![IO.Directory]::GetFiles($movedDir).Length }
    } else { Note 'delete' 'pending, could not verify scratch selection' }
} else { Note 'delete' 'pending, no scratch Git or folder not active' }
# Ask only for a handle to the existing directory with FILE_ADD_FILE. No file is created.
# Skip the paste unless Windows itself refused that right to this guest.
if ((Test-Path "$bench\denied.txt") -and $batchResult -match 'knownWidth=1 ') {
    $token = 'copy-' + [guid]::NewGuid().ToString('N') + '.txt'
    [IO.File]::WriteAllText("$bench\$token",'fixture')
    Visit-Folder $env:SystemRoot
    Observe-Operation 'permission' { Send-Files $env:SystemRoot @("$bench\$token") $false } {} -Question
    Check 'nothing was written' (!(Test-Path "$env:SystemRoot\$token"))
} else { Note 'permission' 'skipped, no proof Windows denies writes' }
# Include windows outside the tree, such as video always on top.
function Top-Frames {
    [Desk]::Visible() | Where-Object { $_.W -gt 120 -and $_.H -gt 65 -and $_.Class -notmatch '^(noren-|tooltips_class32|#32768|Dwm|SysShadow)' }
}
function Sample-Program($Label, [scriptblock]$Launch, [switch]$Cancel) {
    $beforeWindows = @((Top-Frames) | ForEach-Object { $_.Handle })
    try {
        & $Launch
        $ms = Until 8 {
            $script:newFrames = @((Top-Frames) | Where-Object { $_.Handle -notin $beforeWindows })
            $newFrames.Count -gt 0
        }
        if ($ms -lt 0) { Note $Label 'no new window'; return }
        foreach ($item in $newFrames) { Record-Frame $Label $item }
        if ($Cancel -and (Front).Handle -in $newFrames.Handle) {
            Chord @(0x1b)
            $null = Until 4 { (Front).Handle -notin $newFrames.Handle }
        }
    } catch { Note $Label "unavailable at line $($_.InvocationInfo.ScriptLineNumber)" }
}
Visit-Folder $fromDir
if ($folderView.Document.Folder.ParseName('1.txt')) {
    $folderView.Document.SelectItem($folderView.Document.Folder.ParseName('1.txt'),21)
    if ((Until 4 { $folderView.Document.SelectedItems().Count -eq 1 -and (Front).Handle -eq $folderView.HWND }) -ge 0) {
        Sample-Program 'file properties' { Chord @(0x12,0x0d) } -Cancel
    }
}
Sample-Program 'open with' { Start-Process rundll32.exe -ArgumentList "shell32.dll,OpenAs_RunDLL $fromDir\1.txt" } -Cancel
Sample-Program 'run' { $browser.FileRun() } -Cancel
Sample-Program 'installer help' { Start-Process msiexec.exe -ArgumentList '/?' } -Cancel
Sample-Program 'task manager' { Start-Process taskmgr.exe }
Sample-Program 'console' { Start-Process conhost.exe -ArgumentList 'cmd.exe /k' }
Sample-Program 'terminal' { Start-Process wt.exe -ArgumentList '-w new cmd.exe' }
Sample-Program 'editor' { Start-Process notepad.exe }
Sample-Program 'paint' { Start-Process mspaint.exe }
Sample-Program 'settings' { Start-Process 'ms-settings:' }
Sample-Program 'information' { Start-Process msinfo32.exe }
Sample-Program 'character map' { Start-Process charmap.exe }
Sample-Program 'legacy editor' { Start-Process powershell_ise.exe -ArgumentList '-NoProfile' }
Sample-Program 'snipping tool' { Start-Process SnippingTool.exe }
Sample-Program 'media player' { Start-Process "$env:ProgramFiles\Windows Media Player\wmplayer.exe" }
Sample-Program 'clock' { Start-Process 'ms-clock:' }
Sample-Program 'photos' { Start-Process 'ms-photos:' }
Sample-Program 'control panel' { Start-Process control.exe }
# A local video generated by a canvas. A real space press requests picture in picture.
$edgePath = "$([Environment]::GetFolderPath('ProgramFilesX86'))\Microsoft\Edge\Application\msedge.exe"
if (Test-Path $edgePath) {
    [IO.File]::WriteAllText("$bench\movie.html", @'
<!doctype html><title>local film</title><video id="film" muted autoplay></video>
<script>
const c=document.createElement('canvas'),g=c.getContext('2d'),filmEl=document.querySelector('video');
c.width=480;c.height=270;filmEl.srcObject=c.captureStream(10);
function paint(t){g.fillStyle='navy';g.fillRect(0,0,480,270);g.fillStyle='white';g.fillRect(t*.04%480,120,50,30);requestAnimationFrame(paint)}
requestAnimationFrame(paint);
filmEl.onplaying=()=>document.title='clip ready';
onkeydown=async e=>{if(e.code==='Space'){await filmEl.requestPictureInPicture();document.title='clip detached'}};
</script>
'@)
    $uri = ([uri]"$bench\movie.html").AbsoluteUri
    Sample-Program 'browser' { Start-Process $edgePath -ArgumentList "--no-first-run --app=$uri" }
    if ((Until 15 { (Front).Title -like '*clip ready*' -and (Front).Class -eq 'Chrome_WidgetWin_1' }) -ge 0) {
        Sample-Program 'edge picture in picture' { Chord @(0x20) }
        Note 'video detached' ([bool]([Desk]::Visible() | Where-Object { $_.Title -like '*clip detached*' }))
    } else { Note 'edge picture in picture' 'local video not ready' }
} else { Note 'edge picture in picture' 'no edge' }
Sample-Program 'calculator' { Start-Process calc.exe }
foreach ($remaining in @(Hyprctl clients | ForEach-Object { $_ })) {
    Record-Frame 'final' ([Desk]::Describe([IntPtr]([Convert]::ToInt64($remaining.address,16))))
}
