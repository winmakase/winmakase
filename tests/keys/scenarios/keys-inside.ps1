# The keys inside Omarchy's menu, launcher, pickers, panels and notifications: arrows, Page Up and Down, j and k, Tab, Return, Escape, Delete, and typing to filter.
# What each does is read from Omarchy's own QML, which runs unmodified, so a red check is the port's or the keyboard's. Judged by what comes of the key: the menu that opens, the letter that arrives, the theme that is set.
# Red means: a key that a person presses inside a menu, a picker, a panel or among the notifications does not do what it does on Omarchy.
# Must have run: quickshell, winmakase-hypr
# Return, Delete and Escape in the clipboard history are cmds-clipboard's.
# Not in the gate, as nobody has said yet that it should be
. C:\t\hypr\tools.ps1; . C:\kit\rig\ledger.ps1; . C:\t\port\Signals.ps1
Check-Omarchy 'before'
Open-Ledger; $env:WINMAKASE_OMARCHY_DRY_RUN = $null # here what is chosen has to start, and not only be written down
Plain-Wallpaper; Limit 'the shell answers' (Start-Shell) 30000
Check 'the ledger sees into the shell' (@((See).bar).Count -ge 10)
$super = 0x5B; $ctrl = 0xA2; $alt = 0xA4; $dots = [string][char]0x2026
# The texts of the menu, picker or panel that is open. An eye that sees nothing at all is not a menu that is closed.
function Open-Now { $s = See; if ($s.blind) { return [pscustomobject]@{ t = 'the ledger is blind'; x = 0; y = 0; w = 0; h = 0 } }; @($s.windows | Where-Object { $_.window -match 'OverlayWindow|KeyboardPanel' } | ForEach-Object { $_.texts } | Where-Object { $_ }) }
function Shown { @(Open-Now | ForEach-Object { $_.t }) }
function Say-Shown { $s = @(Shown); if ($s.Count) { "shows $(($s | Select-Object -First 8) -join ', ')" } else { 'nothing is open' } }
function Title([string]$Menu) { (Shown) -contains "$Menu$dots" }
# Opens one with the chord a person has for it, from a window that is in front. What comes after it is left out when it doesn't open.
function Opens([string]$What, [int[]]$Chord, [scriptblock]$Is) {
  Close-All; if ((Foreground) -ne 'one') { Hypr-Do 'hl.dsp.focus({ window = "title:^one$" })'; $null = Until 3 { (Foreground) -eq 'one' } }
  Chord $Chord; $opened = Until 10 { (Shell-Has-Keys) -and (& $Is) }; $script:up = $opened -ge 0; Check "$What opens and has the keyboard" $script:up "after $opened ms: $(Say-Shown)"
}
# Presses keys and looks for what has to come of them. It must not have been so before, or the key would have proved nothing.
function Does([string]$What, [string]$Press, [scriptblock]$Is) {
  $already = [bool](& $Is); Keys $Press; $took = if ($already) { -1 } else { Until 6 $Is }; Shot "inside-$($What -replace '\W+', '-')".ToLower()
  Check $What ($took -ge 0) "$(if ($already) { 'it was so before the key' } elseif ($took -ge 0) { "after $took ms" } else { 'not within 6 s' }): $(Say-Shown), in front '$(Foreground)'"
}
$away = { -not @(Shown).Count -and (Foreground) -eq 'one' } # closed, and the window from before has the keyboard again
Close-Demos; Open-Demo 'one' 'SteelBlue' | Out-Null; $null = Until 5 { (Foreground) -eq 'one' }; $one = [long][Desk]::GetForegroundWindow(); [Desk]::SetCursorPos(5, (Height) - 5) | Out-Null

# ---- The menu and the launcher ----
$menu = [int[]]@($super, 0x20); $root = { (Title 'Go') -and (Shown) -contains 'Learn' }
Opens 'The menu' $menu $root
if ($up) { Does 'menu: Down and Return open the second entry' '{DOWN}{ENTER}' { Title 'Appearance' }; Does 'menu: Left goes back' '{LEFT}' $root; Does 'menu: Escape closes it' '{ESC}' $away }
Opens 'The menu, again' $menu $root
if ($up) { Does 'menu: Up goes round to the last entry, and Right opens it' '{UP}{RIGHT}' { Title 'System' }; Does 'menu: Backspace goes back' '{BACKSPACE}' $root }
Opens 'The menu, a third time' $menu $root
if ($up) { Does 'menu: Page Down goes on by six' '{PGDN}{DOWN}{ENTER}' { Title 'Learn' } }
Opens 'The menu, a fourth time' $menu $root
if ($up) { Does 'menu: Page Up goes back by six' '{UP}{PGUP}{ENTER}' { Title 'Trigger' } }
Opens 'The menu, to type in' $menu $root
if ($up) {
  Does 'menu: typing leaves what fits' 'learn' { $s = @(Shown); $s -contains 'Learn' -and $s -notcontains 'Appearance' }
  Does 'menu: Escape clears what was typed and stays' '{ESC}' { (Shown) -contains 'Appearance' }
  Does 'launcher: typing finds a program' 'character map' { $s = @(Shown); $s -contains 'Character Map' -and $s -notcontains 'Appearance' }
  Does 'launcher: Return starts it' '{ENTER}' { [bool](Get-Process charmap -ErrorAction SilentlyContinue) }
  Get-Process charmap -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
}

