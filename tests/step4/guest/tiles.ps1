# Windows of somebody's with an ordinary frame (Tile.cs), which write down when somebody moves them, and what the window manager says of them on its pipe. Whoever dot-sources it has Until, Hyprctl, which asks that pipe, and
# $Out, where each window's file goes. $tileDir may say where the program is built.
if (-not $tileDir) { $tileDir = 'C:\game' }
New-Item -ItemType Directory -Force $tileDir | Out-Null; & C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe /nologo /target:winexe "/out:$tileDir\tile.exe" "$PSScriptRoot\Tile.cs" | Out-Host; if ($LASTEXITCODE) { throw 'NOT A RESULT: tile.exe is not built' }
$tiles = [ordered]@{}
function Clients { @(Hyprctl 'clients' | ForEach-Object { $_ }) }
function Client-Of([long]$Handle) { Clients | Where-Object { [Convert]::ToInt64($_.address.Substring(2), 16) -eq $Handle } | Select-Object -First 1 }
function Lines([string]$File, [int]$Since = 0) {
  if (-not (Test-Path $File)) { return @() }; $r = New-Object IO.StreamReader (New-Object IO.FileStream $File, 'Open', 'Read', 'ReadWrite, Delete')
  try { @($r.ReadToEnd() -split "\r?\n" | Where-Object { $_ } | Select-Object -Skip $Since) } finally { $r.Dispose() }
}
function Open-Tile([string]$Name, [string]$Colour, [string]$More = '') {
  $f = "$Out\tile-$Name.txt"; $p = Start-Process "$tileDir\tile.exe" "`"$f`" $Name $Colour $More" -PassThru; $t = [pscustomobject]@{ Name = $Name; File = $f; Id = $p.Id; Handle = [long]0 }
  $null = Until 15 { $w = @([Desk]::Visible() | Where-Object { $_.Process -eq $p.Id })[0]; if ($w) { $t.Handle = $w.Handle }; $t.Handle -ne 0 }; if (-not $t.Handle) { throw "NOT A RESULT: the window '$Name' did not open" }; $tiles[$Name] = $t; $t
}
function Close-Tile([string]$Name) { Stop-Process -Id $tiles[$Name].Id -Force -ErrorAction SilentlyContinue; $tiles.Remove($Name) }
function Is-Tile([string]$Name) { $c = Client-Of $tiles[$Name].Handle; [bool]($c -and -not $c.floating -and (Lines $tiles[$Name].File) -match 'WAS PUT') }
# How many lines each of them has, and which of them somebody has moved since.
function Marks { $m = @{}; foreach ($n in $tiles.Keys) { $m[$n] = @(Lines $tiles[$n].File).Count }; $m }
function Moved($Marks) { @(foreach ($n in @($Marks.Keys)) { if ($tiles.Contains($n)) { Lines $tiles[$n].File $Marks[$n] | Where-Object { $_ -match 'WAS PUT' } | ForEach-Object { "$($n): $_" } } }) }
# Where they are, by the window manager and by Windows.
function State([string[]]$Names) {
  @(foreach ($n in $Names) { $c = Client-Of $tiles[$n].Handle; $w = [Desk]::Describe([IntPtr]$tiles[$n].Handle); "$n $(if ($c) { "on $($c.workspace.id) at $($c.at -join ',') $($c.size -join 'x')$(if ($c.floating) { ' floating' })$(if ($c.fullscreen) { " full $($c.fullscreen)" })" } else { 'is no client' }), for Windows $($w.W)x$($w.H) at $($w.X),$($w.Y)" }) -join '; '
}
# What they are when it has been the same for a second.
function At-Rest-State([string[]]$Names) { $s = @{ last = ''; since = [Diagnostics.Stopwatch]::StartNew() }; $null = Until 15 { $now = State $Names; if ($now -ne $s.last) { $s.last = $now; $s.since.Restart() }; $s.since.ElapsedMilliseconds -ge 1000 }; $s.last }
