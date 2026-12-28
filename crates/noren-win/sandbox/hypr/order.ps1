# One of the scenarios as it is, on the build that is asked for, so that several of them can run in one session on an older file, in the order in which they went
# wrong. $order is its name, that build's folder under C:\t and, if anything is to be otherwise, pairs of what it says and what it is to say. Who is in front as it begins and as it ends is written down, and every log is kept.
function Say-Where([string]$When) { $f = [Desk]::Describe([Desk]::GetForegroundWindow()); Note "in front $When" "$("$($f.Title) [$($f.Class)]".Trim()); the stand-in $(if (Get-Process winmakase-hypr -ErrorAction SilentlyContinue) { 'runs' } else { 'does not run' })" }
Say-Where 'as it begins'
$text = [IO.File]::ReadAllText("C:\kit\scenarios\$($order[0]).ps1"); $line = '. C:\t\tiler\behind.ps1'
if (-not $text.Contains($line)) { throw "NOT A RESULT: $($order[0]) does not start as it did, and no other build can be given to it" }
$text = $text.Replace($line, "$line; $" + "hypr = 'C:\t\$($order[1])\winmakase-hypr.exe'")
foreach ($pair in @($order | Select-Object -Skip 2)) { if (-not $text.Contains($pair[0])) { throw "NOT A RESULT: $($order[0]) no longer says: $($pair[0])" }; $text = $text.Replace($pair[0], $pair[1]) }
try { . ([scriptblock]::Create($text)) } finally {
  Say-Where 'as it ends'; Copy-Item C:\t\run\hypr\rig\hyprland.log "$Out\order-hyprland.log" -ErrorAction SilentlyContinue; Copy-Item C:\t\home\.local\state\winmakase\logs\hypr-*.log $Out -ErrorAction SilentlyContinue
}
