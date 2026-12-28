# Windows' own services stand still, one after the other, while the shell starts, as they do for seconds at a sign-in when everything starts at once. The shell answers all the same,
# says what it does not know yet, and knows it once the service goes on.
# It alone catches a shell that asks such a service on its main thread and hears nothing until the service answers: 15 s, for as long as one stood still (port-slow-1225-224544).
# Must have run: quickshell, winmakase-hypr
. C:\t\port\Signals.ps1
Add-Type -Namespace Port -Name Still -MemberDefinition '[DllImport("kernel32")] public static extern IntPtr OpenProcess(uint r, bool i, int id); [DllImport("kernel32")] public static extern bool CloseHandle(IntPtr h); [DllImport("ntdll")] public static extern int NtSuspendProcess(IntPtr p); [DllImport("ntdll")] public static extern int NtResumeProcess(IntPtr p);'
$env:WINMAKASE_PROFILE = '1'; $logs = 'C:\t\home\.local\state\winmakase\logs\shell-*.log'; $deaf = @()
function Lines-Of([string]$What) { @(Get-ChildItem $logs -ErrorAction SilentlyContinue | Sort-Object CreationTime | Get-Content | Where-Object { $_ -match " shell ($What) " }) }
# A shell that waits for a service doesn't answer, and who asks it waits with it.
function Ask([string]$Of, [string[]]$What) { $p = Start-Process C:\t\qs\bin\qs.exe -ArgumentList "--no-color ipc -n -p $Of call -- $What" -PassThru -WindowStyle Hidden -RedirectStandardOutput C:\t\run\asked.txt; if (-not $p.WaitForExit(1500)) { Stop-Process -Id $p.Id -Force; return '' }; "$(Get-Content C:\t\run\asked.txt -Raw)" }
function Hold([string]$Name) { $s = Get-CimInstance Win32_Service | Where-Object { $_.Name -like $Name -and $_.ProcessId } | Select-Object -First 1; if (-not $s) { return [IntPtr]::Zero }; $h = [Port.Still]::OpenProcess(0x800, $false, $s.ProcessId); if ($h -ne [IntPtr]::Zero -and [Port.Still]::NtSuspendProcess($h) -ne 0) { $null = [Port.Still]::CloseHandle($h); $h = [IntPtr]::Zero }; $h }
function Go-On([IntPtr]$H) { $null = [Port.Still]::NtResumeProcess($H); $null = [Port.Still]::CloseHandle($H) }
function Run-Shell([string]$Of, [string]$As) { $p = Start-Process C:\t\qs\bin\quickshell.exe -ArgumentList "--no-color -n -p $Of" -PassThru -NoNewWindow -RedirectStandardOutput "$Out\slow-$As.txt" -RedirectStandardError "$Out\slow-$As.err.txt"; $null = [Desk]::Keep($p); $p }

Must 'set-up: the shell starts as ever' ((Start-Shell) -ge 0) ''; End-Shell

foreach ($name in 'camsvc', 'Audiosrv') { # who has the permissions, and who has the sound
  $h = Hold $name; Must "set-up: $name can be held" ($h -ne [IntPtr]::Zero) ''
  $had = (Lines-Of 'stall|stall-parts').Count; $frames = (Lines-Of 'first-frame').Count; $script:good = 0
  try {
    $script:shell = Run-Shell /t/omarchy/shell $name
    $ms = Until 15 { if ((Lines-Of 'first-frame').Count -gt $frames -and (Ask /t/omarchy/shell shell, ping) -match 'ok|pong') { $script:good++ } else { $script:good = 0 }; $script:good -ge 12 }
    if ($name -eq 'Audiosrv') { Shot 'bar-while-audio-stands-still' }
  } finally { Go-On $h }
  if ($ms -lt 0) { $deaf += $name }
  $back = Until 30 { (Ask /t/omarchy/shell shell, ping) -match 'ok|pong' }; $null = At-Rest { (Lines-Of 'stall|stall-parts').Count } 1500 10
  Note $name "$(if ($ms -ge 0) { "answers, twelve times on end after $ms ms" } else { "DEAF; answers $back ms after the service goes on" }); $(@(Lines-Of 'stall|stall-parts' | Select-Object -Skip $had | Where-Object { $_ -match 'stall-parts|stall ms=\d{4}' } | ForEach-Object { $_.Substring(11) }) -join ' ; ')"
  End-Shell
}
Check 'the shell answers while a service of Windows stands still' ($deaf.Count -eq 0) "deaf while these stand still: $($deaf -join ', ')"

# What it does not know it says, and it learns it without being asked again.
$of = 'C:/t/run/slow'; New-Item -ItemType Directory -Force C:\t\run\slow | Out-Null; Copy-Item C:\t\port\slow\shell.qml C:\t\run\slow\shell.qml -Force; function Known { $t = Ask $of slow, known; if ($t -match '\{.*\}') { $Matches[0] | ConvertFrom-Json } }
$script:own = Run-Shell $of quiet; $ms = Until 20 { $k = Known; $k -and $k.audio -and $k.toasts }; $sure = Known; Must 'set-up: with nothing held it knows all' ($ms -ge 0) "$ms ms, $($sure | ConvertTo-Json -Compress)"; Stop-Process -Id $own.Id -Force
$a = Hold Audiosrv; $c = Hold camsvc
try { $script:own = Run-Shell $of held; $ms = Until 20 { Known }; $held = Known } finally { Go-On $a; Go-On $c }
Check 'it says what it does not know yet' ($held -and -not $held.audio -and -not $held.sink -and -not $held.toasts -and -not $held.onBattery) "after $ms ms: $($held | ConvertTo-Json -Compress)"
$ms = Until 20 { $k = Known; $k -and $k.audio -and $k.toasts -and $k.rows -eq $sure.rows }; Check 'and knows it once the services go on' ($ms -ge 0) "$ms ms, $((Known) | ConvertTo-Json -Compress)"
Stop-Process -Id $own.Id -Force
