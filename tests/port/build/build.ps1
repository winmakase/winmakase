param(
  [string]$Src = ($env:WINMAKASE_QUICKSHELL ?? [IO.Path]::GetFullPath("$PSScriptRoot/../../../../winmakase-quickshell")),
  [string]$Build = "$Src/build", [string]$Log, [string]$Target, [switch]$Configure
)
# As LAB/build.ps1 builds the port, with the tests on and half the cores.
if (!(Test-Path -LiteralPath "$Src/CMakeLists.txt")) { throw 'Set WINMAKASE_QUICKSHELL or pass -Src for the port checkout' }
$R = & "$PSScriptRoot/../../sandbox/host/lab.ps1"
if (!$Log) { $Log = "$R/builders/port/logs/build" }
$Log = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Log)
[void][IO.Directory]::CreateDirectory((Split-Path $Log))
$ErrorActionPreference='Continue'
$env:googleVacationRentalsCredentials=$null
& 'C:/Program Files/Microsoft Visual Studio/18/Professional/Common7/Tools/Launch-VsDevShell.ps1' -Arch amd64 -HostArch amd64 -SkipAutomaticLocation *> $null
$env:PATH = "C:/Program Files/LLVM/bin;$R/qt6111/bin;$env:PATH"
Set-Location $Src
if ($Configure -or -not (Test-Path "$Build/build.ninja")) {
  $network = if (Test-Path "$Src/src/network/windows") { 'ON' } else { 'OFF' }
  $bluetooth = if (Test-Path "$Src/src/windows/bluetooth") { 'OFF' } else { 'ON' } # Windows' own takes the place of BlueZ's
  cmake --preset windows -B $Build "-DCMAKE_PREFIX_PATH=$R/qt6111" "-DFETCHCONTENT_SOURCE_DIR_CLI11=$R/src/cli11" -DFETCHCONTENT_FULLY_DISCONNECTED=ON -DDISTRIBUTOR=winmakase -DBUILD_TESTING=ON "-DNETWORK=$network" "-DBLUETOOTH=$bluetooth" *> "$Log.configure"
  "configure=$LASTEXITCODE"
  if ($LASTEXITCODE -ne 0) { exit 1 }
}
if ($Target) { cmake --build $Build -j 8 --target $Target *> "$Log.build" } else { cmake --build $Build -j 8 *> "$Log.build" }
"build=$LASTEXITCODE"
exit $LASTEXITCODE
