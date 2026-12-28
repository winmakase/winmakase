# Whether the virus scanner of an ordinary PC leaves every file of a kit alone. On 2026-12-25 Windows' own took a program of ours at its first start on one, after nine runs of the
# same file elsewhere had said nothing: only a PC with a network asks Microsoft's cloud, and that is who called it a trojan.
# Whoever looks after the PC starts it, in a PowerShell with administrator's rights, as only that one may ask whether the cloud answers:
#   tests/real/defender.ps1 -Zip <the kit's zip> -Out <LAB>/out/real/<the first 16 of its SHA-256>/defender/<month, day>-<time> -By <who>
# It takes 18 minutes. It writes one harmless test file first, by which everybody can see that the scanner looks, so WINDOWS WILL SHOW ONE WARNING, for "EICAR". Nothing of ours is sent
# anywhere by this script. Windows itself may send a program that it doesn't know to Microsoft, as on every PC with the usual settings; the result says how that is set. It changes no setting.
param([Parameter(Mandatory)][string]$Zip, [Parameter(Mandatory)][string]$Out, [string]$Place = 'lane1-desk', [string]$By = '', [double]$Minutes = 15)
$ErrorActionPreference = 'Stop'; . "$PSScriptRoot/result.ps1"
$began = Get-Date; $Zip = (Resolve-Path $Zip).Path; $checks = New-Object Collections.ArrayList; $none = @()
function Check([string]$Name, $Pass, $Value = '') { [void]$checks.Add([ordered]@{ name = $Name; pass = [bool]$Pass; value = "$Value" }); "$(Get-Date -Format HH:mm:ss) $(if ($Pass) { 'PASS' } else { 'FAIL' }) $($Name): $Value" | Out-Host }
$scanner = "$env:ProgramFiles\Windows Defender\MpCmdRun.exe"
# In a folder where a person has what they download. Everything lies in one of ours, and goes at the end.
$root = Join-Path $env:USERPROFILE "Downloads\winmakase-defender-$(Get-Date -Format MMdd-HHmmss)"; $app = "$root\winmakase"; $test = "$root\a-test-of-the-scanner\eicar.com"
[void][IO.Directory]::CreateDirectory($app); [void][IO.Directory]::CreateDirectory((Split-Path $test))

# ---- The ground: a scanner that looks, and a cloud that answers ----
$now = Get-MpComputerStatus; $set = Get-MpPreference
$said = "engine $($now.AMEngineVersion), definitions $($now.AntivirusSignatureVersion) of $($now.AntivirusSignatureLastUpdated); cloud $($set.MAPSReporting) (0 is off), level $($set.CloudBlockLevel), at first sight $(if ($set.DisableBlockAtFirstSeen) { 'off' } else { 'on' }), sends unknown programs $($set.SubmitSamplesConsent) (0 asks, 1 the safe ones, 2 never, 3 all); Smart App Control $($now.SmartAppControlState)"
if (-not $now.RealTimeProtectionEnabled) { $none += 'the scanner is off' }; if (-not $set.MAPSReporting -or $set.DisableBlockAtFirstSeen) { $none += 'it does not ask the cloud' }
$answer = (& $scanner -ValidateMapsConnection 2>&1 | Out-String).Trim() -replace '\s+', ' '; if ($LASTEXITCODE) { $none += 'the cloud does not answer: ' + ($answer -replace '^.*(ValidateMapsConnection [^)]*\)).*$', '$1') }
"$(Get-Date -Format HH:mm:ss) $said" | Out-Host
# What it has found below a folder since this began.
function Found([string]$Below) { @(Get-MpThreatDetection | Where-Object { $_.InitialDetectionTime -ge $began -or $_.LastThreatStatusChangeTime -ge $began } | ForEach-Object { $d = $_; foreach ($r in $d.Resources) { if ($r -match [regex]::Escape($Below)) { "$((Get-MpThreat -ThreatID $d.ThreatID -ErrorAction SilentlyContinue).ThreatName) in $($r -replace '^\w+:_?')" } } } | Sort-Object -Unique) }
# The text that every scanner has agreed to report, and that does nothing. In two halves, so that nobody reports this script.
try { [IO.File]::WriteAllText($test, 'X5O!P%@AP[4\PZX54(P^)7CC)7}$' + 'EICAR-STANDARD-ANTIVIRUS-TEST-FILE!$H+H*'); [void][IO.File]::ReadAllText($test) } catch { "the test file can't be read, as it should be: $($_.Exception.InnerException.Message)" | Out-Host }
$w = [Diagnostics.Stopwatch]::StartNew(); while (-not ($eicar = @(Found (Split-Path $test))) -and $w.Elapsed.TotalSeconds -lt 90) { Start-Sleep 2 }
if (-not $eicar) { $none += 'it said nothing about a file that every scanner reports, so its silence about ours would say nothing' }
Check 'it reports the test file that it has to report, which is no find' $eicar "$eicar after $([int]$w.Elapsed.TotalSeconds) s"

