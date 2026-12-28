param([string[]]$Files, [string]$Name = 'fork',
  [string]$Src = ($env:WINMAKASE_QUICKSHELL ?? [IO.Path]::GetFullPath("$PSScriptRoot/../../../../winmakase-quickshell")))
# clang-tidy 22 with the repository's own settings over the fork's working tree, with the commands of the normal build.
if ($Files.Count -eq 1) { $Files = $Files[0].Split(',') }
if (!(Test-Path -LiteralPath "$Src/CMakeLists.txt")) { throw 'Set WINMAKASE_QUICKSHELL or pass -Src for the port checkout' }
$R = & "$PSScriptRoot/../../sandbox/host/lab.ps1"
$db = "$R/builders/port/tidy"
New-Item -ItemType Directory -Force $db, "$R/builders/port/logs" | Out-Null
$env:googleVacationRentalsCredentials = $null
& 'C:/Program Files/Microsoft Visual Studio/18/Professional/Common7/Tools/Launch-VsDevShell.ps1' -Arch amd64 -HostArch amd64 -SkipAutomaticLocation *> $null
$env:PATH = "C:/Program Files/LLVM/bin;$R/qt6111/bin;$env:PATH"
Set-Location $Src
ninja -C build -t compdb 2>$null | Where-Object { $_ -notmatch '^ninja:' } | Set-Content "$db/compile_commands.json"
$out = $Files | Where-Object { Test-Path $_ } | ForEach-Object -ThrottleLimit 6 -Parallel { clang-tidy -p $using:db --quiet $_ 2>&1 | ForEach-Object { "$_" } }
# Nothing piped into Set-Content writes nothing, and the findings of the run before would stand.
Set-Content "$R/builders/port/logs/$Name-tidy.txt", "$R/builders/port/logs/$Name-findings.txt" -Value $null
$out | Set-Content "$R/builders/port/logs/$Name-tidy.txt"
$out | Where-Object { $_ -match ': (warning|error): ' } | ForEach-Object { $_.Replace('\', '/').Replace($Src + '/', '') } | Where-Object { $_ -match '^src/' } | Sort-Object -Unique | Set-Content "$R/builders/port/logs/$Name-findings.txt"
"tidy=done files=$(($Files | Where-Object { Test-Path $_ }).Count) findings=$((Get-Content "$R/builders/port/logs/$Name-findings.txt" -ErrorAction SilentlyContinue).Count)"
