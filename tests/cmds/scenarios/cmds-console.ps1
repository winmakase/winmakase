# The console that drops down (Super and the key below Escape) opens with the user's terminal, or with the agent, as on Omarchy, where config.toml says so.
# Red means: the agent comes and no terminal, though nobody asked for it (every kit before sixteen), or with console = "agent" none comes, or the agent's own key opens a terminal.
# Runs once: nothing in it is a matter of time.
# Must have run: winmakase-hypr, omarchy-launch-terminal
. C:\t\hypr\tools.ps1
$console = 'special:qconsole'; $work = 'C:\work'; $null = New-Item -ItemType Directory -Force $work, C:\t\home\.config\omarchy\defaults
if (-not (Get-Command wt.exe -ErrorAction SilentlyContinue)) { throw 'NOT A RESULT: there is no Windows Terminal here' }
# The agent, as far as anybody can tell: a prompt under its name.
Copy-Item "$env:SystemRoot\System32\cmd.exe" "$work\claude.exe"; $env:PATH = "$work;$env:PATH"; $user = [Environment]::GetEnvironmentVariable('Path', 'User'); [Environment]::SetEnvironmentVariable('Path', "$work;$user", 'User')
[IO.File]::WriteAllText('C:\t\home\.config\omarchy\defaults\agent', "claude$([char]10)"); if (-not (Test-Path C:\t\home\.config\hypr\hyprland.lua)) { Copy-Item -Recurse -Force C:\t\omarchy\config\hypr C:\t\home\.config }
$env:WINMAKASE_HOME = 'C:\t\run\winmakase'; $null = New-Item -ItemType Directory -Force $env:WINMAKASE_HOME; $settings = "$env:WINMAKASE_HOME\config.toml"; [IO.File]::WriteAllText($settings, '')
function Clients { @(Hyprctl clients | ForEach-Object { $_ }) }
function On([string]$Where) { @(Clients | Where-Object { $_.workspace.name -eq $Where }) }
function Agents { @(Get-Process claude -ErrorAction SilentlyContinue).Count }
function Shown { "$(@(Hyprctl monitors | ForEach-Object { $_ })[0].specialWorkspace.name)" }
function Say { $all = @(Clients | ForEach-Object { "$($_.class) '$($_.title)' on $($_.workspace.name)" }); "$(if ($all) { $all -join '; ' } else { 'no window' }); shown: '$(Shown)'; agents: $(Agents)" }
function Press-Console([bool]$Up) { Chord @(0x5B, 0xC0); if ((Until 5 { ((Shown) -eq $console) -eq $Up }) -lt 0) { throw "NOT A RESULT: the console is not $(if ($Up) { 'shown' } else { 'hidden' }) 5 s after its key: $(Say)" } }
function Close-All { if ((Shown) -eq $console) { Press-Console $false }; foreach ($c in Clients) { Hypr-Do ('hl.dsp.window.close({ window = "address:' + $c.address + '" })') }; Must 'set-up: every window is closed' ((Until 15 { @(Clients).Count -eq 0 -and (Agents) -eq 0 }) -ge 0) (Say) }
$rest = 'an agent that is going to start has started'
Plain-Wallpaper; Start-Hypr | Out-Host

Press-Console $true; $ms = Until 30 { @(On $console).Count -eq 1 }; Pause 1500 $rest; Shot 'terminal'; $one = @(On $console)[0]
Check 'nobody has said anything: the console opens with the terminal, and no agent' ($ms -ge 0 -and $one.class -eq 'WindowsTerminal' -and (Agents) -eq 0 -and @(Clients).Count -eq 1) "$ms ms; $(Say)"; Close-All
Chord @(0x5B, 0xA0, 0xA2, 0x41); $ms = Until 30 { (Agents) -eq 1 -and @(Clients).Count -eq 1 }; Check 'the agent''s own key starts the agent' ($ms -ge 0 -and @(On $console).Count -eq 0) "$ms ms; $(Say)"; Close-All
[IO.File]::WriteAllText($settings, "[keys]`nconsole = `"agent`"`n"); Pause 5000 'the page for users says that it counts a few seconds after the file is saved, and nothing of ours says when'
Press-Console $true; $ms = Until 30 { (Agents) -eq 1 -and @(On $console).Count -eq 1 }; Pause 1000 $rest; Check 'console = "agent": it opens with the agent, as on Omarchy' ($ms -ge 0 -and @(Clients).Count -eq 1) "$ms ms; $(Say)"
Check 'the config has no errors' (-not "$((Hyprctl configerrors) -join '')") "$((Hyprctl configerrors) -join '; ')"; Close-All
