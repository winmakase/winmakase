# The stand-in's own hypr-looks with Noren behind it: Omarchy's gaps, corners, transparency, workspace layout and animations. After a kill
# --give-back makes the windows solid.
. C:\t\tiler\behind.ps1
. (Behind 'hypr-looks' @(, @('else { Get-Process winmakase-hypr, glazewm -ErrorAction SilentlyContinue | Stop-Process -Force }', 'else { $id = (Get-Process winmakase-hypr).Id; Stop-Process -Id $id -Force; Until 5 { -not (Get-Process -Id $id -ErrorAction SilentlyContinue) } | Out-Null; $left = Alphas; $said = (& $hypr --give-back 2>&1 | Out-String).Trim(); Note ''killed'' "process $id was meant to end; opacity $left then; --give-back: $said" }')))