# ---- The grid of programs. The one that is chosen looks different, so the place of its name is looked at. ----
function Tile($Name) { Look ([int]$Name.x - 6) ([int]$Name.y - 6) ([int]$Name.w + 12) ([int]$Name.h + 12) }
Opens 'The apps' ([int[]]@($super, $alt, 0x20)) { (Shown) -contains 'Calculator' -and (Shown) -contains 'Character Map' }
if ($up) {
  $names = @(Open-Now | Where-Object { $_.t -ne "Search apps$dots" -and $_.t.Length -gt 2 }); $first = $names[0]; $next = @($names | Where-Object { [math]::Abs($_.y - $first.y) -lt 12 -and $_.x -gt $first.x } | Sort-Object x)[0]; $below = @($names | Where-Object { $_.y -gt $first.y + 30 } | Sort-Object y, x)[0]
  $chosen = At-Rest { Tile $first }; $plainNext = At-Rest { Tile $next }; $plainBelow = At-Rest { Tile $below }
  Does 'apps: Right goes to the next' '{RIGHT}' { (Tile $first) -ne $chosen -and (Tile $next) -ne $plainNext }
  Does 'apps: Left goes back' '{LEFT}' { (Tile $first) -eq $chosen -and (Tile $next) -eq $plainNext }
  Does 'apps: Down goes to the one below' '{DOWN}' { (Tile $first) -ne $chosen -and (Tile $below) -ne $plainBelow }
  Does 'apps: Up goes back' '{UP}' { (Tile $first) -eq $chosen -and (Tile $below) -eq $plainBelow }
  Does 'apps: typing leaves what fits' 'character' { $s = @(Shown); $s -contains 'Character Map' -and $s -notcontains 'Calculator' }
  Does 'apps: Return starts it' '{ENTER}' { [bool](Get-Process charmap -ErrorAction SilentlyContinue) }
  Get-Process charmap -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
}
Opens 'The apps, again' ([int[]]@($super, $alt, 0x20)) { (Shown) -contains 'Calculator' }
if ($up) {
  Keys 'character'; $null = Until 5 { (Shown) -notcontains 'Calculator' }
  Does 'apps: Escape clears what was typed and stays' '{ESC}' { (Shown) -contains 'Calculator' }; Does 'apps: Escape closes them' '{ESC}' $away
}

# ---- Emojis: what is chosen arrives in the text box ----
$emojis = [int[]]@($super, $ctrl, 0x45); $grid = { @(Shown).Count -gt 20 }; $pizza = [char]::ConvertFromUtf32(0x1F355)
function Faces { @((See).windows | Where-Object { (Texts $_) -contains "Search emojis$dots" } | ForEach-Object { $_.texts } | Where-Object { $_.t -ne "Search emojis$dots" }) } # a program that was just started has a card of its own up
Opens 'The emojis' $emojis $grid
if ($up) {
  $faces = @(Faces); $second = $faces[1].t; $under = @($faces | Where-Object { [math]::Abs($_.x - $faces[0].x) -lt 6 -and $_.y -gt $faces[0].y + 6 } | Sort-Object y)[0].t
  Does 'emojis: Right and Return put the second one into the text box' '{RIGHT}{ENTER}' { (Foreground) -eq 'one' -and (Typed-In $one).EndsWith($second, [StringComparison]::Ordinal) }
}
Opens 'The emojis, again' $emojis $grid
if ($up) { Does 'emojis: Down and Return put the one below into it' '{DOWN}{ENTER}' { (Foreground) -eq 'one' -and (Typed-In $one).EndsWith($under, [StringComparison]::Ordinal) } }
Opens 'The emojis, to type in' $emojis $grid
if ($up) {
  Does 'emojis: typing leaves what fits' 'pizza' { $s = @(Shown); $s -contains $pizza -and $s -notcontains $second }
  Does 'emojis: Escape clears what was typed and stays' '{ESC}' { (Shown) -contains $second }; Does 'emojis: Escape closes them' '{ESC}' $away
}

# ---- The clipboard history: typing in it ----
$kept = 'C:\t\home\.local\state\omarchy\clipboard-history.json'
foreach ($text in 'ripe pears', 'winter apples') { foreach ($try in 1..8) { [Windows.Forms.Clipboard]::SetText($text); if ((Until 2.5 { (Still $kept) -match $text }) -ge 0) { break } } }
Opens 'The clipboard history' ([int[]]@($super, $ctrl, 0x56)) { (Shown) -contains 'winter apples' -and (Shown) -contains 'ripe pears' }
if ($up) {
  Does 'clipboard: typing leaves what fits' 'apples' { $s = @(Shown); $s -contains 'winter apples' -and $s -notcontains 'ripe pears' }
  Does 'clipboard: Escape clears what was typed and stays' '{ESC}' { (Shown) -contains 'ripe pears' }; Does 'clipboard: Escape closes it' '{ESC}' $away
}

