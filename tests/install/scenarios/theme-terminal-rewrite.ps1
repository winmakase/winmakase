# Red means: Windows Terminal stops following the desk's theme once it has written its settings file anew itself.
# It does that at its first start, when it finds a new shell to list, and at every Save in its own settings. Found by stills-16-1231-220104.
# Must have run: winmakase-session, winmakase-hypr
# Wants a new Windows: its Terminal has never been opened
# Takes long: it lays the kit out and opens the Terminal twice
# May run on: machine
if (-not (Test-Path C:\box\winmakase-test-machine.txt)) { throw 'NOT A RESULT: guest only' }
$nic = @([Net.NetworkInformation.NetworkInterface]::GetAllNetworkInterfaces() | Where-Object { $_.NetworkInterfaceType -notin 'Loopback', 'Tunnel' })
Must 'set-up: offline' ($nic.Count -eq 0) "$($nic.Count) network cards"
$pkg = Get-AppxPackage Microsoft.WindowsTerminal
Must 'set-up: Windows Terminal is there' ([bool]$pkg -and [bool](Get-Command wt.exe -ErrorAction Ignore)) "$($pkg.Version)"
. C:\kit\rig\session-tools.ps1
. C:\t\install\session.ps1
$settings = "$env:LOCALAPPDATA\Packages\$($pkg.PackageFamilyName)\LocalState\settings.json"; $from = 'C:\t'
function Run-It([string]$Line) { [Desk]::Request($hyprPipe, "dispatch hl.dsp.exec_cmd('$Line')") | Out-Null }
function In-Settings([string]$Text) { try { [IO.File]::ReadAllText($settings).ToLower().Contains($Text) } catch { $false } }
# The files hold nothing but what this test and the Terminal wrote.
function Keep([string]$As) { Copy-Item $settings "$Out\settings-$As.json"; $r = "$data\home\.local\state\winmakase\theme-apps\terminal.json"; if (Test-Path $r) { Copy-Item $r "$Out\record-$As.json" } }
function Open-Terminal { Start-Process wt.exe -ArgumentList 'nt cmd.exe /d /k title rig'; $ms = Until 30 { @([Desk]::Visible() | Where-Object { $_.Class -eq 'CASCADIA_HOSTING_WINDOW_CLASS' }).Count -gt 0 }; Must 'set-up: the Terminal is open' ($ms -ge 0) "$ms ms" }
# Only the ones this test has opened: nobody else is in this Windows.
function Close-Terminal { Stop-Process -Name WindowsTerminal, OpenConsole -Force -ErrorAction SilentlyContinue; $null = Until 10 { -not (Get-Process WindowsTerminal -ErrorAction SilentlyContinue) } }
function Follows([string]$Name, [string]$When) {
  $ground = ([regex]::Match([IO.File]::ReadAllText("$app\omarchy\themes\$Name\colors.toml"), '(?m)^background\s*=\s*"(#\w{6})"')).Groups[1].Value.ToLower(); Must "set-up: $Name has a colour for the ground" ([bool]$ground) $ground
  Run-It "omarchy-theme-set $Name"; $ms = Until 30 { try { [IO.File]::ReadAllText("$data\home\.local\state\omarchy\current\theme.name").Trim() -eq $Name } catch { } }; Must "set-up: $Name is the desk's theme" ($ms -ge 0) "$ms ms"
  $ms = Until 15 { In-Settings $ground }; Check "the Terminal follows the desk to $Name, $When" ($ms -ge 0) "$ms ms, $ground"; Keep "$Name"
}
try {
  Lay-Out; $env:LOCALAPPDATA = $Local
  # As somebody has it who opened the Terminal long ago: the file is the Terminal's own.
  Open-Terminal; $ms = Until 20 { Test-Path $settings }; Must 'set-up: the Terminal wrote its own file' ($ms -ge 0) "$ms ms"; Start-Sleep 2; Close-Terminal; Keep 'its-own'
  $r = Say-To 'start'; Must 'the session runs' ($r.code -eq 0 -and (Phase) -eq 'running') "exit $($r.code) after $($r.seconds) s, $(Phase)"; Close-Message
  Open-Terminal; Keep 'open'; Follows 'everforest' 'with a file it had before us'
  # A shell that it does not list any more is one it has to write down again, as a new one would be. It does so when it opens next, with our colours in the file.
  Close-Terminal; $t = [IO.File]::ReadAllText($settings); $at = Get-Item $settings; $was = $at.LastWriteTimeUtc
  $cut = [regex]::Replace($t, '(?s)\{[^{}]*"guid"\s*:\s*"\{0caa0dad-35be-5f56-a8ff-afceeeaa6101\}"[^{}]*\}\s*,?', ''); $cut = [regex]::Replace($cut, '(?s),(\s*\])', '$1')
  Must 'set-up: the Command Prompt is out of its list' ($cut.Length -lt $t.Length -and $cut.Contains('"Winmakase"')) "$($t.Length) letters, then $($cut.Length)"; [IO.File]::WriteAllText($settings, $cut, (New-Object Text.UTF8Encoding $false)); $was = (Get-Item $settings).LastWriteTimeUtc; $state = "$(Split-Path $settings)\state.json"; if (Test-Path $state) { Remove-Item $state }
  Keep 'cut'; Open-Terminal; $ms = Until 15 { (Get-Item $settings).LastWriteTimeUtc -ne $was }; Must 'set-up: the Terminal has written its file anew' ($ms -ge 0) "$ms ms"; Start-Sleep 2; Keep 'anew'
  Follows 'gruvbox' 'after the Terminal wrote its file anew'
  Follows 'nord' 'and the time after'
} finally { Close-Terminal; Clean-Up }
