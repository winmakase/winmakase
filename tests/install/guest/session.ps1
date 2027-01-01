# Lays the kit out as an install would, takes C:\t and C:\git away, and says what "up" and "as it was" mean for it.
# Dot-sourced by the session scenarios after C:\kit\rig\session-tools.ps1, whose helpers it uses with its own folder.
param([string]$Local = $env:LOCALAPPDATA)
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Outside {
  [StructLayout(LayoutKind.Sequential)] struct RECT { public int L, T, R, B; }
  [StructLayout(LayoutKind.Sequential)] struct APPBARDATA { public int Size; public IntPtr Window; public uint Message, Edge; public RECT Rect; public IntPtr Param; }
  [DllImport("shell32")] static extern IntPtr SHAppBarMessage(uint m, ref APPBARDATA d);
  [DllImport("kernel32")] static extern IntPtr OpenProcess(uint a, bool i, int id);
  [DllImport("ntdll")] static extern int NtSuspendProcess(IntPtr p);
  // Explorer's own setting: 1 is set when the taskbar hides by itself. -1 when nobody answers: Windows waits for ever for a shell that hangs in front of Explorer (session-rough-1225-150126).
  public static long Taskbar() { long r = -1; var t = new System.Threading.Thread(() => { var d = new APPBARDATA { Size = Marshal.SizeOf(typeof(APPBARDATA)) }; r = SHAppBarMessage(4, ref d).ToInt64(); }); t.IsBackground = true; t.Start(); t.Join(6000); return r; }
  // Windows' own snapping of a window that is dragged to an edge: 1 is on.
  [DllImport("user32")] static extern bool SystemParametersInfoW(uint what, uint n, out int value, uint how); public static int Snaps() { int on; return SystemParametersInfoW(0x90, 0, out on, 0) ? on : -1; }
  // A program that is there and does nothing any more, as when it waits for itself.
  public static int Hang(int id) { return NtSuspendProcess(OpenProcess(0x800, false, id)); }
  [DllImport("ntdll")] static extern int NtResumeProcess(IntPtr p);
  public static int Wake(int id) { return NtResumeProcess(OpenProcess(0x800, false, id)); }
  // It goes on by itself after so long, or whoever waits for it without an end would keep the whole scenario.
  public static int HangFor(int id, int ms) { var t = new System.Threading.Thread(() => { System.Threading.Thread.Sleep(ms); Wake(id); }); t.IsBackground = true; t.Start(); return Hang(id); }
  // To learn when a program that a scenario started has ended, and with what. PowerShell's own way opens one whose output goes to a file with every right there is, also to its memory.
  [DllImport("kernel32")] static extern uint WaitForSingleObject(IntPtr h, uint ms); [DllImport("kernel32")] static extern bool GetExitCodeProcess(IntPtr h, out uint code); [DllImport("kernel32")] static extern bool CloseHandle(IntPtr h);
  public static IntPtr Hold(int id) { return OpenProcess(0x101000, false, id); }
  public static object End(IntPtr h) { if (h == IntPtr.Zero) return "gone before anybody could look"; uint code; WaitForSingleObject(h, 0xFFFFFFFF); var ok = GetExitCodeProcess(h, out code); CloseHandle(h); return ok ? (object)unchecked((int)code) : "not known"; }
  // All of them within a millisecond, so that none has time to clear up after another.
  [DllImport("kernel32")] static extern bool TerminateProcess(IntPtr p, uint code);
  public static void EndAll(int[] ids) { var all = Array.ConvertAll(ids, id => OpenProcess(0x801, false, id)); foreach (var p in all) NtSuspendProcess(p); foreach (var p in all) TerminateProcess(p, 1); }
}
'@
$kitVersion = '2.0.0'
$app = "$Local\Programs\Winmakase\$kitVersion"; $data = "$Local\Winmakase"; $udata = $data.Substring(2).Replace('\', '/'); $folder = $app
# Noren starts by itself where the user is the Sandbox's, by this name, or where the rig's file marks a test machine, and asks for a word on any other PC. So that nothing
# here can work which fails on a real desktop, our programs are told another name, and the file is away until Clean-Up. Windows knows better, so [Environment]::UserName
# is the real one.
$env:USERNAME = 'Somebody'; $marker = 'C:\box\winmakase-test-machine.txt'; if (Test-Path $marker) { Move-Item -Force $marker "$marker.away" }
$cli = "$app\winmakase.exe"; $record = "$data\state\session.json"; $log = "$data\logs\session.log"
$hyprPipe = '\\.\pipe' + $data.Substring(2) + '\run\hypr\winmakase\.socket.sock'

# Git for Windows, as its own installer writes down where it is and which. Here it is the rig's, which lies in the one place or, while a scenario runs, in the other. Setup copies bash from it.
$gitVersion = [regex]::Match([IO.File]::ReadAllText("$(@('C:\git', 'C:\git-away' | Where-Object { Test-Path $_ })[0])\etc\package-versions.txt"), '(?m)^mingw-w64-\S*x86_64-git (\S+)-\d').Groups[1].Value
function Git-Is([string]$Key, [string]$At, [string]$Version) { New-Item -Force $Key | Out-Null; Set-ItemProperty $Key InstallPath $At; Set-ItemProperty $Key CurrentVersion $Version }
$forAll, $forOne = 'HKLM:\SOFTWARE\GitForWindows', 'HKCU:\SOFTWARE\GitForWindows'; Git-Is $forOne 'C:\git' $gitVersion
# An ordinary user may not write that one, and doesn't rename C:\git either.
if (([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) { Git-Is $forAll 'C:\git-away' $gitVersion }
# The same program and settings somewhere else, once they lie there.
function At([string]$Local) { $script:app = "$Local\Programs\Winmakase\$kitVersion"; $script:folder = $app; $script:data = "$Local\Winmakase"; $script:cli = "$app\winmakase.exe"; $script:record = "$data\state\session.json"; $script:log = "$data\logs\session.log"; $script:hyprPipe = '\\.\pipe' + $data.Substring(2) + '\run\hypr\winmakase\.socket.sock'; $env:LOCALAPPDATA = $Local }
function Own-Places { @(foreach ($r in $env:LOCALAPPDATA, $env:APPDATA, "$env:USERPROFILE\AppData\LocalLow", $env:USERPROFILE) { Get-ChildItem $r -Force -Directory -ErrorAction SilentlyContinue | ForEach-Object { $_.FullName; Get-ChildItem $_.FullName -Force -ErrorAction SilentlyContinue | ForEach-Object FullName } }) + @(Get-ChildItem HKCU:\Software -ErrorAction SilentlyContinue | ForEach-Object Name) | Sort-Object -Unique }
# Our commands have no console, so PowerShell waits for one only when it is piped.
$zips = 'C:\t\install\zip-next'; $shellSaid = $false
function Say-Shell { $h = (Get-FileHash "$app\qs\bin\quickshell.exe").Hash.Substring(0, 12); $script:shellSaid = $true; Note 'the shell' "$(switch ($h) { '839F05058025' { '354e76c, in the kits up to 18f94e4' } '4E106144A2B7' { '4357abd, kit six' } 'FD72059459EF' { 'ea52d5f, never in a kit' } '1368A6633E55' { '3cdeac2, for kit seven' } default { 'one that this test does not know' } }), $h" }
. C:\t\install\kept.ps1
$kitIn = ''; $usual = $Local -eq $env:LOCALAPPDATA # elsewhere a folder has other rights, and those would come along
function Put-There([string]$App) {
  # The very kit that somebody gets. Windows' own tar, as bash's can't read a zip.
  $zip = Get-Item "$from\install\zip-next\winmakase-*.zip" | Select-Object -First 1; New-Item -ItemType Directory -Force $App | Out-Null
  $w = [Diagnostics.Stopwatch]::StartNew(); $keep = $usual -and -not $isPerson; $how = @(Bring-Kit $zip.FullName $App $keep)[-1]; if ($keep) { $script:kitIn = $App }; $there = $w.Elapsed.TotalSeconds
  New-Item -ItemType Directory -Force "$App\git\tmp" | Out-Null; & "$App\cmds\winmakase-omarchy.exe" install "$App\cmds" 2>&1 | Out-String | Out-Host
  # Setup puts this one beside bash as well.
  New-Item -ItemType HardLink "$App\git\usr\bin\python3.exe" -Target "$App\cmds\winmakase-omarchy.exe" | Out-Null; $named = $w.Elapsed.TotalSeconds; Say-Kit $zip
  # And bash, since the kit after 038872c. Those before had it in the package.
  if (-not (Test-Path "$App\git\usr\bin\bash.exe")) { $env:LOCALAPPDATA, $other = (Split-Path (Split-Path (Split-Path $App))), $env:LOCALAPPDATA; $said = & "$App\winmakase.exe" git 2>&1 | Out-String; $env:LOCALAPPDATA = $other; if (-not (Test-Path "$App\git\copied.txt")) { throw "set-up: bash was not copied: $said" } }
  Note 'laying it out' "$how, in $([math]::Round($there, 1)) s; the commands' names in $([math]::Round($named - $there, 1)), the zip read in $([math]::Round($w.Elapsed.TotalSeconds - $named, 1))" | Out-Host
}
function Say-Kit($Zip) { Note 'the kit' "$($Zip.Name), $((Get-FileHash $Zip.FullName).Hash)" | Out-Host }
# The rig's own drive, and with -Person his as well: an administrator's drives are not there for the programs of somebody who isn't, and the other way round.
function Drive-T([string]$To) { subst.exe T: $To | Out-Null; if ($isPerson) { Start-Process subst.exe "T: $To" -Wait -NoNewWindow } }
function Lay-Out([switch]$Bare) {
  $w = [Diagnostics.Stopwatch]::StartNew(); $script:from = 'C:\t'; $script:git = 'C:\git'
  New-Item -ItemType Directory -Force $app, $data, C:\old | Out-Null; Put-There $app; Build-Probe
  # The keeper makes its own environment. The rig's WINMAKASE_PROFILE only reaches direct launches.
  if ($Bare) { Remove-Item $data } else { Set-Content "$data\winmakase-folder.txt" 'This folder belongs to Winmakase.'; Set-Content "$data\session.toml" 'profile = true' }
  if (-not $Bare) { [IO.File]::WriteAllLines("$data\config.toml", @('[apps.probe]', 'launch = "C:/probe/terminal.exe"', 'process = "terminal"', '', '[omarchy.roles]', 'terminal = "probe"')) }
  Drive-T '/d'; Rename-Item C:\t t-away; Rename-Item C:\git git-away; $script:from = 'C:\t-away'; $script:git = 'C:\git-away'
  Check 'laid out, and the kit''s own places are gone' ((Test-Path $cli) -and (Test-Path "$app\cmds\omarchy-shell.exe") -and -not (Test-Path C:\t) -and -not (Test-Path C:\git)) "$([int]$w.Elapsed.TotalSeconds) s, $app"
}
# The rig puts Omarchy's fonts in for the whole Sandbox. A stranger has none of them, and setup leaves alone what is there.
Add-Type -Namespace W -Name Gdi -MemberDefinition '[DllImport("gdi32", CharSet = CharSet.Unicode)] public static extern bool RemoveFontResourceW(string f); [DllImport("gdi32", CharSet = CharSet.Unicode)] public static extern int AddFontResourceW(string f);'
$rigFonts = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts'
# Which faces GDI has of that font, for a program of ours that asks.
Add-Type -TypeDefinition 'using System; using System.Collections.Generic; using System.Runtime.InteropServices; public static class Faces { [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct LF { public int h, w, e, o, wt; public byte i, u, s, cs, op, cp, q, pf; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string face; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 64)] public string full; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string style; } delegate int P(ref LF f, IntPtr m, uint t, IntPtr l); [DllImport("gdi32", CharSet = CharSet.Unicode)] static extern int EnumFontFamiliesExW(IntPtr dc, ref LF f, P p, IntPtr l, uint x); [DllImport("user32")] static extern IntPtr GetDC(IntPtr h); public static string Of(string name) { var all = new SortedSet<string>(); var f = new LF { face = name, cs = 1 }; P p = delegate(ref LF g, IntPtr m, uint t, IntPtr l) { all.Add(g.full); return 1; }; EnumFontFamiliesExW(GetDC(IntPtr.Zero), ref f, p, IntPtr.Zero, 0); return string.Join(", ", all); } }'
function Rig-Fonts([switch]$Back) {
  foreach ($f in Get-ChildItem C:\Windows\Fonts\JetBrainsMonoNerdFont-*.ttf, C:\Windows\Fonts\omarchy.ttf -ErrorAction SilentlyContinue) {
    if ($Back) { Set-ItemProperty $rigFonts "$($f.BaseName) (TrueType)" $f.Name; [W.Gdi]::AddFontResourceW($f.FullName) | Out-Null } else { while ([W.Gdi]::RemoveFontResourceW($f.FullName)) { }; Remove-ItemProperty $rigFonts "$($f.BaseName) (TrueType)" -ErrorAction SilentlyContinue }
  }
  # A program that used one keeps it for a moment.
  $ms = Until 5 { [bool][Faces]::Of('JetBrainsMono NF') -eq [bool]$Back }
  if ($ms -lt 0 -and -not $Back) { $still = [Faces]::Of('JetBrainsMono NF'); Restart-Explorer; Note 'a font that somebody still has' "GDI has: $still, and after Explorer started again: $([Faces]::Of('JetBrainsMono NF')); running: $(@(Get-Process | Where-Object MainWindowHandle -ne 0 | ForEach-Object ProcessName) -join ' ')" }
}
# Which of the two families a program that starts now can see.
function Families { powershell.exe -NoProfile -Command "Add-Type -AssemblyName System.Drawing; @([Drawing.Text.InstalledFontCollection]::new().Families | Where-Object { `$_.Name -match '^(JetBrainsMono NF|omarchy)`$' } | ForEach-Object Name | Sort-Object) -join ' '" }
# What an installer could leave behind, as text, to compare before and after. Not in it: what Windows itself remembers of any program,
# and its own tasks, which come and go.
function Traces([string]$Profile = $env:USERPROFILE, [string]$Hive = 'HKCU:') {
  $o = @()
  foreach ($k in 'Software\Microsoft\Windows\CurrentVersion\Run', 'Software\Microsoft\Windows\CurrentVersion\RunOnce', 'Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run', 'Software\Microsoft\Windows NT\CurrentVersion\Fonts', 'Environment') { $i = Get-Item "$Hive\$k" -ErrorAction SilentlyContinue; if ($i) { foreach ($v in $i.GetValueNames()) { $o += "$k | $v | $($i.GetValue($v, '', 'DoNotExpandEnvironmentNames'))" } } }
  foreach ($k in 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Run', $rigFonts) { $i = Get-Item $k; foreach ($v in $i.GetValueNames()) { $o += "$k | $v" } }
  $o += @(Get-ScheduledTask | Where-Object { $_.TaskPath -notlike '\Microsoft\*' } | ForEach-Object { "task $($_.TaskPath)$($_.TaskName)" }); $o += @(Get-Service | ForEach-Object { "service $($_.Name)" }); $o += @(Get-ChildItem "$Hive\Software" -ErrorAction SilentlyContinue | ForEach-Object { "key $($_.PSChildName)" })
  $o += @(Get-ChildItem C:\, C:\Users, "$env:ProgramData", $env:ProgramFiles -Force -ErrorAction SilentlyContinue | ForEach-Object FullName)
  $o += @(Get-ChildItem "$Profile\AppData\Roaming\Microsoft\Windows\Start Menu", "$Profile\AppData\Local\Microsoft\Windows\Fonts" -Recurse -Force -ErrorAction SilentlyContinue | ForEach-Object FullName)
  $o += @(Get-ChildItem "$Hive\Control Panel\NotifyIconSettings" -ErrorAction SilentlyContinue | ForEach-Object { "tray icon $($_.GetValue('ExecutablePath'))" })
  foreach ($r in "$Profile\AppData\Local", "$Profile\AppData\Roaming", "$Profile\AppData\LocalLow", $Profile, "$Profile\AppData\Local\Programs") { $o += @(Get-ChildItem $r -Force -ErrorAction SilentlyContinue | ForEach-Object FullName) }
  $o | Sort-Object -Unique
}
# Four programs of the user's, open before anything of ours.
function Open-Mine {
  $script:mine = @(); foreach ($i in 1..4) { $p = Start-Process charmap.exe -PassThru; Until 15 { $p.Refresh(); $p.MainWindowHandle -ne 0 } | Out-Null; $script:mine += [long]$p.MainWindowHandle }
  $there = @($mine | Where-Object { $_ }).Count; Check 'four windows are open' ($there -eq 4) "$mine"
  $script:edges = Edges; $script:bar = [Outside]::Taskbar(); $script:snaps = [Outside]::Snaps(); Shot 'before'
}
# Before the folder goes, whoever takes it away.
function Keep-Logs {
  foreach ($f in "$data\logs", $record, "$data\run\hypr\winmakase\hyprland.log") { if (Test-Path $f) { Copy-Item $f "$Out\" -Recurse -Force } }
  # The shell's own word for why a menu didn't come. Without it two reds of session-look could only be guessed at.
  $l = Shell-Log; if ($l) { Copy-Item -LiteralPath $l.FullName "$Out\shell.log" -Force }
}
function Shell-Log { Get-ChildItem -LiteralPath "$data\run\quickshell\by-id" -Filter log.log -Recurse -ErrorAction SilentlyContinue | Sort-Object LastWriteTime | Select-Object -Last 1 }
function Clean-Up {
  if (Test-Path "$marker.away") { Move-Item -Force "$marker.away" $marker }
  try { Kill-Ours; Keep-Logs } catch { "$_" }
  # One that ends in the middle of a session leaves Windows' programs dark to the next, which then can't tell what it finds (session-1226-024411).
  if ($look -and (Look) -ne $look) { Note 'light or dark, put back by the test' "$(Look), before $look"; Set-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize AppsUseLightTheme ([int]$look) }
  Stop-All; foreach ($f in $app, $data) { if ((Test-Path $f) -and (Until 5 { try { [IO.Directory]::Move($f, $(if ($f -eq $kitIn -and -not (Test-Path $keptAt)) { $keptAt } else { "C:\old\$([guid]::NewGuid().ToString('N').Substring(0, 8))" })); $true } catch { $script:why = "$_"; $false } }) -lt 0) { $why } }
  # An empty one that stays looks to the next scenario like something of Windows' own (installer-1225-061949).
  $none = "$Local\Programs\Winmakase"; if ((Test-Path $none) -and -not (Get-ChildItem $none -Force)) { [IO.Directory]::Delete($none) }
  # A shell that a scenario started by itself makes C:\t\run anew. That is nobody's, and the next scenario needs the name.
  if (Test-Path C:\t-away) { if (Test-Path C:\t) { Note 'something made C:\t' (@(Get-ChildItem C:\t -Recurse -Force | Select-Object -First 5 | ForEach-Object FullName) -join ' '); New-Item -ItemType Directory -Force C:\old | Out-Null
    # Whole, as Windows can't delete a folder with a link in it that MSYS made (session-theirs-1225-165415).
    if ((Until 5 { try { [IO.Directory]::Move('C:\t', "C:\old\t-$([guid]::NewGuid().ToString('N').Substring(0, 8))"); $true } catch { $script:why = "$_"; $false } }) -lt 0) { Check 'set-up: what somebody made in C:\t is put away' $false $why } }; if (-not (Test-Path C:\t)) { Rename-Item C:\t-away t }; Rename-Item C:\git-away git; Drive-T 'C:\t' }
}

# One command, as a person would type it, with whatever the terminal has in its environment.
# Whether a person sits here, whose programs have fewer rights than one window that is open: the rig's -Person. In a Sandbox everybody is an administrator with every right.
$isPerson = [bool](Get-Command Be-A-Person -ErrorAction SilentlyContinue)
# A program as whoever sits at the desk starts it, until it ends. What it has started goes on, and nobody waits for that.
function As-Typed([string]$File, [string]$Words) {
  $script:nth++; $f = "$env:TEMP\typed-$nth"; $more = if ($Words) { @{ ArgumentList = $Words } } else { @{} }; $w = [Diagnostics.Stopwatch]::StartNew()
  $p = Start-Process $File @more -PassThru -NoNewWindow -RedirectStandardOutput "$f.txt" -RedirectStandardError "$f.err"; $code = [Outside]::End([Outside]::Hold($p.Id))
  [pscustomobject]@{ code = $code; seconds = [math]::Round($w.Elapsed.TotalSeconds, 1); said = -join ("$f.txt", "$f.err" | ForEach-Object { $r = New-Object IO.StreamReader (New-Object IO.FileStream $_, 'Open', 'Read', 'ReadWrite, Delete'); try { $r.ReadToEnd() } finally { $r.Dispose() } }) }
}
function Say-To([string]$Verb) { $r = As-Typed $cli $Verb; Add-Content "$Out\said.txt" "=== $Verb, exit $($r.code) after $($r.seconds) s", $r.said; "--- $Verb, exit $($r.code) after $($r.seconds) s" | Out-Host; $r }
function In-Background([string]$Verb) { $script:nth++; $p = Start-Process $cli $Verb -PassThru -WindowStyle Hidden -RedirectStandardOutput "$Out\background-$nth-$Verb.txt"; $p }
function Ours { Running-From $app }
# Without what the shell starts for a moment, such as bash.
# Whether nobody can see this window. Noren, which is a part of the stand-in, has one window of its own in front of all that are put away.
function Is-Away([long]$Handle) {
  if ([Rough]::Cloaked($Handle)) { return $true }; $w = [Desk]::Describe([IntPtr]$Handle); $x = $w.X + $w.W / 2; $y = $w.Y + $w.H / 2
  foreach ($v in [Desk]::Visible()) { if ($v.Handle -eq $Handle) { return $false }; if ($v.Class -eq 'noren-backdrop' -and $x -ge $v.X -and $x -lt $v.X + $v.W -and $y -ge $v.Y -and $y -lt $v.Y + $v.H) { return $true } }; $true
}
# What Omarchy has as the background now, by its file's name. A link as MSYS makes it: a file with the target in it.
function Background { $f = "$data\home\.local\state\omarchy\current\background"; if (Test-Path $f) { [Text.Encoding]::Unicode.GetString([IO.File]::ReadAllBytes($f)).TrimEnd([char]0) -replace '^.*/' } }
# The programs of a session that stay. A command that the shell runs for a moment is winmakase-omarchy, and none of them (session-update-1224-103426).
function Main-Ids { Ids (@(Ours) | Where-Object { $_.Name -match '^(winmakase|quickshell)' -and $_.Name -notmatch '^winmakase-omarchy' }) }
function Rec { try { [IO.File]::ReadAllText($record) | ConvertFrom-Json } catch { } }
function Kill-Keeper { $k = (Rec).keeper; $p = if ($k) { Get-Process -Id $k.id -ErrorAction SilentlyContinue }; $dead = [bool]$p; if ($p) { $p.Kill(); $dead = $p.WaitForExit(5000) }; if (-not $dead) { Check 'the keeper is there to be killed, and dead' $false "$($k.id)" | Out-Host }; $k.id }
# As at a sign-out, where none of them sees another one go. Killed one after another, the keeper had begun a stop of its own (session-1224-232217).
function Kill-Ours { while ($left = @(Ours)) { [Outside]::EndAll([int[]]@($left.Id)); foreach ($p in $left) { $p.WaitForExit(5000) | Out-Null } } }
function Edges { $s = [Desk]::Screen(); "$($s[1].L - $s[0].L) $($s[1].T - $s[0].T) $($s[0].R - $s[1].R) $($s[0].B - $s[1].B)" }
# There is a message once it can be seen: the window is made first, then what it says, and then it is shown (session-rough-1224-233556 read it before that).
function Message { $h = [Desk]::FindWindowW('WinmakaseMessage', [NullString]::Value); if ($h -ne [IntPtr]::Zero -and [W.Seen]::IsWindowVisible($h)) { $h } else { [IntPtr]::Zero } }
function Close-Message { $h = Message; if ($h -ne [IntPtr]::Zero) { [Rough]::PostMessageW($h, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null } }
# The Windows key, which is Super for whoever never chose.
$super = 0x5B
# How many of our windows say where they belong, which Noren leaves on them for its next start.
Add-Type -Namespace Marked -Name Win -MemberDefinition '[DllImport("user32", CharSet = CharSet.Unicode)] public static extern IntPtr GetPropW(IntPtr h, string name);'
function Marks { @($mine | Where-Object { [Marked.Win]::GetPropW([IntPtr]$_, 'noren-place') -ne [IntPtr]::Zero }).Count }
Add-Type -Namespace Ex -Name Win -MemberDefinition '[DllImport("user32")] public static extern uint GetWindowThreadProcessId(IntPtr h, out int p);'
function Explorers { @(Get-Process explorer -ErrorAction SilentlyContinue) }
# The process whose taskbar is there. Our shell has a hidden window of that class as well.
function Taskbar-Of { $h = [IntPtr]::Zero; $p = 0; $e = @((Explorers).Id); while (($h = [W.Text]::FindWindowExW([IntPtr]::Zero, $h, 'Shell_TrayWnd', [NullString]::Value)) -ne [IntPtr]::Zero) { [Ex.Win]::GetWindowThreadProcessId($h, [ref]$p) | Out-Null; if ($p -in $e) { return $p } }; 0 }
# Until the new one has had its taskbar for a while the edges can still be those of the old one.
function Crash-Explorer([string]$Who) {
  $id = Taskbar-Of; Note "Explorer, $Who, crashes here because this scenario makes it" "process $id"; [Rough]::Crash($id); $gone = Until 60 { -not (Get-Process -Id $id -ErrorAction SilentlyContinue) }; $ms = Until 30 { $now = Taskbar-Of; $now -and $now -ne $id }; Pause 8000 'a room that the bar loses to the new taskbar is lost by then'; $room = Until 15 { (Strip) -gt 0 }; Shot 'explorer-crashed'
  Check "the bar has its room after Explorer crashed, $Who" ($gone -ge 0 -and $ms -ge 0 -and $room -ge 0) "gone after $gone ms, another taskbar $ms ms later, edges $(Edges)$(if ($room -gt 100) { ", the room only after $(8000 + $room) ms" })"
  # Red here: windows end 48 points above the lower edge after a crash of Explorer, for a taskbar that nobody sees. So in every kit up to a003a69.
  $ms = Until 10 { (Edges) -match ' 0$' }; Check "and Windows' hidden taskbar keeps no room, $Who" ($ms -ge 0) "$ms ms, edges $(Edges)"
}
# After the launcher was open. The shell says which picture it couldn't open, and shows the app without one. The first of them is a card's, which isn't there on purpose: a search that
# doesn't find that one finds none.
function Not-Opened([string]$Pattern) { $l = Get-ChildItem "$data\run\quickshell\by-id" -Filter log.log -Recurse -ErrorAction SilentlyContinue | Sort-Object LastWriteTime | Select-Object -Last 1; @(if ($l) { Get-Content $l.FullName | Where-Object { $_ -match "Cannot open: .*$Pattern" } }) }
function Check-Icons {
  $file = "$($data.Substring(2).Replace('\', '/'))/cache/quickshell/apps/not-there.png".Replace("'", "'\''")
  [Desk]::Request($hyprPipe, "dispatch exec omarchy-notification-send -t 1500 --image '$file' Look planted") | Out-Null; $planted = Until 10 { Not-Opened 'quickshell/apps/not-there\.png' }
  $there = @(Get-ChildItem "$data\cache\quickshell\apps\*.png" -ErrorAction SilentlyContinue).Count; $bad = @(Not-Opened 'quickshell/apps/' | Where-Object { $_ -notmatch 'not-there\.png' })
  Check 'set-up: a picture that isn''t there is found in the shell''s log' ($planted -ge 0) "after $planted ms"; Check 'every icon the launcher asks for opens' ($there -gt 0 -and $bad.Count -eq 0) "$there saved, $($bad.Count) times one couldn't be opened$(if ($bad) { ', as ' + ($bad[0] -replace '^.*Cannot open: ') })"
}
# The menu, a panel or the launcher, open and with the keyboard. A person sees that, and types then.
$script:logPlaces += "$data\home\.local\state"
function Opens([string]$Which, [scriptblock]$Do) { $ms = Once $Do $shellOpened; Must "$Which opens, with the keyboard" ($ms -ge 0 -and (Until 5 { (Front).Process -eq (Shell-Id) }) -ge 0) "$ms ms, in front $(Say-Front (Front))" | Out-Host }
function Closes([string]$Which, [scriptblock]$Do) { $ms = Once $Do 'shell memory why=hidden'; Must "$Which goes, and gives the keyboard back" ($ms -ge 0 -and (Until 5 { (Front).Process -ne (Shell-Id) }) -ge 0) "$ms ms, in front $(Say-Front (Front))" | Out-Host }
# Until the keeper says that a new bar and menu are there, with all that belongs to them.
function Till-Back([scriptblock]$Do) { Once $Do 'the bar and menu are back' 40 -In $log }
function Logged([string]$Pattern) { Get-Content $log -ErrorAction SilentlyContinue | Where-Object { $_ -match $Pattern } }

function Check-Up([string]$When) {
  if (-not $shellSaid) { Say-Shell }
  $p = @(Ours); $gone = @('winmakase-session', 'winmakase-hypr', 'quickshell' | Where-Object { -not (Named $p $_) }); $first = Strip
  # Windows may take the bar's edge away for a moment as the taskbar goes. A bar that never gets it back is a defect.
  $ms = Until 10 { (Strip) -gt 0 }; $strip = Strip; if ($first -eq 0) { Note "the bar had no edge at first $When" "it had one after $ms ms" }
  Check "it is up $When" ($gone.Count -eq 0 -and $strip -gt 0 -and $strip -lt 40 -and (Phase) -eq 'running') "$(Ids $p), missing: $gone, strip $strip, $(Phase)"
}
# Everything stop promises, looked at from outside.
# Which folders in this one Windows can't delete, as some program has the folder itself open and shares no deleting. That is what a program does with its working folder. Asked of the folder and of no
# program: a program's own word on where it works is in its memory, and that we read of nobody. So it is said which folder is held, and not by whom.
# A file open inside, or a program that runs from inside and works elsewhere, isn't seen here: Ours is for those. What Windows doesn't let us ask is said as well, with its error, and is no "nobody".
Add-Type -TypeDefinition @'
using System; using System.Collections.Generic; using System.IO; using System.Runtime.InteropServices;
public static class Sits {
  [DllImport("kernel32", CharSet = CharSet.Unicode, SetLastError = true)] static extern IntPtr CreateFileW(string n, uint a, uint s, IntPtr sa, uint d, uint f, IntPtr t);
  [DllImport("kernel32")] static extern bool CloseHandle(IntPtr h);
  // Asks for the right to delete it and deletes nothing. 32: somebody has it open and lets nobody delete it. 2 and 3: it has gone meanwhile.
  static string Held(string at) { var h = CreateFileW(at, 0x10000, 7, IntPtr.Zero, 3, 0x02200000, IntPtr.Zero); if (h.ToInt64() != -1) { CloseHandle(h); return null; } var e = Marshal.GetLastWin32Error(); return e == 32 ? at : e == 2 || e == 3 ? null : at + " (not known, error " + e + ")"; }
  public static string[] In(string folder) {
    var all = new List<string>(); if (!Directory.Exists(folder)) return all.ToArray(); var next = new Stack<string>(); next.Push(folder);
    while (next.Count > 0) {
      var d = next.Pop(); var held = Held(d); if (held != null) all.Add(held); DirectoryInfo[] inside;
      try { inside = new DirectoryInfo(d).GetDirectories(); } catch (DirectoryNotFoundException) { continue; } catch (UnauthorizedAccessException) { all.Add(d + " (not known what is in it)"); continue; }
      foreach (var e in inside) if ((e.Attributes & FileAttributes.ReparsePoint) == 0) next.Push(e.FullName);
    }
    all.Sort(); return all.ToArray();
  }
}
'@
# With -Told what the record says of trouble is of a stop before this one: a stop with nothing left to do writes nothing down.
function Look { "$((Get-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize -ErrorAction SilentlyContinue).AppsUseLightTheme)" }
$look = Look
function Check-Back([string]$When, [switch]$Told) {
  # The keeper shows its message after it has written down that it stopped, and stays for as long as that is open.
  Until 8 { if ((Message) -ne [IntPtr]::Zero) { Note "a message $When" (Message-Text) | Out-Host; Close-Message; Until 2 { (Message) -eq [IntPtr]::Zero } | Out-Null }; -not @(Ours).Count } | Out-Null; $left = @(Ours); $left | ForEach-Object { $_.Refresh(); What-Is $_ } | Out-Host
  Check "nothing of ours runs $When" ($left.Count -eq 0 -and (Phase) -eq 'stopped') "$(Ids $left), $(Phase)"
  $see = @([Desk]::Visible() | ForEach-Object Handle); $gone = @($mine | Where-Object { $_ -notin $see -or (Is-Away $_) }); $s = [Desk]::Screen()[0]
  $off = @($mine | Where-Object { $w = [Desk]::Describe([IntPtr]$_); $w.X -ge $s.R -or $w.Y -ge $s.B -or $w.X + $w.W -le $s.L -or $w.Y + $w.H -le $s.T })
  Check "every window can be seen $When" ($gone.Count -eq 0 -and $off.Count -eq 0) "of $($mine.Count), hidden: $gone, off the screen: $off"
  Until 5 { (Edges) -eq $edges } | Out-Null
  Check "the edges and the taskbar are as they were $When" ((Edges) -eq $edges -and [Outside]::Taskbar() -eq $bar) "$(Edges), before $edges; taskbar $([Outside]::Taskbar()), before $bar"
  Check "Windows snaps as before $When" ([Outside]::Snaps() -eq $snaps) "$([Outside]::Snaps()), before $snaps, 1 is on"
  Check "Windows' programs are as light or dark as they were $When" ((Look) -eq $look) "$(Look), before $look, 0 is dark"
  # The first time one sits there on purpose, and has to be seen.
  if (-not $script:satThere -and (Test-Path $app)) { $p = Start-Process cmd.exe '/k' -WorkingDirectory $app -WindowStyle Hidden -PassThru; $ms = Until 5 { @([Sits]::In($app)) -contains $app }; $p.Kill(); $p.WaitForExit(); Check 'set-up: a program that has our folder as its working folder is seen' ($ms -ge 0) "$ms ms"; $script:satThere = $true }
  $sit = @([Sits]::In($app)); Check "no program has our folder as its working folder $When" ($sit.Count -eq 0) "held: $($sit -join ', ')"
  $t = @((Rec).trouble | Where-Object { $_ }); if ($t.Count -and -not $Told) { Check "it reports no trouble $When" $false ($t -join ' | ') }
}
# Puts a window on a workspace that isn't showing, so that there is something to bring back.
function Hide-One([int]$Nth = 3) {
  # A start can show the workspace on which the session before had left a window, and that is this one's from the second case on.
  $h = '0x{0:x}' -f $mine[$Nth]; $before = Where-Mine; $to = if ($before -match '^shown 7;') { '8' } else { '7' }; $s = [Desk]::Request($hyprPipe, "dispatch hl.dsp.window.move({ window = 'address:$h', workspace = '$to', follow = false })")
  $ms = Until 5 { Is-Away $mine[$Nth] }; "hid window $h on $to after $ms ms: $s. Before that: $before" | Out-Host
  if ($ms -lt 0) { Check 'a window is put away, so that there is something to bring back' $false "$h of ${mine} to ${to}: $s. Before: $before. Now: $(Where-Mine)" | Out-Host }; $ms -ge 0
}
# A title that nobody else has, set as a program sets its own, so that everybody who listens hears of it, and on a window that comes to the front. Then
# which files under a folder have it in them, as UTF-8 or as Windows' own text, also those that somebody has open.
Add-Type -Namespace Odd -Name Win -MemberDefinition '[DllImport("user32", CharSet = CharSet.Unicode)] public static extern IntPtr SendMessageW(IntPtr h, uint m, IntPtr w, string l);'
Add-Type @'
using System; using System.Collections.Generic; using System.IO; using System.Text;
public static class Holds {
  public static string[] In(string folder, string text) { var found = new List<string>(); Look(folder, folder, text, Encoding.GetEncoding(28591), found); return found.ToArray(); }
  static void Look(string root, string folder, string text, Encoding raw, List<string> found) {
    // What the session deletes meanwhile holds nothing any more (session-update-real-1225-044836).
    string[] files, folders; try { if (folder != root && (File.GetAttributes(folder) & FileAttributes.ReparsePoint) != 0) return; files = Directory.GetFiles(folder); folders = Directory.GetDirectories(folder); }
    catch (FileNotFoundException) { return; } catch (DirectoryNotFoundException e) { if (folder == root) found.Add(folder + " isn't there: " + e.Message); return; } catch (Exception e) { found.Add(folder + " can't be listed: " + e.Message); return; }
    // One that is being written is there or gone in a moment (session-1227-152834).
    foreach (var f in files) for (int n = 0; ; n++) {
      try {
        using (var s = new FileStream(f, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete)) {
          var m = new MemoryStream(); s.CopyTo(m); var all = raw.GetString(m.ToArray());
          if (all.IndexOf(raw.GetString(Encoding.UTF8.GetBytes(text)), StringComparison.Ordinal) >= 0 || all.IndexOf(raw.GetString(Encoding.Unicode.GetBytes(text)), StringComparison.Ordinal) >= 0) found.Add(f.Substring(root.Length + 1));
        }
        break;
      } catch (FileNotFoundException) { break; } catch (DirectoryNotFoundException) { break; } catch (Exception e) { if (n < 50) { System.Threading.Thread.Sleep(100); continue; } found.Add(f.Substring(root.Length + 1) + " can't be read: " + e.Message); break; }
    }
    foreach (var d in folders) Look(root, d, text, raw, found);
  }
}
'@
$odd = 'Zx odd title 4711'
function Give-Title([string]$When) {
  $ms = foreach ($n in 1, 0) {
    [Desk]::Request($hyprPipe, "dispatch hl.dsp.focus({ window = 'address:0x$('{0:x}' -f $mine[$n])' })") | Out-Null; Until 5 { (Front).Handle -eq $mine[$n] }
    [Odd.Win]::SendMessageW([IntPtr]$mine[0], 0xC, [IntPtr]::Zero, "$odd, $n") | Out-Null; Until 5 { [Desk]::Request($hyprPipe, 'j/clients') -match "$odd, $n" }
  }
  Check "a window has an odd title, and the window manager knows it, $When" (@($ms | Where-Object { $_ -lt 0 }).Count -eq 0) "$($ms -join ' ') ms" | Out-Host; Pause 2000 'whoever would write it down has done so by then'
}
# One file is there with the title in it, as our logs would have it, and the search has to find that one alone.
function Check-Untold([string]$When) { $own = 'planted by this scenario.txt'; [IO.File]::WriteAllText("$data\$own", "a line with $odd in it"); $in = @([Holds]::In($data, $odd)); [IO.File]::Delete("$data\$own"); $more = @($in | Where-Object { $_ -ne $own }); Check 'set-up: a title that is in a file is found there' ($own -in $in) "$($in.Count) files"; Check "the title of a window is in no file, $When" ($more.Count -eq 0) "$($more.Count): $(($more | Select-Object -First 8) -join ' | ')" }
# A key of Omarchy's does what it says, seen from outside: the windows of the first workspace are out of sight on the second, and there again on the first.
function Check-Keys([string]$When) {
  $here = @($mine | Where-Object { -not (Is-Away $_) }); $away = { @($here | Where-Object { Is-Away $_ }).Count }; Chord $super, 0x32; $ms = Until 5 { (& $away) -eq $here.Count }; $still = if ($ms -lt 0) { "; still in sight: $(($here | Where-Object { -not (Is-Away $_) } | ForEach-Object { "$_$(if ([W.Seen]::IsHungAppWindow([IntPtr]$_)) { ' which hangs' })" }) -join ', '), of $(Where-Mine)" }; Chord $super, 0x31; $back = Until 5 { (& $away) -eq 0 }
  Check "the Windows key with 2 and 1 goes there and back $When" ($here.Count -gt 0 -and $ms -ge 0 -and $back -ge 0) "$($here.Count) windows were in sight, none of them after $ms ms, and all again after $back ms$still"
}
# Where each of our windows is: which workspace the stand-in tells, its place on the screen in truth, and whether one can see it.
function Where-Mine {
  $told = @{}; [Desk]::Request($hyprPipe, 'j/clients') | ConvertFrom-Json | ForEach-Object { $_ } | ForEach-Object { $told["$([Convert]::ToInt64($_.address.Substring(2), 16))"] = "$($_.workspace.name)$(if ($_.floating) { ' floating' })" }
  "shown $(([Desk]::Request($hyprPipe, 'j/activeworkspace') | ConvertFrom-Json).name); " + (($mine | ForEach-Object { $w = [Desk]::Describe([IntPtr]$_); "on $($told["$_"]) at $($w.X),$($w.Y) $($w.W)x$($w.H)$(if (Is-Away $_) { ' hidden' })" }) -join '; ')
}
# One stays on the workspace that is shown, one goes to the second and two go to the third.
function Spread {
  foreach ($n in 1, 2, 3) { [Desk]::Request($hyprPipe, "dispatch hl.dsp.window.move({ window = 'address:0x$('{0:x}' -f $mine[$n])', workspace = '$([math]::Min($n + 1, 3))', follow = false })") | Out-Null }
  $ms = Until 8 { $script:at = Where-Mine; $at -match '^shown 1; on 1.*; on 2.* hidden; on 3.* hidden; on 3.* hidden$' }; Pause 500 'a window that is not left where it was put moves by then'; $at = Where-Mine
  Check 'our windows are on three workspaces' ($ms -ge 0 -and $at -match '^shown 1; on 1.*; on 2.* hidden; on 3.* hidden; on 3.* hidden$') $at | Out-Host; $at
}
function Check-Kept([string]$Was, [string]$When) { $ms = Until 10 { (Where-Mine) -eq $Was }; $now = Where-Mine; Check "each window is on its workspace and in its place $When, with no hand" ($ms -ge 0 -and $now -eq $Was) "$now$(if ($now -ne $Was) { ", before: $Was" })" }
function Start-It([string]$Why) { $r = Say-To 'start'; Check "start, $Why" ($r.code -eq 0) "exit $($r.code) after $($r.seconds) s" }
# Not when the record says so, but when the window manager and the shell are gone.
function Come-Back([string]$When, [int]$Seconds = 60, [switch]$Told) { $ms = Until $Seconds { $p = @(Ours); -not (Named $p 'winmakase-hypr') -and -not (Named $p 'quickshell') -and (Phase) -eq 'stopped' }; Check "it goes back by itself $When" ($ms -ge 0) "$ms ms, $(Phase), there are $(Ids (Ours))"; Check-Back $When -Told:$Told }
function End-It([string]$When) { $r = Say-To 'stop'; Check "stop $When" ($r.code -eq 0) "exit $($r.code) after $($r.seconds) s"; Check-Back $When }
# One case of a line that asks several. What is red in one is said by its own checks and neither hides nor spoils the next: each begins with nothing of ours running and Windows as it was, and
# where that can't be had the rest is no result.
function Case([string]$Name, [scriptblock]$Do) {
  Note 'case' $Name; try { & $Do } catch { if ("$_" -match '^NOT A RESULT') { throw }; if ("$_" -notmatch '^it ends here') { Check "$($Name): the case comes to its end" $false "$_" } }
  if (@(Ours).Count -or [Outside]::Taskbar() -ne $bar -or (Message) -ne [IntPtr]::Zero) { Close-Message; Kill-Ours; Say-To 'stop' | Out-Null; $ms = Until 20 { -not @(Ours).Count -and [Outside]::Taskbar() -eq $bar -and (Edges) -eq $edges }; Check "set-up: after '$Name' there is a plain desktop for the next case" ($ms -ge 0) "$(Ids (Ours)), edges $(Edges), taskbar $([Outside]::Taskbar())" }
}
# Ends the terminal's program and the keeper as soon as a line is added to the log, and says how long that took to come.
Add-Type @'
using System; using System.Diagnostics; using System.IO; using System.Text; using System.Text.RegularExpressions; using System.Threading; using System.Runtime.InteropServices;
public static class Cut {
  // The right to end them and no other, asked for beforehand, so that they end at once.
  [DllImport("kernel32")] static extern IntPtr OpenProcess(uint a, bool i, int id); [DllImport("kernel32")] static extern bool TerminateProcess(IntPtr p, uint code); [DllImport("kernel32")] static extern bool CloseHandle(IntPtr h);
  static void End(IntPtr h) { if (h == IntPtr.Zero) return; TerminateProcess(h, 1); CloseHandle(h); }
  public static int At(string log, long from, string line, int terminal, int seconds) {
    var clock = Stopwatch.StartNew(); IntPtr keeper = IntPtr.Zero, other = OpenProcess(1, false, terminal); var wanted = new Regex(line, RegexOptions.Multiline); long looked = -100;
    while (clock.ElapsedMilliseconds < seconds * 1000) {
      if (keeper == IntPtr.Zero && clock.ElapsedMilliseconds - looked > 15) { looked = clock.ElapsedMilliseconds; foreach (var p in Process.GetProcessesByName("winmakase-session")) { if (keeper != IntPtr.Zero) CloseHandle(keeper); keeper = OpenProcess(1, false, p.Id); } }
      string text = ""; try { using (var f = new FileStream(log, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete)) { f.Seek(from, SeekOrigin.Begin); text = new StreamReader(f, Encoding.UTF8).ReadToEnd(); } } catch (IOException) { }
      if (wanted.IsMatch(text.Replace("\r", ""))) { int ms = (int)clock.ElapsedMilliseconds; End(keeper); End(other); return ms; }
      Thread.Sleep(1);
    }
    return -1;
  }
}
'@
# ---- What a person has after setup ----
$once = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\RunOnce'; $run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'; $links = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Winmakase"
# As Windows does it: the line as it is written, and nobody waits. cmd /c would wait for as long as the session runs.
function Run-Line([string]$Line) { (New-Object -ComObject WScript.Shell).Run($Line, 1, $false) | Out-Null }
function In-Run { (Get-ItemProperty $run -ErrorAction SilentlyContinue).Winmakase }
function Its-Task { @(Get-ScheduledTask -TaskPath '\' -ErrorAction SilentlyContinue | Where-Object TaskName -like 'Winmakase S-1-*')[0] }
# What starts it when this user signs in: a task of their own, or the value in Run that kits up to eleven have. One that is turned off starts nothing.
function At-SignIn { $t = Its-Task; if ($t -and $t.State -ne 'Disabled') { """$($t.Actions[0].Execute)"" $($t.Actions[0].Arguments)" } else { In-Run } }
# What somebody gets who types this in a new terminal.
function In-Terminal([string]$Line) { cmd.exe /c "set PATH=$([Environment]::GetEnvironmentVariable('PATH', 'Machine'));$([Environment]::GetEnvironmentVariable('PATH', 'User'))&& $Line" 2>&1 | Out-String }
Add-Type -Namespace W -Name Text -MemberDefinition '[DllImport("user32", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowExW(IntPtr p, IntPtr a, string c, string t); [DllImport("user32", CharSet = CharSet.Unicode)] public static extern IntPtr SendMessageW(IntPtr h, uint m, IntPtr w, System.Text.StringBuilder l);'
function Part([IntPtr]$After, [string]$Kind) { [W.Text]::FindWindowExW((Message), $After, $Kind, [NullString]::Value) }
function Text-Of([IntPtr]$Window) { $b = New-Object Text.StringBuilder 2000; [W.Text]::SendMessageW($Window, 0xD, [IntPtr]2000, $b) | Out-Null; "$b" }
# Words of `check` and of the keeper's log that one scenario must not find. Another one must (session, session-plugins), so when the words change it is red.
$runsAsAdmin = 'this account runs every program as administrator'; $blamesPlugins = 'now without the plugins somebody has added'
# What it says, and the command in the line of its own after "|".
function Message-Text { "$(Text-Of (Part ([IntPtr]::Zero) 'Static')) | $(Text-Of (Part ([IntPtr]::Zero) 'Edit'))" }
# Whether Windows' own taskbar can be seen. Our shell has a window of that name too, without this one in it.
Add-Type -Namespace W -Name Seen -MemberDefinition '[DllImport("user32")] public static extern bool IsWindowVisible(IntPtr h); [DllImport("user32")] public static extern bool IsHungAppWindow(IntPtr h);'
function Tray { $h = [IntPtr]::Zero; while (($h = [W.Text]::FindWindowExW([IntPtr]::Zero, $h, 'Shell_TrayWnd', [NullString]::Value)) -ne [IntPtr]::Zero) { if ([W.Text]::FindWindowExW($h, [IntPtr]::Zero, 'TrayNotifyWnd', [NullString]::Value) -ne [IntPtr]::Zero) { return $h } }; $null }
function Taskbar-Seen { $h = Tray; $h -and [W.Seen]::IsWindowVisible($h) }
function Check-Hidden([string]$When) { $seen = Taskbar-Seen; $said = @(((Say-To 'status').said -split "`n") -match 'Windows taskbar:') -join ' '; Check "Windows' taskbar is hidden $When, and status says so" (-not $seen -and $said -match 'hidden while Winmakase runs, 1 of 1') "seen: $seen; $($said.Trim())" }
# How many there are, whichever process shows them.
function Messages { $n = 0; $h = [IntPtr]::Zero; while (($h = [W.Text]::FindWindowExW([IntPtr]::Zero, $h, 'WinmakaseMessage', [NullString]::Value)) -ne [IntPtr]::Zero) { $n++ }; $n }
