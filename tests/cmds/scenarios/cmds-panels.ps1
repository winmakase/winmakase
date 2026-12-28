# What our commands change on the desktop and in the bar, one after the other in one session, as each of them needs nothing but a running shell.
# Red means: one of these doesn't do its work. The keyboard's layouts: the bar says ENG and not EN, or Super+I switches nothing. Stay Awake and the silence of notifications: the menu's row is behind the bar's sign. Dropbox: "Not installed" on a PC that has it. Light and dark: Windows' programs don't follow the theme, or the user's own choice is lost. A network's sign-in page: it doesn't open, or something of it stays behind. All but Stay Awake are so in ec2737a and before, and the row for silence up to fourteen.
# Not looked at here: that the sign-in page goes when the internet is there. No test machine can go online, so a real network with such a page has to show it.
# Runs once: each step waits for what it asks for, and says how long that took.
# Must have run: quickshell, winmakase-hypr, winmakase-omarchy
. C:\kit\rig\ledger.ps1
# A program of ours, asked and waited for: how it ended and what it said.
function Native([string]$Exe, [string]$Arguments = '') {
  $i = New-Object Diagnostics.ProcessStartInfo $Exe, $Arguments; $i.UseShellExecute = $false; $i.CreateNoWindow = $true; $i.RedirectStandardOutput = $true; $i.RedirectStandardError = $true
  $p = [Diagnostics.Process]::Start($i); $o = $p.StandardOutput.ReadToEndAsync(); $e = $p.StandardError.ReadToEndAsync(); if (-not $p.WaitForExit(60000)) { $p.Kill(); return @{ code = -1; said = 'no answer in 60 s' } }
  @{ code = $p.ExitCode; said = "$($o.Result)$($e.Result)".Trim() }
}
# One thing of the five. Where it can't go on, the others still have their turn: what stopped it is red already. A fault of the test's own ends all of it, as ever.
function Part([scriptblock]$Do) { try { & $Do } catch { if ("$_" -notlike 'it ends here*') { throw } } }

# ---- What they need ----
Add-Type -AssemblyName System.Windows.Forms
Add-Type 'using System; using System.Runtime.InteropServices; public static class Lay { [DllImport("user32", CharSet = CharSet.Unicode)] public static extern IntPtr LoadKeyboardLayoutW(string id, uint how); [DllImport("user32")] public static extern bool UnloadKeyboardLayout(IntPtr l); [DllImport("user32")] static extern IntPtr GetKeyboardLayout(uint thread); [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr w, IntPtr p); [DllImport("user32")] static extern IntPtr GetForegroundWindow(); public static string Front() { return (GetKeyboardLayout(GetWindowThreadProcessId(GetForegroundWindow(), IntPtr.Zero)).ToInt64() & 0xFFFF).ToString("x"); } }'
function Label { "$(@((See).bar | Where-Object { $_.id -match 'keyboard' } | ForEach-Object { $_.texts } | ForEach-Object { $_.t }) -join ' ')" }
function Xkb([string]$Words) { $p = Start-Process C:\t\cmds\xkbcli.exe $Words -PassThru -Wait -WindowStyle Hidden; $p.ExitCode }
$exe = 'C:\t\run\zwlayout.exe'; Add-Type -OutputAssembly $exe -OutputType WindowsApplication -ReferencedAssemblies System.Windows.Forms 'using System.Windows.Forms; static class P { static void Main() { var f = new Form { Text = "zwlayout" }; f.Controls.Add(new TextBox()); Application.Run(f); } }'

$awake = 'C:\t\home\.local\state\omarchy\indicators\stay-awake'
# Whom Windows names for keeping the PC awake.
function Asked { powercfg.exe /requests 2>&1 | Out-String }
function Kept { (Asked) -match 'winmakase-omarchy\.exe' }
# Chooses a row in the menu, again until what it does is seen. One that the menu doesn't offer does nothing. The shell is asked itself, as by the menu's
# sign in the bar: omarchy-menu renews the rows each time, and so would hide that nobody had.
function Chosen([string]$Row, [scriptblock]$Does) { Until 8 { $null = Ipc shell summon omarchy.menu ('{\"menu\":\"trigger.toggle.' + $Row + '\"}'); (Until 3 $Does) -ge 0 } }

