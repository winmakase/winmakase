# The stand-in's own hypr-tiling with Noren behind it, and of that only the windows that will not take the size of their tile: one that has a single
# size, and one that takes its own back. What Windows does with those is what no test on the host can know. Where a new window goes, windows that trade places,
# sizes by hand, other workspaces and other monitors are in noren-core's tests/noren/tiling.rs, on the same screens and with the places seen here.
# The program is built once more so that it sees the rig's pretend monitors.
. C:\t\tiler\behind.ps1
$script:hypr = 'C:\t\tiler\screens\winmakase-hypr.exe'
. (Behind 'hypr-tiling' @(
    @('Copy-Item $real C:\t\hypr\vcruntime_real.dll -Force; Copy-Item C:\kit\rig\screens\vcruntime140.dll C:\t\hypr -Force', 'Copy-Item $real C:\t\tiler\screens\vcruntime_real.dll -Force; Copy-Item C:\kit\rig\screens\vcruntime140.dll C:\t\tiler\screens -Force'),
    @('# ---- Where a new one goes, on screens of four shapes ----', 'if ($false) {'),
    @('# ---- Windows that refuse the size of their tile ----', '}'),
    @('Open-In-Turn ''a''; Open-Firm ''firm'' 1200 700 ''least''', 'if ($false) { Open-In-Turn ''a''; Open-Firm ''firm'' 1200 700 ''least'''),
    @('Close-All; Open-In-Turn ''a'', ''b''; Open-Firm ''fixed'' 500 300 ''fixed''', '}; Open-In-Turn ''a'', ''b''; Open-Firm ''fixed'' 500 300 ''fixed'''),
    @('# ---- All three screens, a quarter of their size ----', 'if ($false) {'),
    @('} finally {', '} } finally {'),
    @('C:\t\hypr\vcruntime140.dll, C:\t\hypr\vcruntime_real.dll', 'C:\t\tiler\screens\vcruntime140.dll, C:\t\tiler\screens\vcruntime_real.dll')
  ))
