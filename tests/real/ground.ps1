# What the scripts share that play on the desktop of a real PC, where the kit is installed: whether somebody touches the PC, our session by the kit's own commands, and what is judged. For Windows PowerShell on that desktop.
# Whoever dot-sources it has $Zip, $Place and $Local, and gets $app, where that zip is installed, by Installed, and $data. Copied into one folder with Desk.cs, Somebody.cs, result.ps1 and left.ps1 it works as well.
$checks = New-Object Collections.ArrayList; $data = "$Local\Winmakase"; $app = ''
function File-Of([string]$Name, [string]$Else) { if (Test-Path "$PSScriptRoot/$Name") { "$PSScriptRoot/$Name" } else { "$PSScriptRoot/../$Else/$Name" } }
if (-not ('Desk' -as [type])) { Add-Type -Path (File-Of 'Desk.cs' 'sandbox/guest') }; Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -ReferencedAssemblies System.Windows.Forms -Path "$PSScriptRoot/Somebody.cs"
function Check([string]$Name, $Pass, $Value = '') { [void]$checks.Add([ordered]@{ name = $Name; pass = [bool]$Pass; value = "$Value" }); "$(if ($Pass) { 'PASS' } else { 'FAIL' }) $($Name): $Value" | Out-Host }
function Untouched { if ([Somebody]::Did) { throw "STOPPED: somebody $([Somebody]::Did)" }; if ([Desk]::InputDesktop() -ne 'Default') { throw 'STOPPED: the PC is locked or has no screen' } }
function Until([double]$Seconds, [scriptblock]$Do) { $w = [Diagnostics.Stopwatch]::StartNew(); while ($w.Elapsed.TotalSeconds -lt $Seconds) { if (& $Do) { return [int]$w.ElapsedMilliseconds }; Untouched; Start-Sleep -Milliseconds 5 }; -1 }
# Where this very zip is installed. Its stand-in says so, as every build has another.
function Installed {
  Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem; $z = [IO.Compression.ZipFile]::OpenRead((Resolve-Path $Zip).Path)
  try { $e = @($z.Entries | Where-Object { $_.FullName.Replace('\', '/') -match '(^|/)hypr/winmakase-hypr\.exe$' })[0]; $sum = if ($e) { $s = $e.Open(); $h = [Security.Cryptography.SHA256]::Create(); try { [BitConverter]::ToString($h.ComputeHash($s)).Replace('-', '') } finally { $s.Dispose(); $h.Dispose() } } } finally { $z.Dispose() }
  $is = @(Get-Item "$Local\Programs\Winmakase\*\hypr\winmakase-hypr.exe" -ErrorAction SilentlyContinue | Where-Object { $sum -and (Get-FileHash $_.FullName).Hash -eq $sum } | ForEach-Object { $_.Directory.Parent.FullName })[0]
  if (-not $is) { throw "STOPPED: this zip's winmakase-hypr.exe is not installed on $Place" }; if ((Phase) -notin 'running', 'stopped', 'none') { throw "STOPPED: our session is $(Phase)" }; $is
}

# ---- Our session, by the kit's own commands ----
function Phase { try { ([IO.File]::ReadAllText("$data\state\session.json") | ConvertFrom-Json).phase } catch { 'none' } }
function Kit([string]$Word) { $p = Start-Process "$app\winmakase.exe" $Word -PassThru -WindowStyle Hidden; $null = $p.Handle }
function End-Session { if ((Phase) -in 'none', 'stopped') { return 0 }; Kit 'stop'; $w = [Diagnostics.Stopwatch]::StartNew(); while ($w.Elapsed.TotalSeconds -lt 60) { if ((Phase) -eq 'stopped') { return [int]$w.ElapsedMilliseconds }; Start-Sleep -Milliseconds 100 }; -1 } # also when somebody has come
# Its folder can be a link to another one, and a program that runs says either. One that ends meanwhile has no path any more.
function Ours { $at = @($app) + @((Get-Item $app).Target | Where-Object { $_ }); @(Get-Process | Where-Object { $p = [Desk]::PathOf($_.Id); @($at | Where-Object { $p.StartsWith("$_\", 'OrdinalIgnoreCase') }).Count } | ForEach-Object Id) }
# What a session before this one has left down says nothing about this one: these two are on no keyboard. Returns which they were.
function Let-Go { $left = @([Desk]::Held() | Where-Object { $_ -in 0x97, 0x98 }); foreach ($k in $left) { [Desk]::LetGo($k) }; $held = @([Desk]::Held()); if ($held.Count) { throw "STOPPED: a key is down before anything begins: $($held -join ' ')" }; $left }

# ---- What of ours is on a monitor ----
# All of it that can be seen, also behind somebody's window.
function Ours-There($M, $ids = (Ours)) { @([Desk]::Visible() | Where-Object { [int]$_.Process -in $ids -and $_.W -gt 1 -and $_.H -gt 1 -and $_.X -lt $M.Right -and $_.X + $_.W -gt $M.X -and $_.Y -lt $M.Bottom -and $_.Y + $_.H -gt $M.Y -and -not [Behind]::Cloaked($_.Handle) }) }
function Ours-On($M, $ids = (Ours)) { @(Ours-There $M $ids | ForEach-Object { "$($_.Class) $($_.W)x$($_.H) at $($_.X),$($_.Y)" }) }
# Monitors of another scale come to this program and to the game in the main one's points, so a pixel or two may be missing.
function Near($A, $B) { [math]::Abs($A - $B) -le 3 }
function Bar-And-Wallpaper($M, $ids = (Ours)) { $wide = @(Ours-There $M $ids | Where-Object { $_.Class -like 'Qt*' -and (Near $_.X $M.X) -and (Near $_.Y $M.Y) -and (Near $_.W $M.Width) }); @($wide | Where-Object { $_.H -lt 100 }).Count -ge 1 -and @($wide | Where-Object { Near $_.H $M.Height }).Count -ge 1 }
function Noren { @(Get-ChildItem "$data\home\.local\state\winmakase\logs\hypr-*.log" -ErrorAction SilentlyContinue | Sort-Object CreationTime | Get-Content) }
