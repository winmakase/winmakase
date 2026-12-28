# The stand-in's own hypr-monitors with Noren behind it: three monitors with their own ten workspaces, windows and workspaces sent from one
# to the next, a KVM switch and a monitor that comes back. The program is built once more so that it sees the rig's pretend monitors.
. C:\t\tiler\behind.ps1
$script:hypr = 'C:\t\tiler\screens\winmakase-hypr.exe'
# Its own first check is that Windows lists a bar along each of the three: with an older library for them the shell has no window at all.
. (Behind 'hypr-monitors' @(
    @('foreach ($d in ''C:\t\hypr'', ''C:\t\qs\bin'')', 'foreach ($d in ''C:\t\tiler\screens'', ''C:\t\qs\bin'')'),
    @('[Hyp]::Cloaked($w.Handle)', '(Covered $w.Handle)'),
    @('Remove-Item C:\t\hypr\vcruntime140.dll, C:\t\hypr\vcruntime_real.dll,', 'Remove-Item C:\t\tiler\screens\vcruntime140.dll, C:\t\tiler\screens\vcruntime_real.dll,')
  ))
