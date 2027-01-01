# Red means: Terminal missed the desk colours, a profile override was lost or switching off failed.
# VM only. Require both the guest marker and an offline desktop before looking up Terminal.
# Must have run: omarchy
# Wants a new Windows: synthetic guest settings only, no account or network
# Takes long: Terminal starts and repaints open and new tabs for three palettes
if (!(Test-Path C:\box\winmakase-test-machine.txt)) { throw 'NOT A RESULT: guest only' }
$nic = @([Net.NetworkInformation.NetworkInterface]::GetAllNetworkInterfaces() | Where-Object { $_.NetworkInterfaceType -notin 'Loopback','Tunnel' })
Must 'set-up: offline' ($nic.Count -eq 0)
$pkg = Get-AppxPackage Microsoft.WindowsTerminal
Must 'set-up: Windows Terminal is registered' ($pkg -and (Get-Command wt.exe -ErrorAction Ignore)) "$($pkg.Version)"
$root = "$env:LOCALAPPDATA\Packages\$($pkg.PackageFamilyName)\LocalState"
$work = 'C:\t\run\terminal'
foreach ($path in 'C:\t\cmds\winmakase-omarchy.exe','C:\t\noren\winmakase-hypr.exe','C:\t\noren\hyprctl.exe') {
    if (Test-Path $path) { Note "binary $(Split-Path $path -Leaf)" (Get-FileHash -LiteralPath $path).Hash }
}
$settings = "$root\settings.json"
$null = New-Item -Type Directory -Force $work,$root
$fixture = @'
{
    // This URL, a decoy "colorScheme": "Campbell" and the comma must survive.
    "proofFutureKey": { "link": "https://example.invalid", "value": 9007199254740993 },
    "defaultProfile": "{1171a132-7af7-4ccf-b631-7be624b72069}",
    "profiles": { "list": [
        { "guid": "{1171a132-7af7-4ccf-b631-7be624b72069}", "name": "Follow", "commandline": "cmd.exe" },
        { "guid": "{7112ae67-ed9f-47b5-80bc-b0bc88d90e84}", "name": "Excluded", "colorScheme": "Campbell", "background": "#213445", "commandline": "cmd.exe" }
    ] },
    "schemes": [],
    "showTabsInTitlebar": true,
    "showTerminalTitleInTitlebar": true,
}
'@
$saved = if (Test-Path $settings) { ,([IO.File]::ReadAllBytes($settings)) }
try {
[IO.File]::WriteAllText($settings, $fixture)
# No prompt, paths, account names or typed content on screen. Same ANSI blocks in every tab.
$esc = [char]27
$blocks = (40..47 | ForEach-Object { "$esc[$($_)m       " }) -join ''
$bright = (100..107 | ForEach-Object { "$esc[$($_)m       " }) -join ''
$chart = @('@echo off','cls','echo.','echo      WINMAKASE   /   TERMINAL COLOURS','echo.') +
    (@("echo      $blocks$esc[0m") * 3) + (@("echo      $bright$esc[0m") * 3) + @("echo      $esc[48;2;37;191;%1m                  $esc[0m",'echo      8 normal     8 bright','pause >nul')
[IO.File]::WriteAllLines("$work\chart.cmd", [string[]]$chart, [Text.Encoding]::ASCII)
$marks = @{}
function New-ProofTab($Profile, $Label) {
    $marks[$Label] = 20 + $marks.Count * 19
    Start-Process wt.exe -ArgumentList "-w DeskProof nt -p $Profile --title $Label --suppressApplicationTitle cmd.exe /d /c $work\chart.cmd $($marks[$Label])"
    Wait-Tab $Label
}
function Wait-Tab($Label) {
    $ms = Until 20 {
        $script:tab = Front
        if ($tab.Class -ne 'CASCADIA_HOSTING_WINDOW_CLASS') { return $false }
        # A tab's title arrives before its first frame. Wait for this tab's unique true-colour bar.
        for ($dy = 200; $dy -lt 280; $dy += 8) {
            $p = [Desk]::Pixel(($tab.X + 158), ($tab.Y + $dy))
            if ($p[0] -eq 37 -and $p[1] -eq 191 -and $p[2] -eq $marks[$Label]) { $script:barY = $tab.Y + $dy; return $true }
        }
        $false
    }
    if ($ms -lt 0) { Shot "missing-$Label" }
    Must "set-up: $Label in front" ($ms -ge 0) "$ms ms"
}
function Read-Ground {
    $p = [Desk]::Pixel(($tab.X + [int]($tab.W / 2)), ($tab.Y + [int]($tab.H * 0.78)))
    '{0:x2}{1:x2}{2:x2}' -f $p[0],$p[1],$p[2]
}
function See-Tab($Name, $Want) {
    $elapsed = Until 8 { (Read-Ground) -eq $Want }
    Shot $Name
    Check "$Name background" ($elapsed -ge 0) "wanted $Want, saw $(Read-Ground), $elapsed ms"
    if ($Name -match '-(open|new|return)$') {
        $roles = 'background red green yellow blue magenta cyan foreground muted bright_red bright_green bright_yellow bright_blue bright_magenta bright_cyan bright_foreground'.Split(' ')
        $bad = for ($i = 0; $i -lt 16; $i++) {
            $p = [Desk]::Pixel(($tab.X + 92 + 63 * ($i % 8)), ($barY - $(if ($i -lt 8) { 91 } else { 34 })))
            $saw = '{0:x2}{1:x2}{2:x2}' -f $p[0],$p[1],$p[2]
            if ($goal[$roles[$i]] -ne $saw) { "$($roles[$i])=$saw" }
        }
        Check "$Name all 16 ANSI blocks match the source" (!$bad) "$bad"
    }
}
function Back-To($Index, $Label) {
    Start-Process wt.exe -ArgumentList "-w DeskProof focus-tab -t $Index"
    Wait-Tab $Label
}

$env:WINMAKASE_THEME_APPS='1'
New-ProofTab Follow Original
See-Tab before '0c0c0c'
# Terminal migrates its file on first launch. Test comments in a known fixture afterwards.
[IO.File]::WriteAllText($settings,$fixture)
& C:\t\cmds\winmakase-omarchy.exe build-menu | Out-Null
Check 'startup selected the default profile scheme' ([IO.File]::ReadAllText($settings).Contains('Winmakase'))
foreach ($name in 'tokyo-night','catppuccin-latte','gruvbox') {
    $goal = @{}
    foreach ($line in [IO.File]::ReadAllLines("C:\t\omarchy\themes\$name\colors.toml")) {
        if ($line -match '^(\w+) = "#(\w{6})"') { $goal[$Matches[1]] = $Matches[2] }
    }
    & C:\t\cmds\omarchy.exe theme set $name | Out-Null
    See-Tab "$name-open" $goal.background
    $seen = [IO.File]::ReadAllText($settings)
    Check "$name keeps comments and unknown numbers" ($seen.Contains('// This URL') -and $seen.Contains('9007199254740993'))
    $strip = Until 4 {
        $p = [Desk]::Pixel(($tab.X + $tab.W - 191), ($tab.Y + 22))
        ('{0:x2}{1:x2}{2:x2}' -f $p[0],$p[1],$p[2]) -eq $goal.background
    }
    Check "$name calm strip" ($strip -ge 0)
    New-ProofTab Follow "Fresh-$name"
    See-Tab "$name-new" $goal.background
    New-ProofTab Excluded "Plain-$name"
    See-Tab "$name-excluded" '213445'
    Back-To 0 Original
    See-Tab "$name-return" $goal.background
}
$last = [IO.File]::ReadAllText($settings)
& C:\t\cmds\winmakase-omarchy.exe give-back-mode | Out-Null
Check 'an ordinary stop leaves Terminal themed' ([IO.File]::ReadAllText($settings) -ceq $last -and $last.Contains('Winmakase'))
$env:WINMAKASE_THEME_APPS='0'
& C:\t\cmds\winmakase-omarchy.exe build-menu | Out-Null
Check 'off removes the scheme and theme' (![IO.File]::ReadAllText($settings).Contains('Winmakase'))
See-Tab restored '0c0c0c'
} finally {
    & C:\t\cmds\winmakase-omarchy.exe give-back | Out-Null
    if ($null -eq $saved) { [IO.File]::Delete($settings) } else { [IO.File]::WriteAllBytes($settings,$saved) }
}
