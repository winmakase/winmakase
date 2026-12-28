# The stand-in's own hypr-opacity with Noren behind it: see-through windows and the ways out. One check is another: when
# the stand-in was killed nobody is left to make a window solid again. The stand-in has it in a note, which --give-back reads, and
# so does its next start. And the program that gets stuck on purpose after 2.5 s may be slow to answer while it opens, which is not that.
. C:\t\tiler\behind.ps1
. (Behind 'hypr-opacity' @(
    @('Open ''stuck''; $ms = Until 8 {', 'Open ''stuck''; Start-Sleep -Milliseconds 1500; $ms = Until 8 {'),
    @('Get-Process winmakase-hypr | Stop-Process -Force; $ms = Until 8 { (Alpha ''two'') -eq ''255'' }; Check ''killed outright, the same'' ($ms -ge 0) "two $(Alpha ''two'') after $ms ms"', '
$id = (Get-Process winmakase-hypr).Id; Stop-Process -Id $id -Force; $gone = Until 5 { -not (Get-Process -Id $id -ErrorAction SilentlyContinue) }; Start-Sleep 1; $left = Alpha ''two''; $said = (& $hypr --give-back 2>&1 | Out-String).Trim(); $code = $LASTEXITCODE
Check ''killed outright, --give-back makes it solid'' ($gone -ge 0 -and $left -eq ''128'' -and $code -eq 0 -and (Alpha ''two'') -eq ''255'') "process $id was meant to end and did after $gone ms; two $left then, and $(Alpha ''two'') after it; exit $($code): $said"
Again; Until 10 { [bool](Client ''two'') } | Out-Null; $null = Tell ''two'' ''set_prop({ prop = "opacity", value = "0.5"''; $a = Until 5 { (Alpha ''two'') -eq ''128'' }; $id = (Get-Process winmakase-hypr).Id; Stop-Process -Id $id -Force; Until 5 { -not (Get-Process -Id $id -ErrorAction SilentlyContinue) } | Out-Null; $left = Alpha ''two''
Again; $ms = Until 8 { (Alpha ''two'') -eq ''255'' }; Check ''and so does the next start'' ($a -ge 0 -and $left -eq ''128'' -and $ms -ge 0) "process $id was meant to end; two $left then, and $(Alpha ''two'') $ms ms after the start"
$null = [Desk]::Request($hyprPipe, ''dispatch hl.dsp.exit()''); Until 8 { -not (Get-Process winmakase-hypr -ErrorAction SilentlyContinue) } | Out-Null')))