# What the panel says of itself, and nothing as long as the shell has none ("Target not found.").
function Panel { $r = Native 'C:\t\cmds\omarchy-shell.exe' 'omarchy.dropbox status'; if ($r.code -eq 0 -and $r.said -notmatch 'not found') { $r.said } }
function Shows([string]$What, [string]$Wanted) { $ms = Until 8 { $null = Native 'C:\t\cmds\omarchy-shell.exe' 'omarchy.dropbox refresh'; (Panel) -eq $Wanted }; Check $What ($ms -ge 0) "'$(Panel)' after $ms ms" }
# Dropbox as it lies on a PC: the folder, the file that says where it is (help.dropbox.com/installs/locate-dropbox-folder), and a program that does nothing in the place of the real one.
$root = 'C:\t\Dropbox (Personal)'; $client = "$env:LOCALAPPDATA\Dropbox\Client"; $info = "$env:APPDATA\Dropbox"; $null = New-Item -ItemType Directory -Force "$root\Work", $client, $info; [IO.File]::WriteAllText("$root\Work\plan.txt", ('x' * 1234))
Add-Type -OutputAssembly "$client\Dropbox.exe" -OutputType WindowsApplication 'public static class P { public static void Main() { System.Threading.Thread.Sleep(120000); } }'

# A program that runs all the while. Windows tells its window when programs are to look otherwise.
Add-Type -ReferencedAssemblies System.Windows.Forms @'
using System; using System.Runtime.InteropServices; using System.Threading; using System.Windows.Forms;
public class Hears : NativeWindow {
  public static int Told; static Hears it; // kept: Windows' own memory keeper takes a window that nobody holds
  public static void Start() { var t = new Thread(() => { it = new Hears(); it.CreateHandle(new CreateParams()); Application.Run(); }); t.IsBackground = true; t.SetApartmentState(ApartmentState.STA); t.Start(); }
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr SendMessageTimeoutW(IntPtr to, uint m, IntPtr w, string l, uint how, uint ms, IntPtr r);
  // What Windows' own settings do when that is changed there.
  public static void Tell() { SendMessageTimeoutW(new IntPtr(0xFFFF), 0x1A, IntPtr.Zero, "ImmersiveColorSet", 2, 1000, IntPtr.Zero); }
  protected override void WndProc(ref Message m) { if (m.Msg == 0x1A && m.LParam != IntPtr.Zero && Marshal.PtrToStringUni(m.LParam) == "ImmersiveColorSet") Interlocked.Increment(ref Told); base.WndProc(ref m); }
}
'@
[Hears]::Start(); $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'; if (-not (Test-Path $key)) { $null = New-Item $key -Force } # -Force on one that is there empties it, and a Windows without the taskbar's own setting is dark for whoever comes next
function His([int]$Light) { Set-ItemProperty $key AppsUseLightTheme $Light -Type DWord }
# What Windows says to a program that starts now and asks how it is to look: the background is white or black.
function Programs { $r = Native 'powershell.exe' '-NoProfile -Command "$null = [Windows.UI.ViewManagement.UISettings, Windows.UI.ViewManagement, ContentType = WindowsRuntime]; (New-Object Windows.UI.ViewManagement.UISettings).GetColorValue([Windows.UI.ViewManagement.UIColorType]::Background).R"'; switch ($r.said) { '255' { 'light' } '0' { 'dark' } default { "'$($r.said)'" } } }
function Is([string]$What, [string]$Wanted, [scriptblock]$Do) { $told = [Hears]::Told; $r = & $Do; $now = Programs; $ms = if ($now -eq $Wanted) { Until 2 { [Hears]::Told -gt $told } } else { -1 }; Check $What ($now -eq $Wanted -and $ms -ge 0) "programs are $now, told after $ms ms$(if ($r.said) { ", $($r.said)" })" }

