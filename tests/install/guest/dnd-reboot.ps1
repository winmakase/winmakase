# The rig permits one restart per run. Exercise the same cut-off with each sign-in choice.
param([switch]$Autostart)
. C:\kit\rig\session-tools.ps1
. C:\t\install\session.ps1
. C:\t\install\restart.ps1
. C:\t\install\banners.ps1

function Boot-Time { (Get-CimInstance Win32_OperatingSystem).LastBootUpTime }
function Has-RunOnce { [bool](Get-ItemProperty $once -ErrorAction SilentlyContinue).WinmakaseBanners }
$mark = "$data\state\banners.json"
if ($Part -eq 1) {
  try {
    Lay-Out
    $null = [Quiet]::Set('Unrestricted')
    Must 'start with banners on' ([Quiet]::EndMoment() -eq 'Unrestricted')
    if ($Autostart) {
      $r = Say-To 'autostart on'
      Must 'autostart set' ($r.code -eq 0)
    }
    Must 'Windows has the requested sign-in setting' ([bool](At-SignIn) -eq $Autostart.IsPresent)
    Start-It 'before the cut-off'
    $ms = Until 60 { (Test-Path $mark) -and [Quiet]::Is() -eq 'AlarmsOnly' -and (Logged 'notification banners stay away') }
    Must 'the keeper took the switch from off' ($ms -ge 0) "$ms ms"
    Kill-Ours
    $taken = Get-Content $mark -Raw | ConvertFrom-Json
    Must 'the crash left the mark and RunOnce' ($taken.found -eq 'Microsoft.QuietHoursProfile.Unrestricted' -and $taken.ours -eq 'Microsoft.QuietHoursProfile.AlarmsOnly' -and (Has-RunOnce))
    Must 'Windows still reports AlarmsOnly after the crash' ([Quiet]::Is() -eq 'AlarmsOnly')
    Rename-Item C:\t-away t
    Rename-Item C:\git-away git
    Drive-T 'C:\t'
    $keep = @{ boot = (Boot-Time).ToString('o'); lines = @(Get-Content $log).Count; look = $look }
  } catch { Clean-Up; throw }
} else {
  try {
    $look = $Kept.look
    Must 'Windows really restarted' ((Boot-Time) -gt [datetime]::Parse($Kept.boot))
    if ($Autostart) {
      $ms = Until 120 { (Runs) -and (Since-Evening 'notification banners stay away|Do Not Disturb is on already') }
      Must 'the new session reached its banner decision' ($ms -ge 0) "$ms ms"
      Check 'banners came back before the new session hid them' ((Since-Evening 'Windows shows its notification banners again|notification banners stay away') -match 'Windows shows its notification banners again.*notification banners stay away')
      Check 'the new session took the switch again' ((Test-Path $mark) -and (Has-RunOnce) -and [Quiet]::Is() -eq 'AlarmsOnly')
      $r = Say-To 'stop'
      Check 'the new session stopped' ($r.code -eq 0) "exit $($r.code)"
    } else {
      $ms = Until 120 { !(Test-Path $mark) -and !(Has-RunOnce) -and (Since-Evening 'Windows shows its notification banners again') }
      Check 'RunOnce restored banners without starting the shell' ($ms -ge 0 -and !(Runs)) "$ms ms"
    }
    Check 'Windows shows banners and nothing remains to restore' ([Quiet]::Is() -eq 'Unrestricted' -and !(Test-Path $mark) -and !(Has-RunOnce))
  } finally {
    if ($Autostart) { $null = Say-To 'autostart off' }
    Clean-Up
  }
}
