# Which parts of the kit these scenarios can use, by what they and the scripts they name say as a path: C:\kit\tiler, C:\t\port\Stall.cs, 'hypr-tools'. The other PC gets
# only those, as everything takes 3 minutes over the line and most need 30 MB of its 2.4 GB. Whoever puts a folder's name together out of pieces has to name it whole in a comment.
# Gives back the folders below kit that stay here, each with a slash at its end.
function Not-Needed([string]$Kit, [string[]]$Names) {
  $always = 'qs', 'hypr', 'cmds', 'rig', 'scenarios', 'omarchy', 'tools', 'fonts', 'standins', 'fake', 'home'; $texts = [Collections.Generic.List[string]]::new(); $had = @{}; $next = [Collections.Generic.Queue[string]]::new()
  $said = { param($Text, $Name) $Text -match "(?i)[\\/'`"]$([regex]::Escape($Name))(?=[\\/'`"\s;,)]|$)" }
  $scripts = @(Get-ChildItem $Kit -Recurse -File | Where-Object { $_.Extension -in '.ps1', '.cs', '.js', '.mjs', '.sh', '.lua', '.qml', '.txt' -and $_.Length -lt 300kb -and $_.FullName -notmatch '[\\/]kit[\\/](omarchy|qs|cmds|fonts|home)[\\/]' })
  foreach ($n in $Names) { $next.Enqueue("$Kit/scenarios/$n.ps1") }; $next.Enqueue("$Kit/rig/rig.ps1")
  while ($next.Count) {
    $f = [IO.Path]::GetFullPath($next.Dequeue()); if ($had[$f] -or -not (Test-Path $f)) { continue }; $had[$f] = $true; $t = [IO.File]::ReadAllText($f); $texts.Add($t)
    if ($f -match '[\\/]rig[\\/]rig\.ps1$') { continue } # what it only names is for whoever calls that
    foreach ($s in $scripts) { if (-not $had[$s.FullName] -and $t.Contains($s.Name, [StringComparison]::OrdinalIgnoreCase)) { $next.Enqueue($s.FullName) } }
  }
  $named = { param($d) [bool]@($texts | Where-Object { & $said $_ $d }) }
  foreach ($d in Get-ChildItem $Kit -Directory | Where-Object { $_.Name -notin $always }) {
    if (-not (& $named $d.Name)) { "$($d.Name)/"; continue }
    # A large folder in one that is needed: the installer keeps whole packages there.
    foreach ($e in Get-ChildItem $d.FullName -Directory) { if (-not (& $named $e.Name) -and (Get-ChildItem $e.FullName -Recurse -File | Measure-Object Length -Sum).Sum -gt 20MB) { "$($d.Name)/$($e.Name)/" } }
  }
}
