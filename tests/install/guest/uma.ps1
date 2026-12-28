# A second user without administrator rights, whose programs run on the same desktop as the test's own, who is an administrator: whether she can read or change what is his.
# What an ordinary user does in a session of her own is install-ordinary-150.
$uma = 'Uma User'; $box = 'C:\Users\Public\uma'; $umaNth = 0
$served = @'
$d = 'C:\Users\Public\uma'; $n = 1
$me = [Security.Principal.WindowsIdentity]::GetCurrent()
[IO.File]::WriteAllText("$d\ready.new", "$($me.User.Value)|$((New-Object Security.Principal.WindowsPrincipal $me).IsInRole('Administrators'))|$((whoami /groups | Select-String 'Mandatory Label') -replace '\s+', ' ')"); [IO.File]::Move("$d\ready.new", "$d\ready.txt")
while (-not (Test-Path "$d\end.txt")) {
  if (-not (Test-Path "$d\$n.ps1")) { Start-Sleep -Milliseconds 50; continue }
  $global:LASTEXITCODE = 0; $o = try { . ([scriptblock]::Create([IO.File]::ReadAllText("$d\$n.ps1"))) 2>&1 | Out-String } catch { "$_"; $global:LASTEXITCODE = 99 }
  [IO.File]::WriteAllText("$d\$n.new", "$LASTEXITCODE$([char]10)$o"); [IO.File]::Move("$d\$n.new", "$d\$n.out"); $n++
}
'@
function Bring-Uma {
  if (Test-Path $box) { [IO.File]::WriteAllText("$box\end.txt", ''); Until 5 { try { [IO.Directory]::Delete($box, $true); $true } catch { $false } } | Out-Null }; New-Item -ItemType Directory -Force $box | Out-Null; icacls $box /grant '*S-1-5-32-545:(OI)(CI)M' | Out-Null
  $pass = ConvertTo-SecureString ([guid]::NewGuid().ToString('N') + 'aA1!') -AsPlainText -Force
  if (Get-LocalUser $uma -ErrorAction SilentlyContinue) { Set-LocalUser $uma -Password $pass } else { New-LocalUser -Name $uma -Password $pass | Out-Null; Add-LocalGroupMember -SID S-1-5-32-545 -Member $uma }
  [IO.File]::WriteAllText("$box\serve.ps1", $served)
  $script:umaServer = Start-Process powershell.exe -Credential (New-Object Management.Automation.PSCredential $uma, $pass) -LoadUserProfile -WorkingDirectory C:\Users\Public -WindowStyle Hidden -PassThru -ArgumentList '-NoProfile -ExecutionPolicy Bypass -File C:\Users\Public\uma\serve.ps1'
  $ms = Until 90 { Test-Path "$box\ready.txt" }; $sid, $admin, $level = if ($ms -ge 0) { [IO.File]::ReadAllText("$box\ready.txt").Split('|') }
  Check 'a second user is there, without administrator rights' ($ms -ge 0 -and $admin -eq 'False') "$ms ms, administrator: $admin, $level"
}
# Runs a line of PowerShell as her.
function As-Uma([string]$Line, [int]$Seconds = 180) {
  $script:umaNth++; $n = $umaNth; $w = [Diagnostics.Stopwatch]::StartNew(); [IO.File]::WriteAllText("$box\$n.tmp", $Line); [IO.File]::Move("$box\$n.tmp", "$box\$n.ps1")
  $ms = Until $Seconds { Test-Path "$box\$n.out" }; $code, $said = if ($ms -ge 0) { [IO.File]::ReadAllText("$box\$n.out").Split([char[]]10, 2) } else { -1, "no answer in $Seconds s" }
  [pscustomobject]@{ code = [int]$code; seconds = [math]::Round($w.Elapsed.TotalSeconds, 1); said = $said }
}
function End-Uma {
  [IO.File]::WriteAllText("$box\end.txt", '')
  Get-CimInstance Win32_Process | Where-Object { $_.ProcessId -ne $PID -and (Invoke-CimMethod -InputObject $_ -MethodName GetOwner -ErrorAction SilentlyContinue).User -eq $uma } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
}
