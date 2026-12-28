# What each of Omarchy's keys has to have done. ledger-keys.ps1 -Right asks this after every key, and only what is right counts as "works".
# Where a window is, whether it shows and which one is in front is Windows' own answer. The stand-in is asked only for what Windows cannot know: the number of a
# workspace, the name of a special one, whether a window floats or is pinned. What a key should do is Omarchy's own description of it, and its binding.
# Omarchy gives each monitor ten workspaces of its own and remembers which. The numbers here are those of the first ten, so what another scenario's pretend monitors left is forgotten before the start.
Remove-Item C:\t\home\.local\state\omarchy\monitors\* -Force -ErrorAction SilentlyContinue
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Glass { [DllImport("user32")] static extern bool GetLayeredWindowAttributes(IntPtr h, out uint key, out byte alpha, out uint how);
  // How solid Windows draws a window, 0 to 255. 255 for one that nobody has made see-through.
  public static int Of(long h) { uint k, how; byte a; return GetLayeredWindowAttributes(new IntPtr(h), out k, out a, out how) && (how & 2) != 0 ? a : 255; } }
'@
# Hidden: cloaked, minimised, or beneath the sheet that Noren lays over what is on another workspace.
function World {
  $all = [Desk]::Visible(); $under = $false; $win = @{}
  foreach ($w in $all) {
    if ($w.Class -eq 'noren-backdrop') { $under = $true }
    if ($w.Title -in 'one', 'two', 'three' -and -not $win[$w.Title]) { $win[$w.Title] = @{ X = $w.X; Y = $w.Y; W = $w.W; H = $w.H; Shows = -not $under -and $w.X -gt -30000 -and -not [Hyp]::Cloaked($w.Handle); Glass = [Glass]::Of($w.Handle) } }
  }
  $c = @{}; foreach ($k in @(Hyprctl clients | ForEach-Object { $_ })) { if ($k) { $c[$k.title] = $k } }; $m = @(Hyprctl monitors | ForEach-Object { $_ })[0]
  @{ win = $win; client = $c; front = Foreground; ws = [int](Workspace); special = "$($m.specialWorkspace.name)"; strip = Strip }
}
function Near($A, $B, [int]$By = 12) { [math]::Abs($A - $B) -le $By }
function Say-World($Is) { "in front '$($Is.front)', workspace $($Is.ws)$(if ($Is.special) { " and $($Is.special)" }); $(('one', 'two', 'three' | Where-Object { $Is.win[$_] } | ForEach-Object { $w = $Is.win[$_]; "$_ $($w.W)x$($w.H) at $($w.X),$($w.Y)$(if (-not $w.Shows) { ' hidden' })" }) -join ', ')" }
# Omarchy's words for a key, without what we say behind them: "Set reminder (Windows' Clock)".
function Omarchys([string]$Says) { $Says -replace ' \((Windows'' \w+|not on Windows( yet)?)\)$' }
# Nothing when the key did what it should, a '?' when nobody has said here what that is, and else what is wrong.
function Amiss([string]$Says, $Was, $Is) {
  $Says = Omarchys $Says
  $f = $Was.front; $me = $Is.win[$f]; $my = $Was.win[$f]; $n = if ($Says -match 'workspace (\d+)$') { [int]$Matches[1] } else { 0 }
  $others = @('one', 'two', 'three' | Where-Object { $_ -ne $f -and $Is.win[$_] }); $seen = @('one', 'two', 'three' | Where-Object { $Is.win[$_] -and $Is.win[$_].Shows })
  if ($Says -eq 'Close window') { if ($me) { "'$f' is still there" }; return }
  if ($Says -match '^Switch to workspace') { if ($Is.ws -ne $n) { "workspace $($Is.ws) is shown" } elseif ($n -eq 1 -and $seen.Count -ne 3) { "of the three windows there, these show: $seen" } elseif ($n -ne 1 -and $seen) { "still to be seen: $seen" }; return }
  if ($Says -eq 'Toggle scratchpad') { if ($Is.special -ne 'special:scratchpad') { "shown is '$($Is.special)'" }; return }
  if ($Says -eq 'Toggle agent workspace') { if ($Is.special -ne 'special:agent') { "shown is '$($Is.special)'" }; return }
  if ($Says -eq 'Toggle Quake console') { if ($Is.special -ne 'special:qconsole') { "shown is '$($Is.special)'" }; return }
  if ($Says -match '^(Next|Former) workspace|^Scroll active workspace forward') { if ($Is.ws -ne 2) { "workspace $($Is.ws) is shown, not 2" }; return }
  if ($Says -match '^Previous workspace|^Scroll active workspace backward') { if ($Is.ws -ne 1) { "workspace $($Is.ws) is shown, not 1" }; return }
  if ($Says -match '^Focus on (left|right|above|below) window') { $to = @{ left = @('one'); right = @('two', 'three'); above = @('two'); below = @('three') }[$Matches[1]]; if ($Is.front -notin $to) { "'$($Is.front)' has the keyboard, and it should be $($to -join ' or ')" }; return }
  if ($Says -match '^Focus on (next|previous) window|^Reveal active window') { if ($Is.front -eq $f -or $Is.front -notin 'one', 'two', 'three') { "'$($Is.front)' has the keyboard" }; return }
  if (-not $me -or -not $my) { return "there is no window '$f' to judge by" }
  if ($Says -match '^Move window to workspace') { if ($Is.ws -ne $n) { "workspace $($Is.ws) is shown" } elseif (-not $me.Shows) { "'$f' did not come along" } elseif ($Is.front -ne $f) { "'$($Is.front)' has the keyboard" } elseif ($n -ne 1 -and $seen.Count -ne 1) { "also to be seen: $seen" }; return }
  if ($Says -match '^Move window silently') { if ($Is.ws -ne $Was.ws) { "workspace $($Is.ws) is shown, and it should have stayed at $($Was.ws)" } elseif ($me.Shows) { "'$f' is still to be seen" } elseif ("$($Is.client[$f].workspace.id)" -ne "$n") { "'$f' is on workspace $($Is.client[$f].workspace.id)" }; return }
  if ($Says -match '^Move window to (scratchpad|Quake)|^Minimize window') { if ($me.Shows) { "'$f' is still to be seen" } elseif ($Is.ws -ne $Was.ws) { "workspace $($Is.ws) is shown" }; return }
  if ($Says -eq 'Toggle window split') { if (-not (Near $Is.win.two.Y $Is.win.three.Y) -or (Near $Is.win.two.X $Is.win.three.X 100)) { 'the second and the third are not side by side' }; return }
  if ($Says -match '^Toggle window floating') { if (-not $Is.client[$f].floating) { "'$f' does not float" } elseif ($Is.win.two.H -lt $Was.win.two.H + 100) { 'the second window did not take the free place' }; return }
  if ($Says -eq 'Full screen') { if ($me.X -gt 0 -or $me.Y -gt 0 -or $me.X + $me.W -lt (Width) -or $me.Y + $me.H -lt (Height)) { "'$f' does not cover the screen" }; return }
  if ($Says -eq 'Full width') { if ($me.W -lt 0.95 * (Width)) { "'$f' is not as wide as the screen" } elseif ($me.Y -lt (Strip) - 12) { "'$f' lies over the bar" }; return }
  if ($Says -match '^Swap window') { $with = if ($f -eq 'one') { @('two', 'three') } elseif ($Says -match 'left') { @('one') } elseif ($f -eq 'three') { @('two') } else { @('three') }; if (-not @($with | Where-Object { (Near $me.X $Was.win[$_].X) -and (Near $me.Y $Was.win[$_].Y) })) { "'$f' is not where $($with -join ' or ') was" } elseif ($Is.front -ne $f) { "'$($Is.front)' has the keyboard" }; return }
  # Hyprland moves the line between two tiles. The third window lies at the right and at the bottom, so its left or its upper edge moves.
  if ($Says -match '^(Expand|Shrink) window (left|up|down)( a little| a lot)?$') {
    $by = @{ '' = 100; ' a little' = 25; ' a lot' = 300 }["$($Matches[3])"]; if ("$($Matches[1]) $($Matches[2])" -in 'Expand left', 'Shrink up') { $by = -$by }
    if ($Matches[2] -eq 'left') { if (-not (Near ($me.X - $my.X) $by) -or -not (Near ($me.X + $me.W) ($my.X + $my.W)) -or -not (Near $me.H $my.H)) { "the line moved by $($me.X - $my.X), and it should be $by" } }
    elseif (-not (Near ($me.Y - $my.Y) $by) -or -not (Near ($me.Y + $me.H) ($my.Y + $my.H)) -or -not (Near $me.W $my.W)) { "the line moved by $($me.Y - $my.Y), and it should be $by" }; return }
  if ($Says -eq 'Move window') { if ((Near $me.X $my.X) -and (Near $me.Y $my.Y)) { "'$f' is where it was" }; return }
  if ($Says -eq 'Resize window') { if ((Near $me.W $my.W) -and (Near $me.H $my.H)) { "'$f' is as large as it was" }; return }
  # Commands that act on one window, which is alone on its workspace.
  if ($Says -match '^Pop window out') { if (-not $Is.client[$f].floating) { "'$f' does not float" } elseif (-not $Is.client[$f].pinned) { "'$f' floats and is not pinned, so it stays behind when the workspace changes" }; return }
  if ($Says -eq 'Cycle workspace layout') { if ($Was.client[$f].floating) { return '?' }; if (-not $Is.client[$f].floating) { "'$f' does not float" }; return }
  if ($Says -eq 'Cycle workspace layout back') { if (-not $Was.client[$f].floating) { return '?' }; if ($Is.client[$f].floating) { "'$f' is no tile again" }; return } # from tiles it goes to columns, which one window alone cannot show: keys-faults has that
  if ($Says -match '^Toggle transparency') { if ($me.Glass -eq $my.Glass) { "Windows draws '$f' as solid as before, $($me.Glass) of 255" }; return }
  if ($Says -eq 'Toggle window gaps') { if ($me.X -ge $my.X - 4) { "'$f' is as far from the edge as before" }; return }
  if ($Says -match '^Toggle single-window square') { if ($me.W -gt $my.W - 100) { "'$f' is as wide as before" }; return }
  '?'
}
# The same for a key that asks the shell or starts a command, by what the ledger has written down: the texts that show, and what would have been started.
$needs = @{ Tmux = 'tmux'; 'Music TUI' = 'cliamp'; Obsidian = 'obsidian'; Signal = 'signal'; 'Herdr keybindings' = 'herdr' }
$heads = @{ 'Omarchy menu' = '^Go.$'; 'Capture menu' = '^Capture.$'; 'Toggle menu' = '^Toggle.$'; 'System menu' = '^System.$'; Share = '^Share.$'; Keybindings = '^Keybindings.$'; Apps = '^Search apps'; Emojis = '^Search emojis'; 'Clipboard manager' = '^Search clipboard'
  'Theme menu' = '^Tokyo Night$'; Audio = '^Audio$'; Bluetooth = '^Bluetooth$'; Display = 'Monitor$'; Network = '^(Disconnected|Network|Ethernet)'; Agents = 'agent'; Agent = 'agent'; 'Toggle weather' = 'forecast'; Calendar = '20\d\d$' }
