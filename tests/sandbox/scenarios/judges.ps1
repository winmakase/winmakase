# The rig's own judges make no fault of their own: Typed-In, Still, a menu that opens and what lies over the desktop, each beside the way that did. No shell is needed.
# Not in the gate, as it judges the rig and no kit. publish.ps1 lets no rig out without a green one since tests/sandbox last changed.
# Must have run: nothing of the kit, it judges the rig itself
Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing -OutputAssembly C:\t\slowbox.exe -OutputType WindowsApplication -TypeDefinition 'using System; using System.Drawing; using System.Windows.Forms; static class P { [STAThread] static void Main(string[] a) { var f = new Form { Text = a[0], Width = 700, Height = 300, StartPosition = FormStartPosition.Manual, Location = new Point(200, 200 + 320 * int.Parse(a[1])) }; var b = new TextBox { Multiline = true, Dock = DockStyle.Fill, MaxLength = 0, Text = new string((char)122, int.Parse(a[2])) }; b.KeyPress += delegate { System.Threading.Thread.Sleep(int.Parse(a[3])); }; f.Controls.Add(b); f.Shown += delegate { b.SelectionStart = b.TextLength; f.Activate(); }; Application.Run(f); } }'
function Win-Of([string]$Title) { @([Desk]::Visible() | Where-Object Title -eq $Title)[0] }
Start-Process C:\t\slowbox.exe -ArgumentList 'other', '1', '0', '0'; Start-Process C:\t\slowbox.exe -ArgumentList 'slow', '0', '0', '25'
$ms = Until 20 { (Win-Of 'slow') -and (Win-Of 'other') }; Check 'set-up: two windows with a text box' ($ms -ge 0) "$ms ms"; $slow = (Win-Of 'slow').Handle; $other = Win-Of 'other'
Click ((Win-Of 'slow').X + 300) ((Win-Of 'slow').Y + 150); $ms = Until 5 { (Front).Handle -eq $slow }; Check 'set-up: the slow one is in front' ($ms -ge 0) (Say-Front (Front))
$word = 'abcdefghijklmnopqrstuvwxyzabcdefghijklmn'; foreach ($c in $word.ToCharArray()) { [Desk]::Hold([int][char]::ToUpper($c)); [Desk]::LetGo([int][char]::ToUpper($c)) }
$early = [Desk]::TextIn($slow, 3000); Click ($other.X + 300) ($other.Y + 150); $w = [Diagnostics.Stopwatch]::StartNew(); $all = Typed-In $slow 20
Check 'set-up: asked for at once, letters that are on their way are missing' ($early.Length -lt $word.Length) "$($early.Length) of $($word.Length), so this shows something"
Check 'Typed-In waits until the window has read all it was sent, also when another one is in front by now' ($all -ceq $word) "$($all.Length) of $($word.Length) after $($w.ElapsedMilliseconds) ms: $all"
Check 'and a window that has read everything is asked for some moments only' ((Measure-Command { $script:again = Typed-In $slow }).TotalMilliseconds -lt 1000 -and $again -ceq $word) $again.Length
Start-Process C:\t\slowbox.exe -ArgumentList 'long', '0', '3000', '0'; $null = Until 10 { Win-Of 'long' }; Check 'a long text comes whole' ((Typed-In (Win-Of 'long').Handle).Length -eq 3000) (Typed-In (Win-Of 'long').Handle).Length
Start-Process C:\t\slowbox.exe -ArgumentList 'stuck', '0', '0', '60000'; $null = Until 10 { Win-Of 'stuck' }; Click ((Win-Of 'stuck').X + 300) ((Win-Of 'stuck').Y + 150); $null = Until 5 { (Front).Title -eq 'stuck' }; [Desk]::Press(0x41); $said = try { Typed-In (Win-Of 'stuck').Handle 2; 'it said something' } catch { "$_" }
Check 'one that never reads them is NOT A RESULT, and no missing letter' ($said -match '^NOT A RESULT') $said
Get-Process slowbox -ErrorAction SilentlyContinue | Stop-Process -Force

