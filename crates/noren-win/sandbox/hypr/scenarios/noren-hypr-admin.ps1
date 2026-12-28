# The stand-in's own hypr-admin with Noren behind it: a window that runs as administrator beside a stand-in that does not.
# Noren tells of it as a floating one, and cannot take it off the screen on any workspace.
. C:\t\tiler\behind.ps1
. (Behind 'hypr-admin' @(
    @('[Low]::Run(''C:\t\hypr\winmakase-hypr.exe'')', '[Low]::Run("C:\t\hypr\winmakase-hypr.exe $backend")'),
    @('Note ''GlazeWM alone with fewer rights'' (Why-No-Glaze); ', ''),
    @('Check ''it is in front, and no client'' ((Foreground) -eq ''boss'' -and -not (Client ''boss''))', '$c = Client ''boss''; Note ''how it is told of'' "on $($c.workspace.name), floating $($c.floating), pinned $($c.pinned)"; Check ''it is in front, and told of as a floating window'' ((Foreground) -eq ''boss'' -and $c.floating)')
  ))