# ---- The kit as somebody gets it: from the internet, by the mark that a browser puts on the zip and Explorer on what comes out ----
# Set-Content can write that mark too, but failed on 8 of 4085 files: "Stream was not readable".
Add-Type -Namespace Win -Name File -MemberDefinition '[DllImport("kernel32", CharSet = CharSet.Unicode, SetLastError = true)] public static extern Microsoft.Win32.SafeHandles.SafeFileHandle CreateFileW(string name, uint access, uint share, IntPtr security, uint how, uint flags, IntPtr like);'
$mark = [Text.Encoding]::ASCII.GetBytes("[ZoneTransfer]`r`nZoneId=3`r`nHostUrl=about:internet`r`n")
function Mark([string]$File) {
  $h = [Win.File]::CreateFileW("\\?\$($File.Replace('/', '\')):Zone.Identifier", 0x40000000, 0, [IntPtr]::Zero, 2, 0, [IntPtr]::Zero)
  if ($h.IsInvalid) { throw "no mark on it, Windows says $([Runtime.InteropServices.Marshal]::GetLastWin32Error())" }; $s = New-Object IO.FileStream $h, 'Write'; try { $s.Write($mark, 0, $mark.Length) } finally { $s.Dispose() }
}
$copy = "$root\$(Split-Path $Zip -Leaf)"; Copy-Item -LiteralPath $Zip $copy; Mark $copy
Add-Type -AssemblyName System.IO.Compression.FileSystem; $z = [IO.Compression.ZipFile]::OpenRead($copy); $lost = @{}; $files = 0
try {
  foreach ($e in $z.Entries | Where-Object Name) {
    $f = Join-Path $app $e.FullName; [void][IO.Directory]::CreateDirectory((Split-Path $f)); $files++
    try { [IO.Compression.ZipFileExtensions]::ExtractToFile($e, $f); Mark $f } catch { $lost[$e.FullName] = "$($_.Exception.Message)" }
  }
} finally { $z.Dispose() }
Check 'every file came out of the zip' ($files -and -not $lost.Count) "$files files$(foreach ($k in $lost.Keys) { "; $($k): $($lost[$k])" })"
# Which files are not what the kit's own list says.
function Changed { foreach ($l in [IO.File]::ReadAllLines("$app\files.sha256")) { $f = Join-Path $app $l.Substring(66); $h = try { (Get-FileHash -LiteralPath $f).Hash } catch { "gone: $($_.Exception.Message)" }; if ($h -ne $l.Substring(0, 64)) { "$($l.Substring(66)) $(if ($h -notmatch '^[0-9A-F]{64}$') { $h } else { 'has other content' })" } } }

