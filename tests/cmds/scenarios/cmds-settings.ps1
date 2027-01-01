# Red means: somebody's own settings are overwritten with Omarchy's after another program has saved shell.json (354e76c, b92b2df and before).
# Or OmaStats' button ends no program, or says so of one that is still there.
# Or jq can't read what bash hands it through a pipe, or in an argument longer than 32767 letters (ec2737a and before).
# Or OmaSettings' page has empty places for the gaps, as hyprctl says "no such option" of one that Hyprland has: that is in the middle of the JSON, and jq takes none of it (cmds-planted-jq-ok-1225-225218).
# Or "omarchy bar position" leaves the bar where it was.
# Or "omarchy restart shell" leaves no bar, or two, or a bar whose apps hold Omarchy's folder, so that an update can't clear up (da31bf7 and before).
# Or a shell that runs doesn't find an app that has just been put in.
# Runs once: the read is refused by force, not by luck.
# Must have run: jq, quickshell, winmakase-hypr
function Native([string]$Exe, [string]$Arguments = '') {
  $i = New-Object Diagnostics.ProcessStartInfo $(if ($Exe -match '^\w:') { $Exe } else { "C:\t\cmds\$Exe.exe" }), $Arguments
  $i.UseShellExecute = $false; $i.CreateNoWindow = $true; $i.RedirectStandardOutput = $true; $i.RedirectStandardError = $true; $i.StandardOutputEncoding = [Text.Encoding]::UTF8
  $w = [Diagnostics.Stopwatch]::StartNew(); $p = [Diagnostics.Process]::Start($i); $o = $p.StandardOutput.ReadToEndAsync(); $e = $p.StandardError.ReadToEndAsync()
  $ended = $p.WaitForExit(240000); $ms = [math]::Round($w.Elapsed.TotalMilliseconds, 1); if (-not $ended) { $p.Kill() }
  $said = foreach ($t in $o, $e) { if ($t.Wait(2000)) { $t.Result } else { ' (something still holds its output open)' } }
  [pscustomobject]@{ ms = $ms; code = $(if ($ended) { $p.ExitCode } else { -1 }); said = $(if ($ended) { ($said -join '').Trim() } else { "no answer in 240 s $said" }) }
}

