#Requires -Version 7
<#
.SYNOPSIS
Makes one table of what the shell-ledger scenarios found, in LAB/builders/rig/ledger: README.md, the newest run first; ledger.html,
worst first, with the pictures in it; and ledger.json. Takes the newest run of each scenario, or the run folders in -From. Prints
what doesn't work.
.EXAMPLE
run.ps1 -As me -Scenario shell-ledger-bar; ledger-table.ps1
#>
param([string[]]$From, [string]$To, [string]$Lab = (& "$PSScriptRoot/host/lab.ps1"))
$ErrorActionPreference = 'Stop'; $To = if ($To) { $To } else { "$Lab/builders/rig/ledger" }
if (-not $From) { $From = Get-ChildItem "$Lab/out" -Directory -Filter 'shell-ledger-*' | Where-Object { Test-Path "$_/ledger.json" } | Sort-Object LastWriteTime -Descending | Group-Object { $_.Name -replace '-\d{4}-\d{6}$' } | ForEach-Object { $_.Group[0].FullName }
  # What somebody saw on a real desk, written down by hand in the same shape. It stays beside what the Sandbox shows.
  $From = @($From) + @(Get-ChildItem "$Lab/builders/rig/ledger-desk" -Directory -ErrorAction Ignore | ForEach-Object FullName | Where-Object { Test-Path "$_/ledger.json" }) | Where-Object { $_ } }