# A program that puts a new file in the old one's place every 10 ms, tries once and gives up, as the shell does.
Add-Type 'using System; using System.IO; using System.Runtime.InteropServices; using System.Threading; public static class Puts { [DllImport("kernel32", CharSet = CharSet.Unicode)] static extern bool MoveFileExW(string a, string b, uint f); public static int Refused, Done; public static Thread Go(string file, int n) { Refused = Done = 0; var t = new Thread(delegate() { for (var i = 1; i <= n; i++) { File.WriteAllText(file + ".new", new string((char)120, 20000) + " " + i); if (!MoveFileExW(file + ".new", file, 1)) Refused++; Done = i; Thread.Sleep(10); } }); t.Start(); return t; } }'
$file = 'C:\t\run\still.json'; $n = 300
$t = [Puts]::Go($file, $n); while ($t.IsAlive) { $null = try { $r = New-Object IO.StreamReader (New-Object IO.FileStream $file, 'Open', 'Read', 'ReadWrite, Delete'); $r.ReadToEnd(); $r.Dispose() } catch { } }; $looking = [Puts]::Refused
$t = [Puts]::Go($file, $n); $last = ''; while ($t.IsAlive) { $last = Still $file }; $still = [Puts]::Refused
Check 'set-up: looking all the time keeps new files from coming' ($looking -ge 10) "$looking of $n refused"
Check 'Still keeps next to none away' ($still -le $looking / 5) "$still of $n refused, and $looking with a look at every moment"
[IO.File]::WriteAllText($file, 'the end'); $ms = Until 3 { (Still $file) -eq 'the end' }; Check 'and sees what is new' ($ms -ge 0) "after $ms ms"; [IO.File]::Delete($file); Check 'a file that is gone has no text' ((Still $file) -eq '') ''
# A scenario is read into rig.ps1's scope. A name there that is bound to a kind stops every scenario that uses the same name for something else: on 24 December an [int]$Part did that to
# "foreach ($part in 'cmd', 'git')" and to the session's helpers. The four that have always been there, and those that begin with rig, are nobody else's.
[int]$planted = 1
$bound = @(Get-Variable | Where-Object { $_.Name -notmatch '^(rig|Run$|Scenario$|Loaded$|OutputEncoding$|PSDefaultParameterValues$)|Preference$' -and @($_.Attributes | Where-Object { $_.GetType().Name -eq 'ArgumentTypeConverterAttribute' }) -and -not ($_.Options -band 'Constant, ReadOnly') } | ForEach-Object Name)
Check 'no name of the rig is bound to a kind, so a scenario may use it' ("$bound" -eq 'planted') "bound, with one that is planted here: $($bound -join ' ')"
$said = foreach ($part in 'cmd', 'git') { $part }; $restart = @{ a = 1 }; $kept = 'mine'; Check 'part, restart and kept are words like any other' (($said -join ' ') -eq 'cmd git' -and $restart.a -eq 1 -and $kept -eq 'mine') ($said -join ' ')
. C:\kit\rig\session-tools.ps1; Check 'the session''s helpers load' (@(Get-Command Running-From, Phase, Chord, Set-Monitors, Probed -ErrorAction Ignore).Count -eq 5) ''
# A check under a window of Windows' own is a set-up that failed, in green and in red. Start by the Windows key, one planted check of each kind, and what they did is taken out again.
function Planted([bool]$Pass, [bool]$Asks) {
  $had = $checks.Count; $script:notResult = ''; $script:rigAsks = $Asks; $said = try { Check 'planted' $Pass 'x' | Out-Null; 'it went on' } catch { "$_" }; $script:rigAsks = $true
  $r = "$said | $(@($checks | Select-Object -Skip $had | ForEach-Object { "$($_.name) is $($_.pass)" }) -join '; ') | $notResult"; while ($checks.Count -gt $had) { $checks.RemoveAt($had); $checkedAt.RemoveAt($had) }; $script:notResult = ''; $r
}
$bare = Planted $true $true; Check 'on a bare desktop a check is a check' ($bare -eq 'it went on | planted is True | ') $bare
$script:rigAsks = $false; Chord 0x5B; $ms = Until 8 { Over-All }; Check 'set-up: the Windows key opens Start' ($ms -ge 0) "after $ms ms, in front $(Say-Front (Front))"; $under = foreach ($p in $true, $false) { Planted $p $true }; $may = Planted $true $false; $script:rigAsks = $false; Bare-Desktop; $left = Over-All; $script:rigAsks = $true
Check 'under Start neither a green nor a red one counts' (@($under | Where-Object { $_ -match "^NOT A RESULT: set-up: no window of Windows' own lies over the desktop \| set-up: .* is False \| set-up: .*(SearchHost|StartMenuExperienceHost).* at 'planted', which said (True|False): x" }).Count -eq 2) ($under -join ' || ')
Check 'it does in a scenario that Start is part of' ($may -eq 'it went on | planted is True | ') $may
Check 'and what lies there before a scenario is taken off' (-not $left) "still there: $left"
# A menu that opens is a window that wants the keyboard. The shell says the same of the bar's and the wallpaper's.
Add-Type 'using System; using System.Runtime.InteropServices; public static class Mark { [DllImport("user32", CharSet = CharSet.Unicode)] public static extern bool SetPropW(IntPtr h, string n, IntPtr v); }'
Start-Process C:\t\slowbox.exe -ArgumentList 'marked', '0', '0', '0'; $null = Until 10 { Win-Of 'marked' }; $h = [IntPtr](Win-Of 'marked').Handle; $log = 'C:\t\run\planted.log'; [IO.File]::WriteAllText($log, "1 shell start x`n"); $line = " shell first-frame up=12 id=0x$('{0:x}' -f $h.ToInt64()) at=0,0 size=700x300`n"
$bar = Once { [IO.File]::AppendAllText($log, "2$line") } $shellOpened 1 $log; $null = [Mark]::SetPropW($h, 'winmakase-keyboard', [IntPtr]1); $menu = Once { [IO.File]::AppendAllText($log, "3$line") } $shellOpened 5 $log; Get-Process slowbox -ErrorAction SilentlyContinue | Stop-Process -Force
Check 'a window of the shell that wants no keyboard is no menu, and one that does is' ($bar -lt 0 -and $menu -ge 0) "without the mark $bar ms, with it $menu ms"
# What our programs have written down is kept as it is at a red.
$l = 'C:\t\home\.local\state\winmakase\logs\planted.log'; $null = New-Item -ItemType Directory -Force (Split-Path $l); [IO.File]::WriteAllText($l, 'as it was'); Keep-At-Red; [IO.File]::Delete($l); $k = "$Out\at-red\planted.log"; Check 'the logs are kept as they are at a red' ((Test-Path $k) -and [IO.File]::ReadAllText($k) -eq 'as it was') ''; if (Test-Path "$Out\at-red") { [IO.File]::Delete($k) }
# The commands are links of one file, and one that a scenario changed is a link of the kit's again and not of what was put there.
$one = 'C:\t\cmds\omarchy-menu.exe'; $names = { @(fsutil.exe hardlink list $one).Count }
if (Test-Path $one) {
  $n = & $names; $sum = (Get-FileHash $one).Hash; [IO.File]::Delete($one); [IO.File]::WriteAllText($one, 'another'); $odd = [Kit]::PutBack('C:\kit', 'C:\t', 'C:\old\put-back', $tops, [string[]]@($manifest.Keys)); Link-Commands @($odd)
  Check 'the commands are links of one file, and one that was changed is again' ($n -gt 100 -and (& $names) -eq $n -and (Get-FileHash $one).Hash -eq $sum) "$n names, now $(& $names); put back: $($odd -join ', ')"
}
# A theme that was left behind does not stay for the next one.
$k = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'; $came = [IO.File]::ReadAllText('C:\kit-light.txt'); Set-ItemProperty $k AppsUseLightTheme (1 - [int]$came) -Type DWord; $turned = (Get-ItemProperty $k).AppsUseLightTheme; As-It-Came; $now = (Get-ItemProperty $k).AppsUseLightTheme
Check 'Windows'' programs are light or dark again as this Windows came' ("$turned" -ne $came -and "$now" -eq $came) "it came with $came, was turned to $turned, and is $now"
# Which ground a set-up failed on. The four kinds, each by a real click or window, and the line that the verdict gets.
$s = [Desk]::Screen()[0]; $wide = $s.R - $s.L; $high = $s.B - $s.T
Click ([int]($wide / 4)) ($high - 8); $ms = Until 5 { (Front).Class -eq 'Shell_TrayWnd' }; Check 'set-up: a click gives the taskbar the keyboard' ($ms -ge 0) (Say-Front (Front)); $bar = Ground (Front)
Click ([int]($wide / 2)) 60; $ms = Until 5 { (Front).Class -in 'Progman', 'WorkerW' }; Check 'set-up: a click gives the desktop the keyboard' ($ms -ge 0) (Say-Front (Front)); $desk = Ground (Front)
Start-Process C:\t\slowbox.exe -ArgumentList 'own', '0', '0', '0'; $null = Until 10 { Win-Of 'own' }; Click ((Win-Of 'own').X + 300) ((Win-Of 'own').Y + 150); $null = Until 5 { (Front).Title -eq 'own' }; $own = Ground (Front); $none = Ground $null; Get-Process slowbox -ErrorAction SilentlyContinue | Stop-Process -Force
Check 'the desktop, a window of its own, the taskbar and nobody are told apart' ("$($desk.kind) $($own.kind) $($bar.kind) $($none.kind)" -eq 'desktop own other other') "$($desk.front), $($own.front), $($bar.front), $($none.front)"
Check 'a set-up that failed on the desktop or on its own window gets no word about the ground' (-not (Ground-Line $desk $own 'x') -and -not (Ground-Line $desk $null 'x')) ''
$l = Ground-Line $bar $own 'the one before'; Check 'one that began with the taskbar in front does, with who ran before' ($l -match '\[Shell_TrayWnd\], the taskbar had the keyboard when the scenario began, after the one before\.' -and $l -notmatch 'when the set-up failed') $l
$l = Ground-Line $desk $bar 'x'; Check 'and so does one that lost its window to it later' ($l -match 'had it when the set-up failed' -and $l -notmatch 'when the scenario began') $l
