# The unit tests that may run on this PC (coordinator, 24 December, 17:01). Each draws offscreen, so it has no window, tray icon or sound. What it makes has a name of its own and
# lies in a folder of this run below the build. None has a hook, sends input or asks for the foreground. One runs at a time, for a minute at most.
# Not here: 'process' starts 40 shells at once and wants an answer within 100 ms, so it stays in the lane (port-unit).
param([string[]]$Only,
  [string]$Build = (Join-Path ($env:WINMAKASE_QUICKSHELL ?? [IO.Path]::GetFullPath("$PSScriptRoot/../../../../winmakase-quickshell")) 'build'))
$ErrorActionPreference = 'Stop'
$lab = & "$PSScriptRoot/../../sandbox/host/lab.ps1"
$logs = "$lab/builders/port/logs/unit"
# A new test isn't added before somebody has read it for the four conditions.
$tests = 'command', 'datastream', 'fileview', 'objectmodel', 'pipes', 'popupwindow', 'ringbuffer', 'scriptmodel', 'stacklist', 'transformwatcher', 'windowattached'
# Fails in the build we started from too.
$known = @{ popupwindow = 1 }
if ($Only) { $tests = @($tests | Where-Object { $_ -in $Only }) }; if (-not $tests) { throw 'no such test' }

# Without its plugin Qt would show a message box.
foreach ($f in "$lab/qt6111/plugins/platforms/qoffscreen.dll", "$lab/qt6111/bin/Qt6Test.dll", "$lab/box/git/usr/bin/bash.exe") { if (-not (Test-Path $f)) { throw "missing: $f" } }
# Nor may Windows show one for a missing library or a crash. Programs started from here inherit this.
Add-Type -Name Errors -Namespace Port -MemberDefinition '[DllImport("kernel32.dll")] public static extern uint SetErrorMode(uint mode);'
[Port.Errors]::SetErrorMode(0x8003) | Out-Null

$all = "$build/unit-run"; New-Item -ItemType Directory -Force $all, $logs | Out-Null
try { $lock = [IO.File]::Open("$all/lock", 'OpenOrCreate', 'ReadWrite', 'None') } catch { throw 'the unit tests are running already' }
$run = "$all/$(Get-Date -Format 'MMdd-HHmmss')-$PID"; New-Item -ItemType Directory $run | Out-Null; $own = $run -replace '/', '\'
$bad = 0
try {
  foreach ($t in $tests) {
    $i = [Diagnostics.ProcessStartInfo]::new("$build/$t.exe"); $i.WorkingDirectory = $own; $i.UseShellExecute = $false; $i.CreateNoWindow = $true; $i.RedirectStandardOutput = $true; $i.RedirectStandardError = $true
    foreach ($n in @($i.Environment.Keys | Where-Object { $_ -match '^(XDG_|WINMAKASE_|HYPRLAND_|OMARCHY_|WAYLAND_|QS_|QT_|QSG_|QML|BASH_ENV$)' })) { $i.Environment.Remove($n) | Out-Null }
    foreach ($n in 'TEMP', 'TMP', 'HOME', 'USERPROFILE', 'APPDATA', 'LOCALAPPDATA', 'XDG_RUNTIME_DIR', 'XDG_STATE_HOME', 'XDG_CONFIG_HOME', 'XDG_CACHE_HOME', 'XDG_DATA_HOME') { $i.Environment[$n] = $own }
    $i.Environment['QT_QPA_PLATFORM'] = 'offscreen'; $i.Environment['QT_QPA_PLATFORM_PLUGIN_PATH'] = "$lab/qt6111/plugins/platforms"; $i.Environment['QT_FORCE_STDERR_LOGGING'] = '1'
    # Qt would keep these below the user's profile.
    $i.Environment['QSG_RHI_DISABLE_DISK_CACHE'] = '1'; $i.Environment['QML_DISABLE_DISK_CACHE'] = '1'
    $i.Environment['QS_BASH'] = "$lab/box/git/usr/bin/bash.exe"; $i.Environment['PATH'] = "$lab/qt6111/bin;$env:SystemRoot\System32;$env:SystemRoot"
    $w = [Diagnostics.Stopwatch]::StartNew(); $p = [Diagnostics.Process]::Start($i); $out = $p.StandardOutput.ReadToEndAsync(); $err = $p.StandardError.ReadToEndAsync(); $window = $false; $late = $false
    while (-not $p.WaitForExit(20)) { $p.Refresh(); if (-not $p.HasExited -and $p.MainWindowHandle -ne [IntPtr]::Zero) { $window = $true }; if ($w.ElapsedMilliseconds -gt 60000) { $late = $true; $p.Kill($true); $p.WaitForExit(); break } }
    $text = "$($out.Result)`n$($err.Result)"; [IO.File]::WriteAllText("$logs/$t.txt", $text)
    $failed = if ($text -match '(?m)^Totals: \d+ passed, (\d+) failed') { [int]$Matches[1] } else { 99 }; $total = ([regex]::Match($text, '(?m)^Totals: .*')).Value.Trim()
    $ok = $failed -le [int]$known[$t] -and -not $late -and -not $window -and -not ($t -in 'command', 'pipes', 'fileview' -and $total -notmatch ' 0 skipped'); if (-not $ok) { $bad++ }
    "$(if ($ok) { 'ok  ' } else { 'FAIL' }) $t $total$(if ($late) { ' ended after a minute' })$(if ($window) { ' HAD A WINDOW' }) exit $($p.ExitCode)"
    [regex]::Matches($text, '(?m)^(FAIL!|QFATAL).*') | ForEach-Object { "       $($_.Value.Trim())" }
  }
} finally {
  # Each test takes away what it makes. What is still there is told, not deleted.
  $left = @(Get-ChildItem $run -Recurse -Force); if ($left) { "left behind in ${run}: $(@($left | Select-Object -First 5 | ForEach-Object Name) -join ', ')" } else { [IO.Directory]::Delete($own) }
  $lock.Dispose()
}
"$($tests.Count - $bad) of $($tests.Count) as expected"; exit [int]($bad -gt 0)
