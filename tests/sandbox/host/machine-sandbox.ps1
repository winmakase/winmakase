# What machine.ps1 does with a virtual machine, done with a Windows Sandbox on the PC this lies on, for run.ps1 -Place <that PC>. It goes there as agent/machine.ps1,
# beside agent.ps1, desk.ps1 and inside.ps1. Windows PowerShell 5.1. 23H2 has no wsb command, and newer Windows only for whoever is signed in.
# A Sandbox opens only on the desktop of somebody signed in, and over SSH nobody is. So desk.ps1, started once in that session, opens and closes it when asked through its pipe, and says when
# it must not. There is no network and no way in but folders: C:\box is shared, and inside.ps1 in there takes orders from it as files. The kit lies on this PC and
# is read-only in there, so it stays from one turn to the next and nothing that ran can change it. Everything is below one folder, the one above agent.
$machine = 'a Windows Sandbox'; $vmHome = Split-Path $PSScriptRoot; $share = "$vmHome/share"; $utf8 = New-Object Text.UTF8Encoding $false; $orders = 0
foreach ($d in 'in', 'out', 'share/box', 'share/kit', 'share/git') { $null = [IO.Directory]::CreateDirectory("$vmHome/$d") }
function Unlink { }
function Plain([string]$Name) { if ($Name -notmatch '^[\w-][\w.-]*$') { throw "'$Name' is not a plain file name" }; $Name }
# In whole, so that the other side never reads half of it.
function Put-File([string]$File, [string]$Text) { [IO.File]::WriteAllText("$File.new", $Text, $utf8); if ([IO.File]::Exists($File)) { [IO.File]::Delete($File) }; [IO.File]::Move("$File.new", $File) }
function Read-File([string]$File) { try { $r = New-Object IO.StreamReader (New-Object IO.FileStream $File, 'Open', 'Read', 'ReadWrite, Delete'), $utf8; try { $r.ReadToEnd() } finally { $r.Dispose() } } catch [IO.IOException] { } }