Add-Type -Namespace Win -Name Close -MemberDefinition '[DllImport("user32")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);'
$kept = 'C:\t\run\omarchy-captive-portal'
# As the panel calls it. The browser is the one that it has started, and whatever that has started.
$portal = 'C:\t\cmds\omarchy-network-captive-portal.exe'
function Sign-In { $i = New-Object Diagnostics.ProcessStartInfo $portal, 'http://ping.omacom.io/nm-check.txt'; $i.UseShellExecute = $false; $i.CreateNoWindow = $true; [Diagnostics.Process]::Start($i) }
# Nobody is older than whoever started him. An older one had a starter that has ended, and Windows has given its number out again.
function Its($Root) {
  $all = @(Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId, Name, CreationDate, CommandLine); $found = @(); $born = @{ ($Root.Id) = $Root.StartTime }
  do { $next = @($all | Where-Object { $by = $born[[int]$_.ParentProcessId]; $by -and $_.CreationDate -ge $by -and -not $born.ContainsKey([int]$_.ProcessId) }); $next | ForEach-Object { $born[[int]$_.ProcessId] = $_.CreationDate }; $found += $next } while ($next)
  $found
}
function Page($Root) { $its = @(Its $Root | ForEach-Object { $_.ProcessId }); [Desk]::Visible() | Where-Object { $_.Process -in $its -and $_.W -gt 200 -and $_.H -gt 200 } | Select-Object -First 1 }
function Opened([string]$When) {
  if (-not (Test-Path $portal)) { Must "the page opens in a window of its own$When" $false "there is no $portal" }
  $script:p = Sign-In; $ms = Until 15 { $script:page = Page $p; $page }; $script:browser = @(Its $p)
  Must "the page opens in a window of its own$When" ($ms -ge 0 -and (Test-Path $kept)) "after $ms ms, $($page.Class) $($page.W)x$($page.H), $(@($browser | ForEach-Object { $_.Name } | Sort-Object -Unique) -join ' '), $(if ($p.HasExited) { "the command ended with $($p.ExitCode)" } else { 'the command waits' })"
}
# The same number and name is not enough: Windows gives a number out again at once, and Edge may start anew by itself. One who is as old as well is the same.
function Left { @($browser | Where-Object { $q = Get-Process -Id $_.ProcessId -ErrorAction Ignore; $q -and "$($q.ProcessName).exe" -eq $_.Name -and (Get-CimInstance Win32_Process -Filter "ProcessId=$($_.ProcessId)" -Property CreationDate).CreationDate -eq $_.CreationDate }) }
function Gone([string]$What) { $ms = Until 10 { -not (Left) }; Check $What ($browser.Count -and $ms -ge 0) "$($browser.Count) programs of it, $(if ($ms -ge 0) { "gone after $ms ms" } else { "still there: $(@(Left | ForEach-Object { "$($_.Name) $($_.ProcessId) of $($_.ParentProcessId) $([regex]::Match($_.CommandLine, '--type=\S+').Value)" }) -join ', ')" })" }

