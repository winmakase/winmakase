# The stand-in's own hypr-win with Noren behind it: the Windows key as Super. Every chord that Windows has something of its own on and Omarchy has a bind for
# is ours, once, and Windows' does not come; Start opens for Win alone; what is typed behind a chord is there once; and no key hangs after another desktop,
# a chord the hook missed, or an administrator's window. The whole program is here in place of the miniature, with the same few binds, so each Win+Left and
# Win+Right is a focus call of Noren's between two tiles. Noren's own windows are not counted among those a chord has opened. Windows lets nobody with
# ordinary rights place an administrator's window, so the one tile beside it has the whole screen and covers it at every click. The scenario, which has the
# rights, puts it on top again before it clicks on it.
. C:\t\tiler\behind.ps1
. (Behind 'hypr-win' @(
    @('$log = ''C:\t\seam.log''',
      '$log = ''C:\t\run\hypr\rig\hyprland.log'''),
    @('function Around { @([Desk]::Visible() | ForEach-Object {',
      'function Around { @([Desk]::Visible() | Where-Object { $_.Class -notlike ''noren-*'' } | ForEach-Object {'),
    @('Start-Process C:\t\hypr-tools\seam\after\seam.exe -ArgumentList ''C:\t\seam.lua'', ''20''; Ready; Start-Sleep 1; Name-Build C:\t\hypr-tools\seam\after\seam.exe $log;',
      'Start-Process $hypr -ArgumentList ($backend + @(''--config'', ''C:\t\seam.lua'')) -WindowStyle Hidden; Ready; Start-Sleep 2; Prove-Hypr;'),
    @('[Low]::Run(''C:\t\hypr-tools\seam\after\seam.exe C:\t\seam.lua 20'')',
      '[Low]::Run("$hypr $backend --config C:\t\seam.lua")'),
    @('(Get-Process seam)',
      '(Get-Process winmakase-hypr)'),
    @('Get-Process seam -ErrorAction',
      'Get-Process winmakase-hypr -ErrorAction'),
    @('function To([string]$Title) { Bring $Title }',
      'function To([string]$Title) { if ($Title -eq ''boss'') { foreach ($on in -1, -2) { [Other]::SetWindowPos([IntPtr][long](Place $Title).Handle, [IntPtr]$on, 0, 0, 0, 0, 0x13) | Out-Null } }; Bring $Title }')
  ))