# One word to desk.ps1, and its answer. Nobody at the other end of the pipe means that nobody is signed in there, or that it does not run.
function Ask-Desk([string]$What, [int]$Seconds) {
  $p = New-Object IO.Pipes.NamedPipeClientStream '.', 'winmakase-lane-desk', 'InOut', 'Asynchronous'
  try {
    try { $p.Connect(1000) } catch { throw "nobody is signed in at $env:COMPUTERNAME, or the lane's program does not run on its desktop" }
    $w = New-Object IO.StreamWriter $p, $utf8, 1024, $true; $w.WriteLine($What); $w.Flush(); $l = (New-Object IO.StreamReader $p, $utf8, $false, 1024, $true).ReadLineAsync()
    if (-not $l.Wait($Seconds * 1000)) { throw "nobody on the desktop of $env:COMPUTERNAME did '$What' within $Seconds s" }; if ($null -eq $l.Result) { throw "the lane's program on the desktop of $env:COMPUTERNAME ended at '$What'" }; $l.Result
  } finally { $p.Dispose() }
}
function Must-Desk([string]$What, [int]$Seconds) { $said = Ask-Desk $What $Seconds; if ($said -ne 'done') { throw $said } }
function Desk-Says { Ask-Desk 'state' 100 | ConvertFrom-Json } # it may be giving the window its size just then
function State {
  $made = @{ name = "Windows Sandbox on $env:COMPUTERNAME, of Windows $([Environment]::OSVersion.Version.Build)" }; $d = try { Desk-Says } catch { return @{ state = 'none'; why = "$_"; made = $made } }
  foreach ($k in 'sizes', 'rang') { if ($d.$k) { $made.$k = $d.$k } }; if ($d.pointer) { $made.name += ", $($d.pointer)" }; if ($d.up) { return @{ state = 'Running'; made = $made } }; if ($d.why) { return @{ state = 'none'; why = $d.why; made = $made } }; @{ state = 'Off'; made = $made }
}
# Something to do inside. What it gives is JSON already.
function In-Machine([scriptblock]$Do, [object[]]$With = @(), [int]$Seconds = 580) {
  $script:orders++; $n = "$PID-$orders"; $answer = "$share/box/answer-$n.json"; Put-File "$share/box/order-$n.json" (ConvertTo-Json @{ do = "$Do"; with = @($With) } -Depth 6 -Compress); $w = [Diagnostics.Stopwatch]::StartNew(); $look = 2
  while (-not [IO.File]::Exists($answer)) {
    if ($w.Elapsed.TotalSeconds -gt $look) { $look += 2; if (-not (Desk-Says).up) { throw "the Sandbox on $env:COMPUTERNAME is gone: somebody closed it" } }
    if ($w.Elapsed.TotalSeconds -gt $Seconds) { throw "the Sandbox on $env:COMPUTERNAME did not answer within $Seconds s" }; Start-Sleep -Milliseconds 10
  }
  $a = Read-File $answer | ConvertFrom-Json; [IO.File]::Delete($answer); if ($a.wrong) { throw $a.wrong }; $a.gave
}
function Ready { try { (In-Machine { @(Get-Process explorer -ErrorAction SilentlyContinue).Count -gt 0 } @() 15) -eq 'true' } catch { $false } }
function Off { if ((Desk-Says).up) { Must-Desk 'close' 90 } }
# A new one, with somebody signed in and inside.ps1 at work.
function Back {
  Off; foreach ($f in [IO.Directory]::GetFiles("$share/box")) { [IO.File]::Delete($f) }; [IO.File]::Copy("$PSScriptRoot/inside.ps1", "$share/box/inside.ps1", $true)
  $folder = { param($from, $to, $only) "<MappedFolder><HostFolder>$("$share/$from".Replace('/', '\'))</HostFolder><SandboxFolder>$to</SandboxFolder><ReadOnly>$only</ReadOnly></MappedFolder>" }; $desktop = 'C:\Users\WDAGUtilityAccount\Desktop'
  Put-File "$vmHome/lane.wsb" ("<Configuration><vGPU>Disable</vGPU><Networking>Disable</Networking><ClipboardRedirection>Disable</ClipboardRedirection><PrinterRedirection>Disable</PrinterRedirection><AudioInput>Disable</AudioInput><VideoInput>Disable</VideoInput><MemoryInMB>$(if ((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory -gt 24GB) { 8192 } else { 6144 })</MemoryInMB><MappedFolders>$(& $folder 'kit' "$desktop\kit" 'true')$(& $folder 'git' "$desktop\git" 'true')$(& $folder 'box' 'C:\box' 'false')</MappedFolders>" +
    "<LogonCommand><Command>powershell.exe -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File C:\box\inside.ps1 $env:COMPUTERNAME</Command></LogonCommand></Configuration>")
  $w = [Diagnostics.Stopwatch]::StartNew(); Must-Desk 'open' 160; $runs = $w.Elapsed.TotalSeconds
  while (-not [IO.File]::Exists("$share/box/waits.txt") -or -not (Ready)) { if (-not (Desk-Says).up) { throw "the Sandbox on $env:COMPUTERNAME went away while it started" }; if ($w.Elapsed.TotalSeconds -gt 120) { throw "a Sandbox opened on $env:COMPUTERNAME, and nobody in it answered within 120 s" }; Start-Sleep -Milliseconds 200 }
  Must-Desk 'sized' 60
  @{ runs = [math]::Round($runs, 1); answers = [math]::Round($w.Elapsed.TotalSeconds, 1); busy = [int](Get-CimInstance Win32_PerfFormattedData_PerfOS_Processor -Filter "Name='_Total'").PercentProcessorTime }
}

function Do-Word([string]$Word, $With) {
  switch -CaseSensitive ($Word) {
    'state' { return State }
    'ready' { return Ready }
    'back' { return Back }
    'off' { Off; return $true }
    'inside' { return In-Machine ([scriptblock]::Create($With.do)) @($With.with) }
    'into' { $n = Plain $With.name; [IO.File]::Delete("$share/box/$n"); [IO.File]::Move("$vmHome/in/$n", "$share/box/$n"); return $true }
    'outof' { $n = Plain $With.name; [IO.File]::Delete("$vmHome/out/$n"); [IO.File]::Move("$share/box/$n", "$vmHome/out/$n"); return $true }
    'fetched' { [IO.File]::Delete("$vmHome/out/$(Plain $With.name)"); return $true }
    # The kit is on this side of the wall.
    'have' { return "$(Read-File "$vmHome/have.tsv")" }
    'unpack' { $f = "$share/box/$(Plain $With.name)"; & "$env:WINDIR\System32\tar.exe" -xf $f -C $share; $code = $LASTEXITCODE; [IO.File]::Delete($f); if ($code) { throw "unpacking failed ($code)" }; return $true }
    'settle' { foreach ($g in @($With.gone | Where-Object { $_ })) { if ($g -notmatch '^(kit|git)/' -or $g -match '(^|/)\.\.(/|$)') { throw "'$g' is not one of the kit's files" }; [IO.File]::Delete("$share/$g") }; Put-File "$vmHome/have.tsv" $With.have; return $true }
  }
  throw "refused: '$Word' is not on the list"
}
