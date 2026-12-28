# The stand-in's own hypr-switches with Noren behind it: 300 switches with a letter behind each. There a window manager that hangs is
# a GlazeWM that is suspended. Noren is in the stand-in's process, and what can hang is the program whose window it places.
. C:\t\tiler\behind.ps1
. (Behind 'hypr-switches' @(
    @('$g = Get-Process glazewm;', '$g = Get-Process demo | Where-Object { $_.MainWindowTitle -eq (Foreground) } | Select-Object -First 1; "suspending $($g.MainWindowTitle)";'),
    @("Check 'after 15 chords at a window manager that hangs, chords still work'", "Check 'after 15 chords at a window that hangs, chords still work'"),
    @("Check ""and GlazeWM's output goes nowhere""", "Check 'and nothing is printed'")
  ))