Add-Type -TypeDefinition @'
using System; using System.IO; using System.Runtime.InteropServices; using System.Text;
public static class Held {
  [DllImport("kernel32", CharSet = CharSet.Unicode, SetLastError = true)] static extern IntPtr CreateFileW(string n, uint access, uint share, IntPtr s, uint how, uint flags, IntPtr t);
  [DllImport("kernel32", SetLastError = true)] static extern bool SetFileInformationByHandle(IntPtr h, int what, byte[] info, int size);
  [DllImport("kernel32")] static extern bool CloseHandle(IntPtr h);
  // What a rename does in Windows: open the file for deletion, name it anew, close it. Here with a pause before the end.
  // While it is held somebody opens it as Qt does, sharing reading and writing but not deletion.
  public static string Seen = "";
  public static int Replace(string from, string to, int ms) {
    var h = CreateFileW(from, 0x110000, 7, IntPtr.Zero, 3, 0, IntPtr.Zero); if (h == new IntPtr(-1)) return Marshal.GetLastWin32Error();
    try {
      var name = Encoding.Unicode.GetBytes(to); var b = new byte[24 + name.Length]; b[0] = 1; BitConverter.GetBytes(name.Length).CopyTo(b, 16); name.CopyTo(b, 20);
      if (!SetFileInformationByHandle(h, 3, b, b.Length)) return Marshal.GetLastWin32Error();
      if (ms == 0) return 0;
      System.Threading.Thread.Sleep(ms / 2); try { using (File.Open(to, FileMode.Open, FileAccess.Read, FileShare.ReadWrite)) Seen = "let in"; } catch (IOException e) { Seen = "refused 0x" + e.HResult.ToString("X8"); }
      System.Threading.Thread.Sleep(ms / 2); return 0;
    } finally { CloseHandle(h); }
  }
}
'@
$env:WINMAKASE_MOUNT = 'C:/t'; $own = 'C:\t\home\.config\omarchy\shell.json'
function Text-Of([string]$File) { $s = New-Object IO.StreamReader ([IO.File]::Open($File, 'Open', 'Read', 'ReadWrite, Delete')); try { $s.ReadToEnd() } finally { $s.Dispose() } }
function Refused { [regex]::Matches((Text-Of "$Out\shell.txt"), 'Read of \S*shell\.json failed').Count }
# Where the bar is, as Windows keeps the room for it.
function Bar-At { $s = [Desk]::Screen(); if ($s[1].T -gt $s[0].T) { 'top' } elseif ($s[1].L -gt $s[0].L) { 'left' } elseif ($s[1].B -lt $script:floor) { 'bottom' } else { 'nowhere' } }
# Windows refuses it while somebody has the old file open, as the shell does for a moment after it has saved. A program that saves a file tries again then, and so does this.
function Put([string]$Text, [int]$Hold) { [IO.File]::WriteAllText("$own.mine", $Text, (New-Object Text.UTF8Encoding $false)); $script:tries = 0; $null = Until 5 { $script:tries++; $script:put = [Held]::Replace("$own.mine", $own, $Hold); $script:put -notin 5, 32 }; $script:put }
function Must-Put { Check 'set-up: the other file came in the place of the shell''s' ($script:put -eq 0) "Windows said $($script:put) after $($script:tries) tries" }
function In-File { [regex]::Match((Text-Of $own), '"position": "(\w+)"').Groups[1].Value }
Check-Omarchy 'before'
# jq as scripts call it: first the ways that always worked, then a pipe as OmaSettings has it (lib/state.sh), and more than Windows lets one program hand another.
function In-Bash([string]$Text) { [IO.File]::WriteAllText('C:\t\run\jq.sh', $Text); (Native 'C:\git\usr\bin\bash.exe' '/t/run/jq.sh').said }
$null = New-Item -ItemType Directory -Force C:\t\run; [IO.File]::WriteAllText('C:\t\run\a.json', '{"a": 1}')
$said = In-Bash 'jq -r .a /t/run/a.json; jq -r .a < /t/run/a.json; jq -r .a C:/t/run/a.json'; Check 'jq reads a file by its name in the session, by Windows'' own and from outside, and ends its lines as Linux does' ($said -ceq "1`n1`n1") $said.Replace("`r", '<CR>').Replace("`n", ' / ')
$letters = "Caf$([char]0xE9) $([char]0x65E5)$([char]0x672C)"; $said = In-Bash "jq -rn --arg x '$letters' '`$x, (`$x | length), (`$x | test(""^Caf. ..`$""))'"; Check 'letters of any language go in and out of it' ($said -ceq "$letters`n7`ntrue") $said.Replace("`n", ' / ')
$said = In-Bash 'jq -c -s add <(echo ''{"a": 1}'') <(echo ''{"b": 2}'')'; Check 'it reads what two other commands say' ($said -ceq '{"a":1,"b":2}') $said
$said = In-Bash 'long=$(printf "x%.0s" {1..40000}); jq -rn --arg x "$long" ''$x | length'''; Check 'and takes 40000 letters at once' ($said -ceq '40000') $said
# The app that is opened from the menu further down, by a program of its own: a link's name also finds the program behind it, and for one to cmd.exe the menu offered Command Prompt (cmds-settings-1226-142844).
# It says where it works by writing it down, and stays.
$where = 'C:\t\run\where.txt'; Remove-Item $where -ErrorAction SilentlyContinue
$exe = 'C:\t\run\zwhere.exe'; Add-Type -OutputAssembly $exe -OutputType WindowsApplication -TypeDefinition 'static class P { static void Main() { System.IO.File.WriteAllText(@"C:\t\run\where.txt", System.Environment.CurrentDirectory); System.Threading.Thread.Sleep(600000); } }'
# Whether the shell has stored it: the names in its list are UTF-16, the high byte first.
function Listed { $f = "$env:LOCALAPPDATA\quickshell\cache\apps\list"; try { $s = [IO.File]::Open($f, 'Open', 'Read', 'ReadWrite, Delete') } catch { return $false }; try { $b = New-Object byte[] $s.Length; $null = $s.Read($b, 0, $b.Length) } finally { $s.Dispose() }; [Text.Encoding]::GetEncoding(28591).GetString($b).Contains(("Zwfolder".ToCharArray() -join "`0")) }
$script:floor = [Desk]::Screen()[1].B
# Somebody's own settings: the lock after 777 seconds, and the bar at the left and then at the bottom. Omarchy's defaults say 300 and top.
$text = [IO.File]::ReadAllText('C:\t\omarchy\config\omarchy\shell.json'); $mine = $text.Replace('"position": "top"', '"position": "bottom"').Replace('"lock": 300', '"lock": 777')
$null = New-Item -ItemType Directory -Force (Split-Path $own); [IO.File]::WriteAllText($own, $text.Replace('"lock": 300', '"lock": 777'), (New-Object Text.UTF8Encoding $false))
Limit 'the shell answers' (Start-Shell) 30000; Must 'the bar is up, at the top' ((Bar-At) -eq 'top') "bar at the $(Bar-At)"
# Put in with the shell running, as that one looks again after a link has changed. One that starts looks once, and has no app that came a moment before it (cmds-settings-1226-090525 and -151730).
# The link says nothing about a folder, as Windows' own often do: then the app works where the one works that opens it.
$link = (New-Object -ComObject WScript.Shell).CreateShortcut('C:\ProgramData\Microsoft\Windows\Start Menu\Programs\Zwfolder.lnk'); $link.TargetPath = $exe; $link.WorkingDirectory = ''; $link.Save()
$left = $mine.Replace('"position": "bottom"', '"position": "left"')
# Forced: another file comes in its place, with the bar on the left, and is held for 0.4 s. A shell that reads it has the bar on the left, one that is refused goes to the defaults.
$e = Put $left 400; $soon = Bar-At; $ms = Until 10 { (Bar-At) -eq 'left' }; $n = Refused; $at = Bar-At; Shot 'after-a-held-file'
Check 'set-up: the file was held, so that whoever opens it as Qt does is refused' ($e -eq 0 -and [Held]::Seen -eq 'refused 0x80070020') "error $e, $([Held]::Seen)"
Check 'the shell takes the user''s new settings all the same' ($at -eq 'left') "bar at the $soon at once, at the left after $ms ms, now at the $at, $n reads refused"
$r = Native 'omarchy-shell' 'shell setPluginEnabled omarchy.emojis false'; $null = Until 10 { (Still $own) -match 'omarchy\.emojis' }; $now = Text-Of $own; Copy-Item $own "$Out\shell-after.json"
Check 'and the next change in the shell leaves them in the file' ($now -match '"lock": 777' -and $now -match '"position": "left"' -and $now -match 'omarchy.emojis') "$($r.said); lock after $([regex]::Match($now, '"lock": (\d+)').Groups[1].Value) s, bar at the $([regex]::Match($now, '"position": "(\w+)"').Groups[1].Value)"
# The control: held again, but then the shell is told to read again, as our commands tell it after each change.
$e = Put $mine 400; $said = In-File; $n = Refused; $at = Bar-At; Must-Put; $r = Native 'omarchy-shell' 'shell reloadConfig'; $ms = Until 10 { (Bar-At) -eq 'bottom' }
# A file that says something else than what was put there has been written over by the shell, with settings that were older.
Check 'told to read again it has them in any case' ($ms -ge 0) "put there after $tries tries, and then the file said $said; bar at the $at before, $($r.said), at the bottom after $ms ms; now the file says $(In-File)"
$r = Native 'omarchy-shell' 'shell setPluginEnabled omarchy.emojis false'; $null = Until 10 { (Still $own) -match 'omarchy\.emojis' }; $now = Text-Of $own; Check 'and keeps them in the file then' ($now -match '"lock": 777' -and $now -match '"position": "bottom"' -and $now -match 'omarchy.emojis') "$($r.said); lock after $([regex]::Match($now, '"lock": (\d+)').Groups[1].Value) s, bar at the $([regex]::Match($now, '"position": "(\w+)"').Groups[1].Value)"
# To a side where it isn't and back, by the command that Omarchy's menu runs.
$r = Native 'omarchy-bar' 'position left'; $away = Until 10 { (Bar-At) -eq 'left' }; $back = Native 'omarchy-bar' 'position top'; $ms = Until 10 { (Bar-At) -eq 'top' }
Check '"omarchy bar position" moves the bar' ($r.code -eq 0 -and $back.code -eq 0 -and $away -ge 0 -and $ms -ge 0) "at the left after $away ms, at the top after $ms ms, exit $($r.code) and $($back.code): $($r.said) $($back.said)"
# What OmaStats' panel runs for its button that ends a program: a script of its own, by its place, and ours answers for it. The program is made here, has no window and is nobody's, and Windows says how it ended.
$ask = 'C:\else\plugins\crmne.omastats\process-actions.py'; $null = New-Item -ItemType File -Force $ask
$name = 'zwlonely'; $exe = "C:\else\$name.exe"; Add-Type -OutputAssembly $exe -OutputType WindowsApplication -TypeDefinition 'static class P { static void Main() { System.Threading.Thread.Sleep(600000); } }'
$p = Start-Process $exe -PassThru; $r = Native 'python3' "$ask list $name"; $m = @(($r.said | ConvertFrom-Json).members)[0]; Must 'OmaStats sees a program that it may end' ($m.pid -eq $p.Id -and $m.canTerminate) $r.said
$r = Native 'python3' "$ask apply $name [[$($m.pid),\`"$($m.start)\`"]]"; $gone = $p.WaitForExit(5000); Check 'and its button ends it' ($gone -and $p.ExitCode -eq 1 -and $r.said -match '"sent":1') "$($r.said), gone: $gone$(if ($gone) { ", exit $($p.ExitCode)" })"; if (-not $gone) { $p.Kill() }
# OmaSettings by Tobias Wiking (MIT), at dfadccb, asked as its window asks it: `set` is what a switch does, and `state hypr` what the window reads again after a click. All of `state` takes 14 s the first time and
# 7 s after that, and has never been red when this part of it was right. What is true Windows says: where two windows lie.
$oma = 'C:\else\plugins\io.github.twiking.omasettings'; $null = New-Item -ItemType Directory -Force $oma; & "$env:SystemRoot\System32\tar.exe" -xf C:\t\cmds\plugins\omasettings.tar -C $oma
function Oma([string]$Words) { Native 'C:\git\usr\bin\bash.exe' "$($oma.Replace('\', '/'))/bin/omasettings $Words" }
Add-Type 'using System; using System.Runtime.InteropServices; public static class Seen { [DllImport("dwmapi")] static extern int DwmGetWindowAttribute(IntPtr h, int what, int[] r, int size); public static int[] At(long h) { var r = new int[4]; DwmGetWindowAttribute(new IntPtr(h), 9, r, 16); return r; } }'
# DWM ends at the native line. The gap starts at the outer edge of the painted
# frame. Inactive tiles share a surface, so read its clipped region at mid-height.
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class FrameEdge {
  [DllImport("gdi32")] static extern IntPtr CreateRectRgn(int l, int t, int r, int b);
  [DllImport("user32")] static extern int GetWindowRgn(IntPtr h, IntPtr region);
  [DllImport("gdi32")] static extern bool PtInRegion(IntPtr region, int x, int y);
  [DllImport("gdi32")] static extern bool DeleteObject(IntPtr obj);
  public static int Outside(long h, int x, int y, int step) {
    var region = CreateRectRgn(0, 0, 0, 0);
    try {
      if (GetWindowRgn(new IntPtr(h), region) <= 1) return 0;
      int n = 0;
      while (PtInRegion(region, x + n * step, y)) n++;
      return n;
    } finally { DeleteObject(region); }
  }
}
'@
function Gaps {
  $visible = @([Desk]::Visible())
  $l = @($visible | Where-Object { $_.Title -like 'zwgap*' } | ForEach-Object { , [Seen]::At($_.Handle) } | Sort-Object { $_[0] })
  if ($l.Count -ne 2) { return "$($l.Count) windows" }
  $frames = @($visible | Where-Object Class -eq 'noren-rings')
  foreach ($rect in $l) {
    $y = [int](($rect[1] + $rect[3]) / 2)
    $left = $right = 0
    foreach ($frame in $frames) {
      $left = [Math]::Max($left, [FrameEdge]::Outside($frame.Handle, ($rect[0]-1-$frame.X), ($y-$frame.Y), -1))
      $right = [Math]::Max($right, [FrameEdge]::Outside($frame.Handle, ($rect[2]-$frame.X), ($y-$frame.Y), 1))
    }
    if ($frames.Count -and (!$left -or !$right)) { return "frame not aligned at $($rect[0]) and $($rect[2])" }
    $rect[0] -= $left
    $rect[2] += $right
  }
  "gaps of $(($l[1][0] - $l[0][2]) / 2) and $($l[0][0])"
}
$exe = 'C:\t\run\zwgap.exe'; Add-Type -OutputAssembly $exe -OutputType WindowsApplication -ReferencedAssemblies System.Windows.Forms 'using System.Windows.Forms; static class P { static void Main(string[] a) { Application.Run(new Form { Text = a[0] }); } }'
$two = foreach ($t in 'zwgap one', 'zwgap two') { Start-Process $exe """$t""" -PassThru }; $ms = Until 15 { (Gaps) -eq 'gaps of 5 and 10' }; Must 'set-up: two windows lie side by side with Omarchy''s gaps' ($ms -ge 0) (Gaps)
$r = Oma 'set gaps-out 30'; $ms = Until 10 { (Gaps) -eq 'gaps of 5 and 30' }; Check 'OmaSettings'' switch does what it says' ($ms -ge 0) "$($r.ms) ms, and $ms ms later $(Gaps); $($r.said)"
$r = Oma 'state hypr'; $hypr = try { ($r.said -split "`n")[0] | ConvertFrom-Json } catch { }; $page = "gaps of $($hypr.hypr.'gaps-in') and $($hypr.hypr.'gaps-out')"
Check 'and its page shows the gaps that are there, nobody''s and the switch''s' ($page -eq 'gaps of 5 and 30' -and $page -eq (Gaps)) "the page: $page; the desk: $(Gaps); $($r.ms) ms, $($r.said.Length) letters: $($r.said.Substring([math]::Max(0, $r.said.Length - 300)))"
$two | Stop-Process -Force -ErrorAction SilentlyContinue

