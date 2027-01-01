#Requires -Version 7
# Use a saved gate.json from 16 or 17. No brokers, tickets on disk or guests.
param([Parameter(Mandatory)][string]$GateFile)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/release2.ps1"
if (!(Test-ReleaseJudge "$PSScriptRoot/../gate.ps1")) { throw 'The release runner was rejected' }
# A valid script without the release parameters must never receive those switches.
if (Test-ReleaseJudge "$PSScriptRoot/../release2-fixtures.ps1") { throw 'A judge without release parameters was accepted' }
$entries = (Get-Content -LiteralPath $GateFile -Raw | ConvertFrom-Json).entries
$plan = Get-ReleaseTickets $entries
foreach ($name in 'step4-stop-room','step4-pointer-back') {
    $lane = if ($name -eq 'step4-stop-room') { 'vm' } else { 'vm5' }
    if (($name -in $entries.name) -ne ($name -in $plan[$lane])) { throw "Wrong release list for $name" }
}
$extra = [pscustomobject]@{ name = 'new-unplaced-check'; can = @('vm'); times = 1 }
$blocked = $false
try { $null = Get-ReleaseTickets ($entries + $extra) } catch { $blocked = $_ -like '*new-unplaced-check*' }
if (!$blocked) { throw 'A new gate row went missing without notice' }
$rows = foreach ($e in $entries) {
    if ($e.can.Count) { [pscustomobject]@{ entry = $e; runs = @(); lacks = $e.times } }
}
function Record-Pass($Job, $Lane) {
    $row = $rows | Where-Object { $_.entry.name -eq $Job.name }
    if (!$row.lacks) { throw "Duplicate $($Job.name)" }
    $row.runs += @{ lane = $Lane; state = 'green' }
    $row.lacks--
}

# One completed upgrade cannot satisfy the other lane. Repeated sign-ins
# still need a second ticket in the queue while the first is running.
$expected = @{
    vm = @('install-over', 'session-rough', 'install-ordinary-150')
    vm3 = @('session-restart', 'session-restart', 'session-restart', 'install-over')
    vm5 = @('install-fresh', 'shell session-plugins')
}
foreach ($lane in 'vm','vm3','vm5','lane2') {
    $i = 0
    $jobs = @(Next-ReleaseTicket $plan $rows @() $lane)
    while ($jobs.Count) {
        $names = $jobs.name -join ' '
        if ($i -lt $expected[$lane].Count -and $names -ne $expected[$lane][$i]) { throw "Wrong opening on ${lane}: $names" }
        if ($i -ge $plan[$lane].Count) { throw "Repeated ticket on $lane" }
        $queued = @(Next-ReleaseTicket $plan $rows @(@{ lane = $lane; jobs = $jobs }) $lane)
        foreach ($job in $jobs) { Record-Pass $job $lane }
        $resume = @(Next-ReleaseTicket $plan $rows @() $lane)
        if (($resume.name -join ' ') -ne ($queued.name -join ' ')) { throw "Queue disagrees with resume after $names" }
        $i++
        $jobs = $queued
    }
}
if (@($rows | Where-Object lacks).Count) { throw 'Unserved rows' }
foreach ($lane in $plan.Keys) {
    if (@(Get-RemainingReleaseTickets $plan $rows @() $lane).Count) { throw "A finished lane still appears in the plan on $lane" }
}

# A setup miss in a shared ticket must retry just the missing scenario.
$settings = $rows | Where-Object { $_.entry.name -eq 'cmds-settings' }
$settings.runs = @(@{ lane = 'vm3'; state = 'no result' })
$settings.lacks = 1
$preview = @(Get-RemainingReleaseTickets $plan $rows @() 'vm3')
if ($preview.Count -ne 1 -or ($preview[0].jobs.name -join ' ') -ne 'cmds-settings') { throw 'Preview repeated finished work' }
$retry = @(Next-ReleaseTicket $plan $rows @() 'vm3')
if (($retry.name -join ' ') -ne 'cmds-settings') { throw 'Partial retry lost or repeated panels' }
$settings.lacks = 0
if (@(Next-ReleaseTicket $plan $rows @() 'vm3').Count) { throw 'Retried after verdict' }

$settings.entry.times++
$refused = $false
try { $null = Get-ReleaseTickets $entries } catch { $refused = $_ -like '*cmds-settings*' }
if (!$refused) { throw 'An unscheduled repeat went unnoticed' }
'Release 2 ticket coverage, staging and resume agree'
