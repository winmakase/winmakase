# Inspect the destination's actual parameter declarations without invoking it.
function Test-ReleaseJudge([string]$Path) {
    if (!(Test-Path -LiteralPath $Path -PathType Leaf)) { return $false }
    $errors = $null
    $tree = [System.Management.Automation.Language.Parser]::ParseFile($Path, [ref]$null, [ref]$errors)
    if ($errors.Count -or !$tree.ParamBlock) { return $false }
    $names = foreach ($p in $tree.ParamBlock.Parameters) { $p.Name.VariablePath.UserPath }
    return 'Release2' -in $names -and 'Fixtures' -in $names -and 'Lanes' -in $names
}

# The ordinary gate owns the verdict, retries, isolation flags and ticket processes.
# The kit supplies the rows. The ticket list supplies only order and machines.
function Get-ReleaseTickets($Entries, [string]$OrderFile = "$PSScriptRoot/release2.psd1") {
    $order = Import-PowerShellDataFile -LiteralPath $OrderFile
    $plan = @{}
    $counts = @{}
    foreach ($e in $Entries) {
        if ($e.can.Count -and $e.times) {
            if ($counts.ContainsKey($e.name)) { throw "Ambiguous release row $($e.name)" }
            $counts[$e.name] = $e
        }
    }
    $asked = @{}
    foreach ($lane in $order.Keys) {
        $plan[$lane] = @(foreach ($ticket in $order[$lane]) {
            $names = @($ticket.Split(' ') | Where-Object { $counts.ContainsKey($_) })
            if (!$names.Count) { continue }
            $seen = @{}
            foreach ($name in $names) {
                $e = $counts[$name]
                if ($lane -notin $e.can -or $seen[$name]) { throw "Invalid release ticket on ${lane}: $ticket" }
                if ($names.Count -gt 1 -and ($e.alone -or $e.person -or $e.loaded)) { throw "$name needs its own ticket" }
                $seen[$name] = $true
                $asked[$name] = 1 + [int]$asked[$name]
            }
            $names -join ' '
        })
    }
    foreach ($e in $counts.Values) {
        if ($asked[$e.name] -ne $e.times) { throw "Release list asks $($asked[$e.name]) of $($e.times) for $($e.name)" }
    }
    $plan
}

# Reconstruct the remaining tickets from the receipts, including after -Resume.
# Each successful run or reservation consumes one occurrence on its own lane.
# A setup miss consumes none. Once the ordinary gate stops asking, so do we.
function Get-RemainingReleaseTickets($Tickets, $Rows, $InFlight, [string]$Lane) {
    $pending = @{}
    $remaining = @{}
    foreach ($t in $InFlight) {
        if ($t.lane -ne $Lane) { continue }
        foreach ($job in $t.jobs) { $pending[$job.name] = 1 + [int]$pending[$job.name] }
    }
    foreach ($row in $Rows) {
        if (!$row.lacks) { continue }
        $name = $row.entry.name
        $remaining[$name] = $row.entry
        foreach ($run in $row.runs) {
            if ($run.state -eq 'green' -and $run.lane -eq $Lane) { $pending[$name] = 1 + [int]$pending[$name] }
        }
    }
    foreach ($ticket in $Tickets[$Lane]) {
        $jobs = foreach ($name in $ticket.Split(' ')) {
            if (!$remaining[$name]) { continue }
            if ($pending[$name]) { $pending[$name]--; continue }
            $remaining[$name]
        }
        if ($jobs) { [pscustomobject]@{ jobs = @($jobs) } }
    }
}

function Next-ReleaseTicket($Tickets, $Rows, $InFlight, [string]$Lane) {
    $next = Get-RemainingReleaseTickets $Tickets $Rows $InFlight $Lane | Select-Object -First 1
    if ($next) { $next.jobs }
}

# A rehearsal has no gate ID. Its two receipts can open a slot but never fill a row.
function Assert-ReleaseFixtures($Lab, $Proof, $Judge) {
    if ($Proof.commit -notmatch '^[0-9a-f]{40}$' -or $Proof.zip -notmatch '^[0-9a-f]{64}$') { throw 'Invalid fixture record' }
    if ($Proof.commit -ne $Judge) {
        git -C $Lab diff --quiet $Proof.commit $Judge -- ':/tests'
        if ($LASTEXITCODE) { throw 'Tests differ from rehearsal. Run release2-fixtures.ps1 with the release judge.' }
    }
    foreach ($fixture in Get-ReleaseFixtures) {
        $id = $Proof.runs.($fixture.name)
        if ($id -notmatch "^$($fixture.name)-\d{4}-\d{6}$") { throw "Missing rehearsal for $($fixture.name)" }
        $r = Get-Content -LiteralPath "$Lab/out/$id/result.json" -Raw -ErrorAction Stop | ConvertFrom-Json
        if ($r.scenario -ne $fixture.name -or $r.host.place -ne $fixture.lane -or $r.host.person -ne $fixture.person -or
            !$r.host.cold -or $r.host.loaded -or $r.host.gate -or $r.host.with.Count -or $r.ran.from.commit -ne $Proof.commit -or
            $r.ran.from.loose.Count -or "$($r.kit.zip)".Split(' ')[0] -ne $Proof.zip -or !$r.pass -or $r.notResult) {
            throw "Wrong or unsuccessful fixture receipt $id"
        }
        foreach ($check in $fixture.checks) {
            if (!@($r.checks | Where-Object { $_.name -eq $check -and $_.pass }).Count) { throw "$id did not show $check" }
        }
    }
}

function Get-ReleaseFixtures {
    @{ name = 'noren-hypr-dialogs'; lane = 'vm'; person = $false; checks = @(
        'set-up: the size-limited window maximised itself after two offers'
        'a size-limited tile that maximises itself after two offers comes back to its small size'
    ) }
    @{ name = 'noren-hypr-copy'; lane = 'vm3'; person = $true; checks = @(
        'set-up: Explorer showed the transfer as a separate client'
        'the transfer floats'
        'the large file arrived intact'
    ) }
}