# ---- Another shell in the place of the one that runs ----
# Which folders in this one Windows can't delete, as some program has them for its working folder. Asked of the folder and of no program: a program's own word on where it works
# is in its memory, and that we read of nobody. So it is said which folder is held, and not by whom. As in tests/install/guest/session.ps1.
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
$ms = Until 60 { Listed }; Must 'the shell that runs lists a new app by itself' ($ms -ge 0) "$ms ms after this began to look"
Plain-Wallpaper; $cur = $shell
function Again([bool]$Ended) {
  # The old one is held and asked itself. Windows gives the number of one that has ended to the next program, and a look for the number can't tell the two apart (cmds-settings-1226-093657, where nothing else says that it was still there).
  $last = [Desk]::Keep($cur); $was = $last.Id; if ($Ended) { Stop-Process -Id $was -Force }; $r = Native 'omarchy-restart-shell'
  $all = @(Get-Process quickshell -ErrorAction SilentlyContinue | Where-Object { $_.Id -ne $was -and -not $_.HasExited }); $old = -not $last.HasExited; if ($all.Count) { $script:cur = $all[0] }
  [pscustomobject]@{ Good = ($r.code -eq 0 -and $all.Count -eq 1 -and -not $old); Said = "exit $($r.code) after $($r.ms) ms, $($all.Count) new shells, the old one is there: $old, it said: $($r.said)" }
}
$r = Again $false; Check 'with a shell running it brings another in its place' $r.Good $r.Said
$r = Again $true; Check 'and right after the end of one it brings one back' $r.Good $r.Said
# Where they work. First a program of ours in a folder of Omarchy's, so that this is known to see one.
$in = 'C:\t\omarchy\themes'; $p = Start-Process charmap.exe -WorkingDirectory $in -PassThru; $ms = Until 10 { @([Sits]::In('C:\t\omarchy')) -contains $in }; $p.Kill(); [void]$p.WaitForExit(5000)
Check 'set-up: a program that works in a folder of Omarchy is seen' ($ms -ge 0) "$ms ms"
$ms = Once { Native 'omarchy-menu' 'summon apps' } $shellOpened; Must 'the menu opens, with the keyboard' ($ms -ge 0 -and (Until 5 { (Front).Process -eq $cur.Id }) -ge 0) "$ms ms, in front $(Say-Front (Front))"
Keys 'zwfolder'; Pause 300 'somebody who types fast and knows what he wants'; Shot 'apps'; Keys '{ENTER}'; $ms = Until 15 { Get-Process zwhere -ErrorAction SilentlyContinue }
Check 'an app is opened from the menu' ($ms -ge 0) "$ms ms"
$null = Until 5 { Still $where }; $at = (Still $where).Trim(); Check 'and works in the user''s own folder' ($at -eq $env:USERPROFILE) $at
$held = @([Sits]::In('C:\t\omarchy')); Check 'and nothing of the session works in the folder of Omarchy' ($held.Count -eq 0) "held: $($held -join ', ')"
Get-Process zwhere -ErrorAction SilentlyContinue | Stop-Process -Force; $script:shell = $cur; Check 'the shell is still running' (Shell-Alive)
Remove-Item 'C:\ProgramData\Microsoft\Windows\Start Menu\Programs\Zwfolder.lnk'
Check-Omarchy 'after'