if (-not $From) { throw 'No shell-ledger run has left a ledger.json yet' }
New-Item -ItemType Directory -Force "$To/shots" | Out-Null
# Who puts it right. "nobody" is for what Omarchy asks and Windows need not answer.
$owners = Get-Content "$PSScriptRoot/ledger-owners.json" -Raw | ConvertFrom-Json
$order = 'errors', 'wrong', 'not seen', 'not there', 'empty', 'not run', 'works'; $runs = @(); $n = 0
$items = foreach ($d in $From) {
  $l = Get-Content "$d/ledger.json" -Raw | ConvertFrom-Json; $name = Split-Path $d -Leaf; $r = if (Test-Path "$d/result.json") { Get-Content "$d/result.json" -Raw | ConvertFrom-Json }
  $runs += [ordered]@{ run = $name; kit = $l.kit; items = @($l.items).Count; finished = [bool]$r -or $l.scenario -eq 'real-desk' }
  # Somebody who looked at the pictures knows better than the walk: eye.json in the run's folder, a list of item, action, verdict, why.
  $eyes = @(if (Test-Path "$d/eye.json") { Get-Content "$d/eye.json" -Raw | ConvertFrom-Json })
  foreach ($i in $l.items) {
    foreach ($y in $eyes) { if ($y.item -eq $i.item -and $y.action -eq $i.action) { $i.verdict = $y.verdict; $i.why = "$($y.why)$(if ($i.shot) { ' (seen in the picture)' })" } }
    if ($i.shot -and (Test-Path "$d/$($i.shot).png")) { New-Item -ItemType Directory -Force "$To/shots/$($l.scenario)" | Out-Null; Copy-Item "$d/$($i.shot).png" "$To/shots/$($l.scenario)" -Force; $i.shot = "shots/$($l.scenario)/$($i.shot).png" } else { $i.shot = '' }
    $o = if ($i.verdict -notin 'works', 'not run', 'not seen') { $owners | Where-Object { $i.item -match $_.item -and $i.action -match $_.action } | Select-Object -First 1 }; $i | Add-Member owner ([string]$o.owner); if ($o) { $i.why = "$($i.why). $($o.note)" }
    # Where a person gets at it, and what it is.
    $where, $what = switch -Regex ("$($i.item)") { '^at rest$' { 'nobody touches anything'; $i.action; break } '^key (.*)' { "Super = Win, $($Matches[1])"; $i.action; break } '^menu (.*)' { "menu, $($Matches[1])"; $(if ($i.action -eq 'opens') { "the menu $($Matches[1])" } else { $i.action }); break } default { $(if ($l.scenario -eq 'real-desk') { "real desk, $($name -replace '^.*-(\d\d)(\d\d)\d\d$', '$1:$2')" } elseif ($l.scenario -like '*-bar') { "bar, $($i.action)" } else { $i.action }); $i.item } }
    $i | Add-Member run $name -PassThru | Add-Member n ($n++) -PassThru | Add-Member where $where -PassThru | Add-Member what $what -PassThru
  }
}
# On a real desk a thing gets put right and is seen again: the newest look at it counts.
$last = @{}; foreach ($i in $items | Where-Object run -Like 'real-desk-*' | Sort-Object run) { if ($last[$i.item] -and $last[$i.item].run -ne $i.run -and $last[$i.item].verdict -ne $i.verdict) { $i.why = "$($i.why). At $($last[$i.item].where -replace '^real desk, ') it was $($last[$i.item].verdict)" }; $last[$i.item] = $i }
$items = @($items | Where-Object { $_.run -notlike 'real-desk-*' -or $last[$_.item].run -eq $_.run })
$items = @($items | Sort-Object { $order.IndexOf($_.verdict) }, { [bool]$_.sandbox }, n)
$count = $order | ForEach-Object { $v = $_; $c = @($items | Where-Object verdict -EQ $v).Count; if ($c) { "$c $v" } }
[IO.File]::WriteAllText("$To/ledger.json", (ConvertTo-Json ([ordered]@{ made = (Get-Date -Format s); runs = $runs; count = $count -join ', '; items = $items }) -Depth 8))
# The same for reading as text, the newest run first and the worst first in each.
$cell = { param($t) ([string]$t -replace '\s+', ' ' -replace '\|', '\|').Trim() }; $cut = { param($t) $t = [string]$t; if ($t.Length -gt 400) { $t.Substring(0, 400) + ' ...' } else { $t } }
$left = @($items | Where-Object { $_.verdict -eq 'not there' -and $_.item -like 'menu *' }); $calm = @($items | Where-Object { $_.owner -eq 'nobody' }); $rank = @{}; $runs.run | Sort-Object { $_ -replace '^.*-(\d{4}-\d{6})$', '$1' } -Descending | ForEach-Object { $rank[$_] = $rank.Count }
$tick = '`'
$md = @('# What works in Omarchy''s shell on Windows', '', "$($count -join ', '). Made $(Get-Date -Format 'yyyy-MM-dd HH:mm') by ${tick}ledger-table.ps1${tick} from $(($runs | Sort-Object { $rank[$_.run] } | ForEach-Object { "${tick}$($_.run)${tick}$(if (-not $_.finished) { ' (cut short)' })" }) -join ', '), newest first. The verdicts are a program's first reading, except where it says `"real desk`": those are what somebody saw there, or `"seen in the picture`": there somebody checked. ${tick}[Sandbox: ...]${tick} means that the test machine can't show it properly. Exit codes and what the shell logged are in ${tick}ledger.json${tick}, the pictures side by side in ${tick}ledger.html${tick}.", '', '| item | where it is reached | verdict | whose | why | picture |', '|---|---|---|---|---|---|')
$md += $items | Where-Object { $_ -notin $left -and $_ -notin $calm } | Sort-Object { $rank[$_.run] }, { $order.IndexOf($_.verdict) }, { [bool]$_.sandbox }, n | ForEach-Object { "| $(& $cell $_.what) | $(& $cell $_.where) | $($_.verdict) | $($_.owner) | $(& $cell (& $cut $_.why))$(if ($_.sandbox) { " [Sandbox: $(& $cell $_.sandbox)]" }) | $(if ($_.shot) { "[picture]($($_.shot))" }) |" }
if ($calm) { $md += '', "## What the shell asks and Windows need not answer ($($calm.Count))", '', 'The shell tried each missing program once and never again: one that cannot start leaves no exit, and Omarchy tries again only after an exit. So leave them missing. A stand-in that ends at once would be started over and over, some every second.', '', '| what it asks | how that ends | what it is for |', '|---|---|---|'; $md += $calm | ForEach-Object { $s = [string]$_.why; $k = $s.IndexOf('. '); "| $(& $cell $_.what) | $(& $cell $s.Substring(0, $k)) | $(& $cell $s.Substring($k + 2)) |" } }
if ($left) { $md += '', "## Entries of Omarchy's menu that Windows leaves out ($($left.Count))", '', '| entry | in the menu | what it runs in Omarchy |', '|---|---|---|'; $md += $left | ForEach-Object { "| $(& $cell $_.what) | $(& $cell ($_.where -replace '^menu, ')) | $(& $cell (& $cut ($_.behind -join '; '))) |" } }
[IO.File]::WriteAllLines("$To/README.md", [string[]]$md)
$e = { param($t) [Net.WebUtility]::HtmlEncode([string]$t) }
$row = { param($i)
  $more = @(); if ($i.behind) { $more += "<b>behind it</b> $(& $e (@($i.behind) -join '; '))" }; if ($i.exits) { $more += "<b>exit codes</b> $(& $e (@($i.exits) -join '; '))" }; if ($i.missing) { $more += "<b>no such command</b> $(& $e (@($i.missing) -join '; '))" }
  if ($i.shows) { $more += "<b>shows</b> $(& $e (& $cut (@($i.shows) -join ' | ')))" }; if ($i.log) { $more += "<b>the shell said</b><br>$((@($i.log) | ForEach-Object { & $e $_ }) -join '<br>')" }
  "<tr class='$($i.verdict -replace ' ', '-')'><td>$(& $e $i.verdict)$(if ($i.sandbox) { "<small>the Sandbox: $(& $e $i.sandbox)</small>" })</td><td>$(& $e $i.item)<small>$(& $e $i.action)</small></td><td>$(& $e $i.why)$(if ($more) { "<details><summary>more</summary>$($more -join '<br>')</details>" })</td><td>$(if ($i.shot) { "<a href='$(& $e $i.shot)'><img loading='lazy' src='$(& $e $i.shot)'></a>" })</td></tr>" }
$html = @"
<!doctype html><meta charset="utf-8"><title>What works in Omarchy's shell on Windows</title>
<style>body{font:14px/1.45 system-ui;margin:24px;background:#1a1b26;color:#c0caf5}table{border-collapse:collapse;width:100%}td,th{border-top:1px solid #33384f;padding:6px 10px;text-align:left;vertical-align:top}td:first-child{white-space:nowrap;font-weight:600}td:nth-child(2){min-width:200px}small{display:block;color:#8a93b8;font-weight:400;white-space:normal;max-width:240px}img{width:300px;display:block}details{color:#8a93b8;overflow-wrap:anywhere}.errors td:first-child{color:#f7768e}.wrong td:first-child{color:#ff9e64}.not-there td:first-child{color:#e0af68}.empty td:first-child{color:#bb9af7}.works td:first-child{color:#9ece6a}a{color:#7aa2f7}</style>
<h1>What works in Omarchy's shell on Windows</h1>
<p>$(& $e ($count -join ', ')). Made $(Get-Date -Format 'yyyy-MM-dd HH:mm') from $(& $e (($runs | ForEach-Object { "$($_.run) (kit $($_.kit)$(if (-not $_.finished) { ', cut short' }))" }) -join ', ')). The verdicts are a first reading by a program; the pictures are there for yours. Where it says "the Sandbox", the test machine can't show the thing properly, so look on a real desk.</p>
<table><tr><th>verdict<th>what<th>why<th>picture</tr>
$(($items | Where-Object { $_ -notin $left } | ForEach-Object { & $row $_ }) -join "`n")
</table>
<h2>Entries of Omarchy's menu that Windows leaves out ($($left.Count))</h2><details><summary>the list</summary><table>
$(($left | ForEach-Object { & $row $_ }) -join "`n")
</table></details>
"@
[IO.File]::WriteAllText("$To/ledger.html", $html)
$count -join ', '
$items | Where-Object { $_.verdict -notin 'works', 'not run' -and $_ -notin $left } | ForEach-Object { "{0,-9} {1} | {2} | {3}{4}" -f $_.verdict, $_.item, $_.action, (& $cut $_.why), $(if ($_.sandbox) { " [Sandbox: $($_.sandbox)]" }) }
if ($left) { "and $($left.Count) entries of Omarchy's menu that Windows leaves out" }
"$To/README.md"
