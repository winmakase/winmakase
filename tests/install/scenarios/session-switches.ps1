# Monitors that a KVM switch or a dock takes away and brings back: every one that is in use needs a bar, under whatever names Windows gives
# them, and one that is switched off in the config needs none.
# Red means: whoever comes back with their KVM switch, or plugs their laptop into its dock, has a monitor without a bar, or Winmakase doesn't start at all.
# Red until the monitors have one owner (the tiler's step 4), and by this check: "and hyprctl monitors all names it, as switched off". Any other red here is news.
# Must have run: winmakase-session, winmakase-hypr, quickshell
. C:\kit\rig\session-tools.ps1
. C:\t\install\session.ps1
. C:\t\install\monitors.ps1
$left = 'DEL40A3 Panel_0001 0 0 640 1066'; $middle = 'GSM7714 Panel_00002+ 640 0 640 1066'; $right = 'GSM5B09 Panel_03 1280 0 638 1066'; $kvm = '1 TXD0001 HDMI 0 0 1918 1066'
function Named-As([int]$First) { @("$($First + 1) $left", "$First $middle", "$($First + 2) $right") }
function Three-Bars([string]$When) { $ms = Until 30 { @(Bars).Count -eq 3 }; Check "a bar on each of the three $When" ($ms -ge 0) "$(@(Bars).Count) after $ms ms: $((Bars | ForEach-Object { "$($_.W) at $($_.X),$($_.Y)" }) -join ', ')" }
try {
  Lay-Out; Use-Screens (Named-As 1); Open-Mine; Start-It 'with three'; Prove-Screens 3; Three-Bars 'after the start'

  # Red here: a monitor that somebody switches off in the config while Winmakase runs keeps its bar.
  $one = @(Hyprctl monitors | ForEach-Object { $_ } | Where-Object { $_.x -eq 640 })[0].description
  # In the user's own file, as a user does it. "hyprctl eval" holds only until the config is read again, and in a new home the dock has that done once, a moment after the first start: a quick start was red by it on kit nine too (1226-013554, and the port's probe).
  $lua = "$data\home\.config\hypr\monitors.lua"; Check 'the user has a file for monitors' (Test-Path $lua) $lua; $own = [IO.File]::ReadAllText($lua)
  function Switch-It([string]$Off) { [IO.File]::WriteAllText($lua, $(if ($Off -eq 'true') { "$own`nhl.monitor({ output = ""desc:$one"", disabled = true })`n" } else { $own })); Until 10 { @(Hyprctl monitors | ForEach-Object { $_ } | Where-Object { $_.description -eq $one }).Count -eq [int]($Off -eq 'false') } }
  $ms = Switch-It 'true'; Check 'set-up: the window manager has the one in the middle switched off' ($one -and $ms -ge 0) "$one, after $ms ms"
  $ms = Until 10 { @(Bars).Count -eq 2 -and -not @(Bars | Where-Object { $_.X -ge 640 -and $_.X -lt 1280 }) }; Check 'a monitor that is switched off has no bar, and the other two keep theirs' ($ms -ge 0) "after $ms ms: $((Bars | ForEach-Object { "$($_.W) at $($_.X),$($_.Y)" }) -join ', ')"
  $ms = Switch-It 'false'; Check 'and it can be switched on again' ($ms -ge 0) "after $ms ms"; Three-Bars 'with that one on again'; End-It 'with three'

  # The switch is on the other computer. Its own screen is all there is, and the user's config says that it is none. A pretend one has no maker, so its description is its name.
  [IO.File]::AppendAllText($lua, "`nhl.monitor({ output = ""desc:HDMI"", disabled = true })`n"); Set-Monitors @($kvm)
  $r = Say-To 'start'; Check 'it starts though the only screen is switched off' ($r.code -eq 0) "exit $($r.code) after $($r.seconds) s: $($r.said -replace '\s+', ' ')"
  $off = try { (([Desk]::Request($hyprPipe, 'j/monitors all') | ConvertFrom-Json) | ForEach-Object { "$($_.description) disabled $($_.disabled)" }) -join ', ' } catch { "$_" }; Check 'and hyprctl monitors all names it, as switched off' ($off -match 'HDMI disabled True') $off
  # Red here: an update while the switch is on the other computer has every window on one workspace when the monitors come back, as on 25 December 2026. The package has no program in it, as nobody should unpack it.
  $down = 'C:\old\down'; New-Item -ItemType Directory -Force $down | Out-Null; [IO.File]::WriteAllText("$down\version.txt", "$kitVersion dddddddddddd$([char]10)"); [IO.File]::WriteAllText("$down\files.sha256", "$((Get-FileHash "$down\version.txt").Hash.ToLowerInvariant())  version.txt$([char]10)")
  Push-Location $down; C:\Windows\System32\tar.exe -a -cf small.zip version.txt files.sha256; $made = $LASTEXITCODE; Pop-Location; $s = Say-To 'setup --no-path'; Check 'set-up: a package is made, and this kit is set up' ($made -eq 0 -and $s.code -eq 0) "exit $made, $($s.code)"; $keeper = (Rec).keeper.id
  $r = Say-To "update ""$down\small.zip"""; $new = Test-Path "$([IO.Path]::GetDirectoryName($app))\winmakase-$kitVersion-ddddddd"
  Check 'an update waits for the screens: it says so, unpacks nothing, and the session goes on' ($r.code -ne 0 -and $r.said -match 'No screen is connected' -and -not $new -and (Rec).keeper.id -eq $keeper -and (Phase) -eq 'running') "exit $($r.code) after $($r.seconds) s, unpacked: $new, $(Phase): $(($r.said -replace '\s+', ' ').Trim())"
  Set-Monitors (Named-As 1); Three-Bars 'after the switch came back'
  # Windows may number them anew. By name none of them was there before.
  Set-Monitors @($kvm); Until 30 { @(Bars).Count -eq 0 } | Out-Null; Pause 3000 'he works at the other computer, for longer than Noren waits for a screen to be left alone'; Set-Monitors (Named-As 4); Three-Bars 'under new names'
  End-It 'under other names than at the start'
} finally { Remove-Item C:\screens\screens.txt -Force -ErrorAction SilentlyContinue; Clean-Up }