# ---- A panel: the one for the display, whose rows change nothing until Return ----
Opens 'The display panel' ([int[]]@($super, $ctrl, 0x44)) { (Shown) -contains 'SCALE' }
if ($up) {
  Keys '{DOWN}{DOWN}'; $lower = At-Rest { Look-Below }
  Does 'panel: Up goes to another row' '{UP}' { (Look-Below) -ne $lower }; $upper = At-Rest { Look-Below }
  Does 'panel: j goes down as Down does' 'j' { $upper -ne $lower -and (Look-Below) -eq $lower }
  Does 'panel: k goes up as Up does' 'k' { $upper -ne $lower -and (Look-Below) -eq $upper }
  Does 'panel: Down goes down' '{DOWN}' { $upper -ne $lower -and (Look-Below) -eq $lower }
  Does 'panel: Tab goes to the panel beside it' '{TAB}' { @(Shown).Count -and (Shown) -notcontains 'SCALE' }
  Does 'panel: Shift+Tab comes back' '+{TAB}' { (Shown) -contains 'SCALE' }
  Does 'panel: Escape closes it' '{ESC}' $away
}

# ---- Notifications by keyboard ----
function Cards { @((See).windows | ForEach-Object { $_.texts } | Where-Object { $_ -and $_.t -match '^(Alpha|Beta|Gamma)$' } | Sort-Object y) }
function Say-Cards { "cards: $((Cards | ForEach-Object { $_.t }) -join ', ')" }
$null = Ipc notifications dismissAll; foreach ($c in 'Alpha', 'Beta', 'Gamma') { & C:\t\cmds\omarchy-notification-send.exe --sticky $c 'a test' 2>&1 | Out-Null; $null = Until 8 { (Cards | ForEach-Object { $_.t }) -contains $c } }
if ((Foreground) -ne 'one') { Hypr-Do 'hl.dsp.focus({ window = "title:^one$" })'; $null = Until 3 { (Foreground) -eq 'one' } }
Chord ([int[]]@($super, $ctrl, 0xBC)); $opened = Until 6 { Shell-Has-Keys }; Check 'The notifications take the keyboard' ($opened -ge 0 -and @(Cards).Count -eq 3) "after $opened ms, $(Say-Cards)"
Does 'notifications: Down and Delete take the middle one away' '{DOWN}{DELETE}' { $c = @(Cards | ForEach-Object { $_.t }); $c.Count -eq 2 -and $c -notcontains 'Beta' }; Say-Cards
$upperCard = @(Cards)[0].t; Does 'notifications: k and Delete take the upper one away' 'k{DELETE}' { $c = @(Cards | ForEach-Object { $_.t }); $c.Count -eq 1 -and $c -notcontains $upperCard }; Say-Cards
Does 'notifications: Escape gives the keyboard back and leaves the card' '{ESC}' { (Foreground) -eq 'one' -and @(Cards).Count -eq 1 }; $null = Ipc notifications dismissAll

# ---- The themes, last, as Return sets one ----
$themes = [int[]]@($super, $ctrl, 0x54); $had = 'Tokyo Night'; $known = @(& C:\git\usr\bin\bash.exe /t/omarchy/bin/omarchy-theme-list | ForEach-Object { $_.Trim() })
function Theme { @(Shown | Where-Object { $_ -in $known })[0] }
Opens 'The themes' $themes { (Theme) -eq $had }
if ($up) {
  Does 'themes: Right goes to the next' '{RIGHT}' { (Theme) -and (Theme) -ne $had }; $beside = Theme
  Does 'themes: Left goes back' '{LEFT}' { (Theme) -eq $had }
  Does 'themes: Tab goes on as Right does' '{TAB}' { $beside -ne $had -and (Theme) -eq $beside }
  Does 'themes: Shift+Tab goes back as Left does' '+{TAB}' { (Theme) -eq $had }
  Does 'themes: typing leaves what fits' 'gruvbox' { (Theme) -eq 'Gruvbox' }
  Does 'themes: Escape clears what was typed and stays' '{ESC}{RIGHT}' { (Theme) -and (Theme) -notin 'Gruvbox', $had }
  Does 'themes: Escape closes them and sets none' '{ESC}' { (& $away) -and (Still "$state0\theme.name").Trim() -eq 'tokyo-night' }
}
Opens 'The themes, again' $themes { (Theme) -eq $had }
if ($up) { Keys 'gruvbox'; $null = Until 5 { (Theme) -eq 'Gruvbox' }; Does 'themes: Return sets the one that is shown' '{ENTER}' { (Still "$state0\theme.name").Trim() -eq 'gruvbox' } }

Close-All; Close-Demos; $null = Until 3 { -not @([Desk]::Held()).Count }; Check 'no key stays down' (-not @([Desk]::Held()).Count) "held: $([Desk]::Held() -join ' ')"
Check-Omarchy 'after'
