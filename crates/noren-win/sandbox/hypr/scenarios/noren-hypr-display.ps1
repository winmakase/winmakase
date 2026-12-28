# The stand-in's own hypr-display with Noren behind it: the display goes and comes back, the config switches the only monitor off, and a
# window over the whole desktop that nobody sees. Its script, with Windows' Alt+Tab asked for, which lists the window of the other
# workspace as well.
. C:\t\tiler\behind.ps1
Want-Windows-AltTab
. (Behind 'hypr-display' @(
    @('Lists ''after that'' @(''one'', ''two'')', 'Lists ''after that'' @(''one'', ''two'', ''three'')'),
    @('Lists ''with it there'' @(''one'', ''two'')', 'Lists ''with it there'' @(''one'', ''two'', ''three'')')
  ))