$starts = @{ Terminal = 'app wt\.exe'; Browser = 'app .*msedge\.exe"?$'; 'Browser (private)' = '--inprivate'; 'File manager' = 'app explorer\.exe'; 'File manager (cwd)' = 'app explorer\.exe .'; Editor = 'app notepad\.exe'; Calculator = 'app calc\.exe'; Omawrite = 'app notepad\.exe'; Passwords = '1password'; Music = 'spotify'; Activity = 'taskmgr'
  Screenshot = 'ms-screenclip:'; Screenrecording = 'ms-screenclip:\?type=recording'; 'Screenrecording with no audio' = 'ms-screenclip:\?type=recording'; 'Color picker' = 'pick a color'; 'Extract text (OCR) from screenshot' = 'read text'; 'Show time' = 'Week \d'; 'Toggle locking on idle' = 'stay-awake'; 'Save window width' = 'Saved width'; 'Show battery remaining' = '\d ?%'
  'Terminal in a new tab' = 'new-tab'; 'Set reminder' = 'ms-clock:'; 'Show reminders' = 'ms-clock:'; 'Clear reminders' = 'ms-clock:'; 'Hardware menu' = 'ms-settings:'; 'Toggle laptop display' = 'ms-settings:display'; 'Monitor scaling up' = 'ms-settings:display'; 'Monitor scaling down' = 'ms-settings:display' }
