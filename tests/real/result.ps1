# For a script that looks at something only the desktop of a real PC can show, such as what a real graphics card does. Whoever looks after that PC starts it, never the gate:
#   tests/real/<name>.ps1 -Zip <the kit's zip> -Out <LAB>/out/real/<the first 16 of the zip's SHA-256>/<name>/<month, day>-<time>
# In LAB/box/gate.txt its line is "<owner>: <name> from lane1-desk". The gate takes every result.json below that folder, a red stays one for that zip, and without any it says NO RESULT.
# In its head such a script says "# Needs: a real graphics card" when it does. It works in Windows PowerShell and in PowerShell 7, needs no other file, and can be dot-sourced or copied.

# The card that draws the screen, or nothing. It sits on the PC's own bus and has a picture to draw. The screens of a virtual machine, a Sandbox and Remote Desktop don't.
function Real-Card { @(Get-CimInstance Win32_VideoController | Where-Object { $_.PNPDeviceID -match '^PCI\\VEN_' -and $_.CurrentHorizontalResolution } | ForEach-Object { "$($_.Name), driver $($_.DriverVersion), $($_.CurrentHorizontalResolution)x$($_.CurrentVerticalResolution) at $($_.CurrentRefreshRate) Hz" }) -join '; ' }

# The result, for the gate and for people. $Checks is a list of @{ name; pass; value }. $None says why it is no result: its ground didn't hold, so neither green nor red would be the kit's.
# $By is who started it, such as "the laptop tab".
# Ends with what the script should end with: 0 all is so, 1 something isn't, 3 no result.
function Write-Real([string]$Out, [string]$Zip, [string]$Place, $Checks, [string]$Card = '', [string]$None = '', [int]$Seconds = 0, [string]$Script = '', [string]$By = '') {
  $null = New-Item -ItemType Directory -Force $Out; $Checks = @($Checks); $not = @($Checks | Where-Object { -not $_.pass }); $pass = if ($None -or -not $Checks.Count) { $null } else { -not $not.Count }
  $r = [ordered]@{ zip = (Get-FileHash $Zip).Hash; place = $Place; by = $By; card = $Card; script = $(if ($Script -and (Test-Path $Script)) { "$(Split-Path $Script -Leaf) $((Get-FileHash $Script).Hash.Substring(0, 16))" } else { $Script }); ended = (Get-Date).ToString('s'); seconds = $Seconds; pass = $pass; notResult = $None; checks = $Checks }
  [IO.File]::WriteAllText("$Out/result.json", (ConvertTo-Json $r -Depth 5)); [IO.File]::WriteAllLines("$Out/run.txt", [string[]]@($Checks | ForEach-Object { "$(if ($_.pass) { 'PASS' } else { 'FAIL' }) $($_.name): $($_.value)" }) + $(if ($None) { "NOT A RESULT: $None" }))
  if ($null -eq $pass) { 3 } elseif ($pass) { 0 } else { 1 }
}
