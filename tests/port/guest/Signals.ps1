# What the port's scenarios of the gate wait for, instead of for the clock. Until, At-Rest, Once, Pause and Must are the rig's.
# A piece of the screen, as a word that is another one when something in it is.
function Look([int]$X, [int]$Y, [int]$W, [int]$H) {
  Need-Display; $i = New-Object Drawing.Bitmap $W, $H; $g = [Drawing.Graphics]::FromImage($i); $m = New-Object IO.MemoryStream; $md5 = [Security.Cryptography.MD5]::Create()
  try { $g.CopyFromScreen($X, $Y, 0, 0, $i.Size); $i.Save($m, [Drawing.Imaging.ImageFormat]::Bmp); [BitConverter]::ToString($md5.ComputeHash($m.ToArray())) } finally { $g.Dispose(); $i.Dispose(); $m.Dispose(); $md5.Dispose() }
}
# All of the screen but the bar, whose clock goes on.
function Look-Below { Look 0 40 (Width) ((Height) - 40) }
function Shell-Has-Keys { $f = Front; $f -and $shell -and $f.Process -eq $shell.Id }
# Where the sound icon is in Omarchy's bar. A PC with a battery has one more to the right of it.
Add-Type -AssemblyName System.Windows.Forms
function Sound-Icon { (Width) - 77 - $(if ("$([Windows.Forms.SystemInformation]::PowerStatus.BatteryChargeStatus)" -match 'NoSystemBattery') { 0 } else { 27 }) }
function End-Shell { if ($shell -and -not $shell.HasExited) { Stop-Process -Id $shell.Id -Force -ErrorAction SilentlyContinue; $shell.WaitForExit(10000) | Out-Null } }
function End-All([string[]]$Names) { $all = @(Get-Process $Names -ErrorAction SilentlyContinue); $all | Stop-Process -Force -ErrorAction SilentlyContinue; foreach ($p in $all) { $p.WaitForExit(5000) | Out-Null } }
# Windows starts Explorer again by itself, mostly. If it doesn't, somebody has to.
function Explorer-Back { if ((Until 8 { Get-Process explorer -ErrorAction SilentlyContinue }) -lt 0) { Start-Process explorer } }
# How many windows the shell shows while nothing of it is open, and whether what was open is away again, also the last of its fading out.
function Resting { $script:resting = @(Shell-Windows).Count }
function Shut([double]$Seconds = 3) { (Until $Seconds { @(Shell-Windows).Count -le $resting }) -ge 0 }
