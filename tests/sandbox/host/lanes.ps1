# What each lane can do, for run.ps1, which refuses a ticket that would wait for nothing, and for gate.ps1, which gives each lane what it can do.
# Why a scenario can't run in a lane, or nothing. $Text is the scenario.
function Not-On([string]$Place, [string]$Name, [string]$Text, [string]$Helpers) {
  $kind = Lane-Kind $Place
  # The word that lets Noren start on a desktop where somebody works, and move every window there. In a Windows Sandbox and on our own machine it starts without. No scenario gives it.
  if ("$Text`n$Helpers" -match '(?m)^[^#\n]*--desk\b') { return "$Name or a file it brings along says --desk, which lets Noren move the windows of whoever works there. No scenario says that: in the Sandbox and on our own machine Noren starts without it" }
  if ((Needs-Card $Text) -and $kind -ne 'desktop') { return "$Name needs a real graphics card, and a $kind draws without one: what it is about can't happen there" }
  if ($kind -notin (May-Run $Text)) { return "$Name does not say that it may run on a $($kind): its head would need ""# May run on: $kind""" }
  # Its window can only go and come back while it runs on where Windows has the wsb command, and lane1's Windows has none.
  if ($Place -ne 'lane2' -and ($Text -match '^#[^\n]*\blocks Windows\b' -or $Text -match 'Ask-Host|\[Sound\]|\[Meter\]')) { return "$Name needs lane2's Sandbox: it locks Windows, asks for another screen or needs a sound device" }
  if ($kind -ne 'machine' -and $Text -match "(?m)^[^#\n]*\bHand '") { return "$Name locks Windows and signs in again at the machine's own keyboard, which only a Hyper-V machine has: -Place vm" }
  if ((Lane-Kind $Place) -ne 'machine' -and $Text -match '(?m)^[^#\n]*\bRestart-Windows\b') { return "$Name restarts Windows and goes on after it, which only the Hyper-V machine can: -Place vm" }
}
# A scenario that is about Noren in a run that has none. A set that is no kit's zip has only a stand-in for it, and on 25 December the port's runs were green on that one without a word.
function Lacks-Noren([string]$Text, [bool]$Has) { -not $Has -and $Text -match '(?m)^# Must have run:[^\n]*\bwinmakase-hypr\b' }
# Whether the ticket that stands as $Ask can go along in a turn of the same builder's: made from the same folder of tests, with the same programs in the same way, and neither of the two wants a
# Windows of its own. 274 of the 468 tickets of 25 December were for one scenario; each took a minute until its first check, and behind another scenario that is 7 s.
function Goes-Along([string]$Kind, [bool]$Alone, $Ask) { -not $Alone -and $Kind -and $Ask -and -not $Ask.alone -and "$($Ask.kind)" -eq $Kind -and @($Ask.names).Count -gt 0 }
# The lanes there are. A new one is written down here, and nowhere else.
function The-Lanes { 'vm', 'vm2', 'vm3', 'vm4', 'vm5', 'lane1', 'lane2' }
# What a lane is: a Windows Sandbox, our own virtual machine, or the desktop that somebody works at. A name that isn't known here is a desktop, as that is where the most can go wrong.
function Lane-Kind([string]$Place) { if ($Place -notin (The-Lanes)) { 'desktop' } elseif ($Place -like 'vm*') { 'machine' } else { 'sandbox' } }
# On which kinds a scenario may run, by its own head: "# May run on: sandbox, desktop". Without a word it is Sandbox and machine, and never a desktop.
function May-Run([string]$Text) { $m = [regex]::Match($Text, '(?m)^# May run on: ([\w, ]+?)\s*$'); if ($m.Success) { $m.Groups[1].Value -split '[, ]+' | Where-Object { $_ } } else { 'sandbox', 'machine' } }
# By its own head, "# Needs: a real graphics card": with one, Qt draws by a thread that waits for the monitor, and on 25 December that wait never ended after a monitor had been away. No Sandbox and no
# virtual machine of ours has a card, so none of them can show it.
function Needs-Card([string]$Text) { $Text -match '(?m)^# Needs: a real graphics card\b' }
# What a red of it means, in words for whoever reads one line only, by its own head: "# Red with -Loaded means: the bar is deaf after a cold start under load".
function Red-Means([string]$Text, [bool]$Loaded) { $m = @([regex]::Matches($Text, '(?m)^# Red( with -Loaded)? means: (\S.*)$') | Where-Object { $_.Groups[1].Success -eq $Loaded })[0]; if ($m) { $m.Groups[2].Value.Trim() } }
# What a scenario says in its head when nobody may have been in its Windows before it. All others take one as another scenario left it, and say what they leave.
function Wants-New([string]$Text) { $Text -match '(?m)^# Wants a new Windows: \S' }
# Why a line of the gate takes more than its two minutes, by its own head: "# Takes long: a real sign-in, twice". Without a reason the table names it as one that is too long.
function Takes-Long([string]$Text) { $m = [regex]::Match($Text, '(?m)^# Takes long: (\S.*)$'); if ($m.Success) { $m.Groups[1].Value.Trim() } }
# How often a scenario has to run for its green to mean something, by its own head, with the reason: "# Runs 3 times with -Loaded: 5 of 6 had the fault". Once if it doesn't say.
function Runs-Needed([string]$Text, [bool]$Loaded) {
  $m = @([regex]::Matches($Text, '(?m)^# Runs (\d+) times( with -Loaded)?: (\S.*)$') | Where-Object { $_.Groups[2].Success -eq $Loaded })[0]
  if ($m) { @{ times = [int]$m.Groups[1].Value; why = $m.Groups[3].Value.Trim() } } else { @{ times = 1; why = '' } }
}
# What makes a scenario of the gate worth less than its green says, for the table: it waits by the clock, where a slow PC gets another answer than a fast one, or it doesn't say which
# programs it is about ("# Must have run: quickshell, winmakase-hypr"), so that it could be green without them. "Pause 400 'why'" is a wait that is meant as one.
function Weak-Spots([string]$Text) {
  $n = @([regex]::Matches($Text, '(?m)^(?!\s*#).*$') | ForEach-Object { [regex]::Matches($_.Value, '(?<![\w-])(Start-Sleep|sleep)\s+[-\d(\[$]') } | ForEach-Object { $_ }).Count; if ($n) { "waits $n time$($n -gt 1 ? 's' : '') by the clock" }
  if ($Text -notmatch '(?m)^# Must have run: \S') { 'does not say which programs it must have run' }
}