# Keys whose page Omarchy has and we don't: a card says so. A page that opens after all is what the lists above ask for.
$absent = @{ Share = 'Nothing was shared'; 'Tiled full screen' = 'The window stays as it is'; Transcode = 'Nothing was converted'
  'Make webcam overlay smaller' = 'There is no webcam picture'; 'Make webcam overlay larger' = 'There is no webcam picture' }
function Amiss-Asked([string]$Says, [string]$Line, $Item, $Was, $Is) {
  $Says = Omarchys $Says; $shows = @($Item.shows); $why = "$($Item.why)"; $cards = @($shows | Where-Object { $_ -eq 'A card' }).Count
  if ($Says -eq 'Show battery remaining' -and -not @(Get-CimInstance Win32_Battery -ErrorAction SilentlyContinue).Count) { return '?' } # without a battery Omarchy's own card is empty too
  if ($needs[$Says] -and -not (Get-Command $needs[$Says] -CommandType Application -ErrorAction SilentlyContinue)) { return "it needs $($needs[$Says]), which is not on this PC" }
  if ($Line -match 'https://[^"''\s\\]+') { if (-not $why.Contains($Matches[0])) { "it does not open $($Matches[0])" }; return }
  if ($Says -match 'omarchy menu|menu$|^Share$|^Set reminder$' -and $Says -ne 'Omarchy menu' -and @($shows -match '^Go.$')) { return 'it opens the main menu' }
  if ($absent[$Says] -and "$why $shows" -match $absent[$Says]) { return "it only says '$($absent[$Says])'" }
  if ($heads[$Says]) { if (-not @($shows -match $heads[$Says])) { "nothing on the screen says $($heads[$Says])" }; return }
  if ($starts[$Says]) { if ($why -notmatch $starts[$Says]) { "nothing was started or said like $($starts[$Says])" }; return }
  if ($Says -match '^Dismiss, invoke|^Dismiss all') { if ($cards) { "$cards card(s) are still there" }; return }
  if ($Says -match '^Control notifications') { if (-not @($shows | Where-Object { $_ -eq [string][char]0x2715 })) { 'no card is marked' }; return }
  if ($Says -eq 'Dismiss last notification') { if ($cards -ne 1) { "$cards cards are there, and it should be one of two" }; return }
  if ($Says -eq 'Open notification history') { if ($cards -lt 2) { "$cards card(s) show" }; return }
  if ($Says -match '^Toggle silencing') { if ((Ipc notifications isDnd) -notmatch '\bon\b') { 'the shell does not say that it is silent' }; return }
  if ($Says -eq 'Toggle top bar') { if ($Is.strip -gt 0) { "the bar still has its $($Is.strip) pixels" }; return }
  if ($Says -eq 'Toggle full screen desktop') { if ($Is.strip -gt 0) { "the bar still has its $($Is.strip) pixels" }; return }
  if ($Says -eq 'Background switcher') { if (-not @($Item.windows -match 'OverlayWindow')) { 'no picker opens' }; return }
  if ($Line -match 'omarchy-hyprland-w(indow|orkspace)') { return Amiss $Says $Was $Is }
  '?'
}