# ---- Before anything of ours runs ----
$env:WINMAKASE_MOUNT = 'C:/t'; Check-Omarchy 'before'; $taskbar = (Get-ItemProperty $key).SystemUsesLightTheme; $apps = (Get-ItemProperty $key).AppsUseLightTheme
Check 'set-up: Windows says who keeps the PC awake' ((Asked) -match 'SYSTEM:') (Asked).Trim()
# The user's programs are light, and the theme that the session starts with is dark.
His 0; $dark = Programs; His 1; $light = Programs; Check 'set-up: Windows says which of the two it is' ($dark -eq 'dark' -and $light -eq 'light') "$dark, then $light"
[GC]::Collect(); [GC]::WaitForPendingFinalizers(); [Hears]::Tell(); $ms = Until 5 { [Hears]::Told }; Check 'set-up: the test hears it when all windows are told' ($ms -ge 0) "after $ms ms"
# Setup sets a theme before anybody has started us, and nothing would ever give the look back. Not tokyo-night:
# its background has the colour of the shell's start-up cover, and Start-Shell would wait 90 s for that to go.
$file = 'C:\t\home\.local\state\winmakase\apps-look.json'; $r = Native 'C:\t\cmds\omarchy-theme-set.exe' 'nord'; $now = Programs
Check 'a theme that is set while nothing of ours runs leaves them as they are' ($r.code -eq 0 -and $now -eq 'light' -and -not (Test-Path $file)) "programs are $now, exit $($r.code) $($r.said), $(if (Test-Path $file) { 'and it has written that down' } else { 'nothing written down' })"
$types = [Windows.Forms.InputLanguage]::DefaultInputLanguage.Culture.Name; Check 'set-up: this PC types English' ($types -eq 'en-US') $types; $german = [Lay]::LoadKeyboardLayoutW('00000407', 0x80)
try {
  Open-Ledger; Remove-Item Env:WINMAKASE_OMARCHY_DRY_RUN # it is for reading the bar here, and what is asked for is to happen
  Is 'programs are dark when the session starts with a dark theme' 'dark' { Limit 'the shell answers' (Start-Shell) 30000 }
  Must 'the shell runs' (Shell-Alive)

  # ---- The keyboard's layouts ----
  Part {
    # What OmaSettings asks before it writes a layout down.
    $codes = if (Test-Path C:\t\cmds\xkbcli.exe) { "$(Xkb 'compile-keymap --layout de') $(Xkb 'compile-keymap --layout nonsense')" } else { 'there is no xkbcli' }; Check 'a layout that Windows has can be chosen, and no other' ($codes -eq '0 1') $codes
    $w = Start-Process $exe -PassThru
    try {
      $ms = Until 10 { (Front).Title -eq 'zwlayout' -and [Lay]::Front() -eq '409' }; Must 'a new window has the keyboard, and it types English' ($ms -ge 0) "$(Say-Front (Front)), language $([Lay]::Front())"
      $ms = Until 8 { (Label) -eq 'EN' }; Check 'the bar has the language''s two letters, as Omarchy does' ($ms -ge 0) "'$(Label)' after $ms ms"
      # Whoever is still in English could not be seen to come back to it.
      Chord ([int[]]@(0x5B, 0x49)); $ms = Until 5 { [Lay]::Front() -eq '407' }; Must 'Super+I goes to the next layout' ($ms -ge 0) "language $([Lay]::Front()) after $ms ms"
      $ms = Until 5 { (Label) -eq 'DE' }; Check 'and the bar says so' ($ms -ge 0) "'$(Label)' after $ms ms"
      $was = [Lay]::Front(); Chord ([int[]]@(0x5B, 0xA0, 0x49)); $ms = Until 5 { [Lay]::Front() -eq '409' }; Check 'Super+Shift+I goes back' ($was -eq '407' -and $ms -ge 0) "language $was before, $([Lay]::Front()) after $ms ms"
    } finally { Stop-Process -Id $w.Id -Force -ErrorAction SilentlyContinue }
  }

  # ---- Stay Awake: a click on the bar's sign writes one file and tells nobody else ----
  Part {
    Must 'nobody of ours keeps the PC awake yet' (-not (Test-Path $awake) -and -not (Kept))
    $null = New-Item -ItemType Directory -Force (Split-Path $awake); [IO.File]::WriteAllText($awake, '')
    $ms = Until 15 { Kept }; Check 'after a click on the bar''s sign Windows is asked to stay awake' ($ms -ge 0) "after $ms ms"
    $ms = Chosen 'idle-lock-off' { -not (Test-Path $awake) }; $let = Until 15 { -not (Kept) }; Check 'and the menu offers Allow Sleep, which ends it' ($ms -ge 0 -and $let -ge 0) "chosen after $ms ms, and nobody of ours keeps the PC awake $let ms later"
    # On by the menu this time, and off by the bar's sign.
    $ms = Chosen 'idle-lock-on' { Test-Path $awake }; $on = Until 15 { Kept }; Remove-Item $awake -ErrorAction SilentlyContinue; $let = Until 15 { -not (Kept) }
    $again = Chosen 'idle-lock-on' { Test-Path $awake }; Check 'after another click the menu offers Stay Awake again' ($ms -ge 0 -and $on -ge 0 -and $let -ge 0 -and $again -ge 0) "on by the menu after $ms ms and $on ms, off by the sign after $let ms, on by the menu again after $again ms"
    Remove-Item $awake -ErrorAction SilentlyContinue
  }

  # ---- Silent notifications: a click on the bar's sign asks the shell alone, as here ----
  Part {
    function Silent { "$(Ipc notifications isDnd)".Trim() -eq 'on' }
    # How long until the menu has the row, by its own file. One that it doesn't offer is empty there.
    function Has([string]$Row) { Until 3 { "$(Still 'C:\t\home\.config\omarchy\extensions\omarchy-menu.jsonc')" -notmatch ('"trigger\.toggle\.' + $Row + '": \{\}') } }
    Must 'notifications are not silenced yet' (-not (Silent)) "$(Ipc notifications isDnd)"
    $null = Ipc notifications toggleDnd; Must 'the bar''s sign silences them' (Silent)
    $has = Has 'notifications-on'; $ms = Chosen 'notifications-on' { -not (Silent) }; Check 'after a click on the bar''s sign the menu offers Notifications On, which ends the silence' ($ms -ge 0) "there after $has ms, and chosen $ms ms later"
    $null = Has 'notifications-off'; $ms = Chosen 'notifications-off' { Silent }; if (Silent) { $null = Has 'notifications-on'; $null = Ipc notifications toggleDnd }; $let = -not (Silent)
    $null = Has 'notifications-off'; $again = Chosen 'notifications-off' { Silent }; Check 'and Silence Notifications while they come, by the menu or by the sign' ($ms -ge 0 -and $let -and $again -ge 0) "silent by the menu after $ms ms, not silent by the sign: $let, silent by the menu again after $again ms"
    if (Silent) { $null = Ipc notifications toggleDnd }
  }

  # ---- Dropbox ----
  Part {
    $r = Native 'C:\t\cmds\omarchy.exe' 'plugin enable omarchy.dropbox'; $ms = Until 10 { Panel }; Must 'its panel can be put in the bar' ($r.code -eq 0 -and $ms -ge 0) "exit $($r.code), $($r.said) $(Panel)"
    Shows 'it sees that Dropbox is there and does not run' 'Stopped'
    [IO.File]::WriteAllText("$info\info.json", (ConvertTo-Json @{ personal = @{ path = $root; host = 1; is_team = $false; subscription_type = 'Basic' } }))
    $told = Native 'C:\t\cmds\python3.exe' '/t/omarchy/shell/plugins/panels/dropbox/status.py 25' | ForEach-Object { $_.said }; $j = try { $told | ConvertFrom-Json } catch { }
    Check 'it finds the folder and what lies in it' ($j.authenticated -and $j.usedBytes -eq 1234 -and $j.files.Count -eq 1 -and $j.files[0].path -eq "$root\Work\plan.txt") $told
    $null = Native 'C:\t\cmds\omarchy-shell.exe' 'omarchy.dropbox login'; Shows 'and starts it' 'Running'
  }

  # ---- Windows' programs, light and dark ----
  Part {
    Is 'light with a light theme' 'light' { Native 'C:\t\cmds\omarchy-theme-set.exe' 'catppuccin-latte' }
    Is 'and dark again with a dark one' 'dark' { Native 'C:\t\cmds\omarchy-theme-set.exe' 'tokyo-night' }
    Is 'what the user had comes back at the end' 'light' { Native 'C:\t\cmds\winmakase-omarchy.exe' 'give-back' }

    # He had light, a light theme is on, and then he chooses dark himself. That is newer than anything of ours.
    $null = Native 'C:\t\cmds\omarchy-theme-set.exe' 'catppuccin-latte'; $was = Programs; His 0; $r = Native 'C:\t\cmds\winmakase-omarchy.exe' 'give-back'; $now = Programs
    Check 'what the user has chosen meanwhile stays' ($r.code -eq 0 -and $was -eq 'light' -and $now -eq 'dark') "programs were $was and are $now, exit $($r.code) $($r.said)"
    $now = (Get-ItemProperty $key).SystemUsesLightTheme; Check 'and the taskbar''s own setting was never touched' ($null -ne $taskbar -and $now -eq $taskbar) "$taskbar before, $now now"
  }

  # ---- The page where a network asks for a sign-in ----
  Part {
    Opened ''
    $null = [Win.Close]::PostMessageW([IntPtr]$page.Handle, 0x10, [IntPtr]::Zero, [IntPtr]::Zero); $ms = Until 15 { $p.HasExited }
    Check 'when its window is closed the command ends' ($ms -ge 0 -and $p.ExitCode -eq 0) "after $ms ms$(if ($p.HasExited) { ", exit $($p.ExitCode)" })"
    Gone 'and its browser with it'; $files = @(Get-ChildItem $kept -Recurse -Force -ErrorAction Ignore); Check 'and nothing of the page is kept' (-not (Test-Path $kept)) "$($files.Count) files left: $(@($files | Select-Object -First 5 | ForEach-Object { $_.FullName.Substring($kept.Length) }) -join ', ')"

    # Whoever ends the command without a word, as a stop does, means the page too.
    Opened ', and once more'; $p.Kill(); Gone 'when the command is ended its window goes too'
  }
  Left | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue } # or a page that stayed is in front of whoever comes next
  Check 'the shell is still running' (Shell-Alive); Check-Omarchy 'after'
} finally {
  if ($null -eq $apps) { Remove-ItemProperty $key AppsUseLightTheme -ErrorAction SilentlyContinue } else { His $apps }
  Get-Process zwlayout -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue; if ($german -ne [IntPtr]::Zero) { $null = [Lay]::UnloadKeyboardLayout($german) }
  Get-Process Dropbox -ErrorAction SilentlyContinue | Where-Object { [Desk]::PathOf($_.Id) -like "$client\*" } | Stop-Process -Force -ErrorAction SilentlyContinue; Remove-Item $info, "$env:LOCALAPPDATA\Dropbox", $root -Recurse -Force -ErrorAction SilentlyContinue
}