# ---- Every program once. What setup does with the commands' program is done as well: a name for each command ----
$tried = 0
# Says nothing when it started. Not Start-Process, which takes the name of one of them, [.exe, for a pattern.
function Try-It([string]$File, [string]$Words = '--version') {
  $script:tried++
  try {
    $i = New-Object Diagnostics.ProcessStartInfo $File, $Words; $i.UseShellExecute = $false; $i.CreateNoWindow = $true; $i.WorkingDirectory = $root; $i.RedirectStandardInput = $i.RedirectStandardOutput = $i.RedirectStandardError = $true
    $p = [Diagnostics.Process]::Start($i); $p.StandardInput.Close(); $p.BeginOutputReadLine(); $p.BeginErrorReadLine(); if (-not $p.WaitForExit(20000)) { $p.Kill(); [void]$p.WaitForExit(5000) }
  } catch { "$($File.Substring($app.Length + 1)): $($_.Exception.Message)" }
}
$ours = [ordered]@{ 'winmakase.exe' = 'version'; 'launcher\winmakase.exe' = 'version'; 'hypr\winmakase-hypr.exe' = '--help'; 'hypr\hyprctl.exe' = '--help'; 'cmds\winmakase-omarchy.exe' = "install `"$app\cmds`""; 'tools\fc-match.exe' = 'monospace' }
$refused = @(foreach ($k in $ours.Keys) { Try-It "$app\$k" $ours[$k] })
# The keeper's shows a message when it is started by hand, and stays until somebody closes that. Its window goes with it.
$refused += @(Try-It "$app\winmakase-session.exe" ''); foreach ($f in Get-ChildItem "$app\qs\bin\*.exe", "$app\git\usr\bin\*.exe") { $refused += @(Try-It $f.FullName) }
$names = @(Get-ChildItem "$app\cmds\*.exe" | ForEach-Object Name); foreach ($n in 'omarchy-menu.exe', 'omarchy-theme-list.exe', 'omarchy-shell.exe') { $refused += @(Try-It "$app\cmds\$n" '--help') }
Check 'every program starts' (-not $refused.Count -and $names.Count -gt 100) "$tried started, $($names.Count) names for the commands$(if ($refused) { "; $($refused -join '; ')" })"

# ---- It is asked outright, and then left alone for a while: a word from the cloud may come late ----
foreach ($what in $app, $copy) {
  $w.Restart(); $scan = (& $scanner -Scan -ScanType 3 -File $what -DisableRemediation 2>&1 | Out-String).Trim() -replace '\s+', ' '; $code = $LASTEXITCODE
  Check "asked to look at $(if ($what -eq $app) { 'the folder' } else { 'the zip' }), it finds nothing" ($code -eq 0) "exit $code after $([int]$w.Elapsed.TotalSeconds) s: $($scan.Substring([math]::Max(0, $scan.Length - 200)))"
}
$until = $began.AddMinutes($Minutes + 3); while ((Get-Date) -lt $until -and -not @(Found $app)) { Start-Sleep 5 }
$bad = @(Changed); Check 'every file is there and as it was packed' (-not $bad.Count) "$files files$(if ($bad) { "; $($bad -join '; ')" })"
$gone = @($names | Where-Object { -not (Test-Path "$app\cmds\$_") }); Check 'and so is every name of a command' (-not $gone.Count) ($gone -join ' ')
$hits = @(Found $root | Where-Object { $_ -notmatch [regex]::Escape((Split-Path $test)) }); Check 'it has said nothing about anything of the kit' (-not $hits.Count) ($hits -join '; ')

$result = Write-Real -Out $Out -Zip $Zip -Place $Place -Checks $checks -None ($none -join '; ') -Seconds ([int]((Get-Date) - $began).TotalSeconds) -Script $PSCommandPath -By $By
Add-Content "$Out/run.txt" "NOTE the scanner: $said; definitions at the end $((Get-MpComputerStatus).AntivirusSignatureVersion)", "NOTE the cloud: $answer", "NOTE the test file, which is no find: $eicar"
# Only what this script has put there, and only here.
try { [IO.Directory]::Delete($root, $true) } catch { "$root is still there: $($_.Exception.Message)" | Out-Host }
Get-Content "$Out/run.txt" | Out-Host; exit $result
