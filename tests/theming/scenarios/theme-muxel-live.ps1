# Red means: the open muxel window missed a desk colour, Settings changed or clearing lost the saved theme.
# Not in the gate, as the rig supplies a separate private build in an offline guest.
# Wants a new Windows: disposable settings, no network
# Takes long: verified file handoff and software drawing
# Must have run: winmakase-omarchy, omarchy
if (!(Test-Path C:\box\winmakase-test-machine.txt)) { throw 'NOT A RESULT: guest only' }
$nic = @([Net.NetworkInformation.NetworkInterface]::GetAllNetworkInterfaces() | Where-Object { $_.NetworkInterfaceType -notin 'Loopback','Tunnel' })
if ($nic.Count -ne 0 -or $env:XDG_STATE_HOME -ne '/t/home/.local/state' -or $env:WINMAKASE_MOUNT -ne 'C:/t') { throw 'NOT A RESULT: need the offline test desktop' }
foreach ($path in 'C:\t\cmds\winmakase-omarchy.exe','C:\t\noren\winmakase-hypr.exe','C:\t\noren\hyprctl.exe','C:\t\cmds\omarchy.exe') {
    Note "binary $(Split-Path $path -Leaf)" (Get-FileHash -LiteralPath $path).Hash
}
if ((Get-FileHash C:\t\cmds\omarchy.exe).Hash -ne (Get-FileHash C:\t\cmds\winmakase-omarchy.exe).Hash) {
    throw 'NOT A RESULT: wrong omarchy alias'
}

# The builder supplied the size and digest of the standalone 81 build separately.
$expectedBytes = 117911552
$expectedSha = 'c60f09ddc01be4d359ebabe314aae20704592b1d6784e2d1beee2c3a82e2f284'
$delivery = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'Temp\muxel-81'
$null = New-Item -ItemType Directory -Path $delivery -ErrorAction Stop
$exe = Join-Path $delivery 'muxel.exe'
[IO.File]::WriteAllText("$delivery\request.txt", 'muxel-81')
$elapsed = Until 600 {
    $script:copy = Get-Item -LiteralPath $exe -ErrorAction SilentlyContinue
    if ($copy -and $copy.Length -eq $expectedBytes) { return $true }
    Pause 500 'wait for the verified guest transfer'
    $false
}
if ($elapsed -lt 0 -or $copy.LinkType -or (Get-FileHash -LiteralPath $exe).Hash -ne $expectedSha) {
    throw 'NOT A RESULT: wrong guest file'
}
Note 'ordinary build 81 verified' "$expectedBytes $expectedSha"
$runtime = @{
    'MSVCP140.dll' = '7C26614E1D733892C2DEAC7E245CE115504B1D80592DD0A01B08E3E5A55F89CA'
    'VCRUNTIME140.dll' = 'D1F4225DF2CD877DBF130D5668A021DCE3F94118455FF5EC952061C30AFC9CE7'
}
foreach ($dll in $runtime.Keys) {
    $lib = "C:\t\qs\bin\$dll"
    if (!(Test-Path $lib) -or (Get-FileHash -LiteralPath $lib).Hash -ne $runtime[$dll]) {
        throw 'NOT A RESULT: paired shell runtime missing or wrong version'
    }
}

$root = 'C:\t\run\muxel-81'
$null = New-Item -ItemType Directory -Path $root -ErrorAction Stop
$null = New-Item -ItemType Directory -Path "$root\config","$root\data"
$env:MUXEL_USER_DATA_DIR = $root
[Environment]::SetEnvironmentVariable('MUXEL_CONTROL',$null,'Process')
$env:PATH = "$delivery;C:\t\qs\bin;$env:PATH"
if ((Get-Command muxel.exe -CommandType Application).Source -ne $exe) {
    throw 'NOT A RESULT: PATH does not select the ordinary guest copy'
}
$config = "$root\config\config.toml"
$paletteFile = 'C:\t\home\.local\state\winmakase\theme-apps\muxel.json'
$logFile = 'C:\t\home\.local\state\winmakase\logs\omarchy.log'
$choice = "$root\data\local-theme.json"
[IO.File]::WriteAllText("$root\data\workspaces.json",'{"workspaces":[],"current":null}')
$base = @'
accepted_terms_version = 1
theme = "Tokyo Moon"
browser_enabled = false
'@
function Refusals {
    if (!(Test-Path $logFile)) { return 0 }
    @([IO.File]::ReadAllLines($logFile) | Where-Object { $_ -match ' muxel colours skipped: ' }).Count
}
function Saved-Bytes { [Convert]::ToBase64String([IO.File]::ReadAllBytes($config)) }
function Read-Choice {
    $reply = & $exe --user-data-dir $root ctl theme | Out-String
    if ($LASTEXITCODE -ne 0) { throw 'ctl theme query failed' }
    $reply | ConvertFrom-Json
}
function Samples([string]$hex) {
    $w = Front
    if (!$w -or $w.Process -ne $window.Id -or $w.W -lt 240 -or $w.H -lt 200) { return 0 }
    $hits = 0
    for ($i=1; $i -lt 21; $i++) {
        for ($j=2; $j -lt 16; $j++) {
            $pixel = [Desk]::Pixel(($w.X + [int]($w.W*$i/21)),($w.Y + [int]($w.H*$j/16)))
            if (('{0:x2}{1:x2}{2:x2}' -f $pixel[0],$pixel[1],$pixel[2]) -eq $hex) { $hits++ }
        }
    }
    $hits
}
function See-Theme($name,$label) {
    $line = [IO.File]::ReadAllLines("C:\t\omarchy\themes\$name\colors.toml") | Where-Object { $_ -match '^background = ' }
    Must "set-up: $label palette" ($line -match '^background = "#([0-9a-fA-F]{6})"')
    $hex = $Matches[1]
    & C:\t\cmds\omarchy.exe theme set $name | Out-Null
    Must "$label command succeeded" ($LASTEXITCODE -eq 0)
    $paint = Until 30 { (Samples $hex) -ge 35 }
    $report = Read-Choice
    Check "$label following Winmakase" ($report.running -and $report.source -eq 'file' -and $report.name -ceq 'Winmakase' -and [IO.Path]::GetFullPath($report.following.path) -eq $paletteFile)
    Check "$label background" ($paint -ge 0 -and $report.background -eq "#$hex") "$hex after $paint ms"
    Check "$label Settings bytes" ((Saved-Bytes) -ceq $saved)
    Shot $label
}

