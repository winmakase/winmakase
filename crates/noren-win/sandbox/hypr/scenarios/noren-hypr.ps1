# The stand-in's own scenario hypr with Noren behind it: Omarchy's config, keys and shell. Run from its script, with these changes. The profile log is on.
$env:WINMAKASE_PROFILE = '1'
. C:\t\tiler\behind.ps1
. (Behind 'hypr' @(
    @("Check 'GlazeWM is behind it' ([bool](Get-Process glazewm -ErrorAction SilentlyContinue))", 'Check ''Noren is behind it, and no GlazeWM'' ([bool]([Desk]::Visible() | Where-Object { $_.Class -eq ''noren-backdrop'' }) -and -not (Get-Process glazewm -ErrorAction SilentlyContinue))'),
    @('"glazewm: $((Get-FileHash C:\t\hypr\glazewm.exe).Hash)"', ''),
    @('Copy-Item $log, C:\t\run\hypr\rig\glazewm.yaml $Out', 'Copy-Item $log $Out')
  ))
$text = Get-Content "$Out\hypr-*.log" -Raw | Out-String; $of = @('noren-ask', 'noren-place', 'noren-settled', 'noren-focus' | Where-Object { $text -notmatch "(?m)\bk\d+ .*\b$_\b|\b$_\b.*\bk\d+\b" })
Check "Noren's lines are in the log, under the chord they follow from" ($of.Count -eq 0) "without: $($of -join ' ')"