# Refuse offline before granting Outside control. The normal hook must log once.
if ((Test-Path $paletteFile) -or (Test-Path $choice)) { throw 'NOT A RESULT: expected fresh state' }
[IO.File]::WriteAllText($config,$base)
$denied = Saved-Bytes
$refused = & $exe --user-data-dir $root ctl theme | Out-String
Must 'set-up: Outside control denied' ($LASTEXITCODE -eq 1 -and ($refused | ConvertFrom-Json).code -eq 'control_disabled')
$window = $null
try {
    $env:WINMAKASE_THEME_APPS = '0'
    & C:\t\cmds\winmakase-omarchy.exe build-menu | Out-Null
    & C:\t\cmds\omarchy.exe theme set gruvbox | Out-Null
    $count = Refusals
    $env:WINMAKASE_THEME_APPS = '1'
    & C:\t\cmds\winmakase-omarchy.exe build-menu | Out-Null
    Must 'refused step reported' ((Until 30 { (Refusals) -gt $count }) -ge 0)
    Check 'one refusal, no palette or local override' ((Refusals) -eq ($count+1) -and !(Test-Path $paletteFile) -and !(Test-Path $choice))
    Check 'refused Settings bytes' ((Saved-Bytes) -ceq $denied)

    [IO.File]::AppendAllText($config,[Environment]::NewLine+'control_enabled = true'+[Environment]::NewLine)
    $saved = Saved-Bytes
    $window = Start-Process -FilePath $exe -ArgumentList "--user-data-dir $root" -WorkingDirectory $delivery -PassThru
    $ready = Until 60 {
        $w = Front
        $w -and $w.Process -eq $window.Id -and $w.W -gt 240 -and (Test-Path "$root\data\control.json")
    }
    if ($ready -lt 0) { throw 'NOT A RESULT: muxel did not draw a foreground window with control available' }
    $initial = Read-Choice
    Must 'set-up: isolated host uses saved theme' ($initial.running -and $initial.source -eq 'settings' -and $initial.name -eq 'Tokyo Moon')
    Check 'startup Settings bytes' ((Saved-Bytes) -ceq $saved)
    See-Theme tokyo-night dark
    See-Theme catppuccin-latte light
    See-Theme tokyo-night dark-again
    & C:\t\cmds\winmakase-omarchy.exe give-back-mode | Out-Null
    Check 'ordinary stop leaves muxel themed' ((Read-Choice).source -eq 'file' -and (Test-Path $paletteFile))
    $env:WINMAKASE_THEME_APPS = '0'
    & C:\t\cmds\winmakase-omarchy.exe build-menu | Out-Null
    Must 'off clears both files' ((Until 30 { !(Test-Path $choice) -and !(Test-Path $paletteFile) }) -ge 0)
    $after = Read-Choice
    Check 'off restores saved theme' ($after.running -and $after.source -eq 'settings' -and $after.name -eq $initial.name -and $after.background -eq $initial.background)
    Check 'off restores visible window' ((Until 20 { (Samples ($initial.background.TrimStart('#'))) -ge 35 }) -ge 0)
    Check 'final Settings bytes' ((Saved-Bytes) -ceq $saved)
    Check 'no further refusals' ((Refusals) -eq ($count+1))
    Shot restored
} finally {
    & C:\t\cmds\winmakase-omarchy.exe give-back | Out-Null
    if ($window -and (Front).Process -eq $window.Id) { Chord 0x12,0x73 }
}
