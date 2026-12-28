# Who was at a PC last, a person or the lane's own window. A mistake here lets the lane wait ten minutes for itself, or open a Sandbox in front of somebody.  pwsh -File tests/sandbox/host/desk-test.ps1
$ErrorActionPreference = 'Stop'; $bad = 0; $n = 0; $QuietMinutes = 10
$all = [Management.Automation.Language.Parser]::ParseFile("$PSScriptRoot/desk.ps1", [ref]$null, [ref]$null)
foreach ($f in 'Quiet', 'Ours-For') { Invoke-Expression $all.Find({ param($a) $a -is [Management.Automation.Language.FunctionDefinitionAst] -and $a.Name -eq $f }, $true).Extent.Text }
Add-Type 'using System; public static class Here { public static DateTime Last; public static double Quiet() { return (DateTime.UtcNow - Last).TotalSeconds; } }'
function So([string]$What, [bool]$Is) { $script:n++; if (-not $Is) { $script:bad++; "RED   $What, and it says $([math]::Round((Quiet), 1)) s" } }
function Input-Now { [Here]::Last = [DateTime]::UtcNow; Start-Sleep -Milliseconds 150 <# so that it lies before the next time of our own #> }
[Here]::Last = [DateTime]::UtcNow.AddMinutes(-30); $ours = @(); $before = $null; Ours-For 40; Input-Now; So 'our window comes, and that is nobody' ((Quiet) -gt 1700)
# port-kvm on lane2, 25 December, 16:01: the display goes and comes three times, and the last input was at the second.
foreach ($i in 1..6) { Ours-For 15 }; So 'and it stays nobody, however often our window comes and goes after it' ((Quiet) -gt 1700)
$ours = @(@{ from = [DateTime]::UtcNow.AddSeconds(-20); until = [DateTime]::UtcNow.AddSeconds(-5) }); Input-Now; So 'a hand after that is somebody' ((Quiet) -lt 5); Ours-For 15; Input-Now; So 'and stays so when our window comes behind it' ((Quiet) -lt 5)
$ours = @(@{ from = [DateTime]::UtcNow.AddMinutes(-20); until = [DateTime]::UtcNow.AddMinutes(-19) }) * 50; Ours-For 15; So 'what is older than the quiet minutes is forgotten' ($ours.Count -eq 1)
# A mouse on a desk, and hands, as desk.ps1's own judge takes them. Each look gives it the time, the time of the last input, the pointer, the mice's reports and a button. The first is what lane1's mouse did on 26 December at 01:35.
$code = $all.Find({ param($a) $a -is [Management.Automation.Language.StringConstantExpressionAst] -and $a.Value -match 'class Hands' }, $true).Value; Add-Type $code.Replace('static class Here', 'static class Real').Replace('static Here()', 'static Real()')
function Fed([string]$What, [int]$Quiet, [bool]$Hand, [object[]]$Looks) {
  $script:n++; $h = [Hands]::new(1000, 500, 500); $tick = 1000; $x = 500; $there = $false; $end = 0; $now = 400000; $most = 0
  foreach ($l in $Looks) { $now += $l.after; if ($l.input) { $tick = $now }; $x += [int]$l.move; $there = $h.Look($now, $tick, $x, 500, [int]$l.reports, [bool]$l.button); $s = [int](($now - $h.Last($tick)) / 1000); if ($l.input) { $most = [math]::Max($most, $s) }; if ($there) { break } }
  if ($s -lt $Quiet -or $s -gt $Quiet + 2 -or $there -ne $Hand -or $most) { $script:bad++; "RED   $What, and it says $s s, somebody: $there, $most s at the input itself" }
}
$lone = @{ after = 40; input = 1; reports = 1 }; $rest = @(@{ after = 500 }, @{ after = 600 }); $pause = @{ after = 4900 }
Fed 'a mouse that reports once and stays is nobody' 400 $false (@($lone) + $rest); Fed 'nor twice, six seconds apart' 406 $false (@($lone) + $rest + $pause + $lone + $rest); Fed 'nor when its report is heard a look late' 400 $false (@(@{ after = 40; input = 1 }, @{ after = 40; reports = 1 }) + $rest)
Fed 'a key is somebody, as no mouse reports it' 1 $true (@(@{ after = 40; input = 1 }) + $rest); Fed 'and after a mouse that was nobody' 1 $true (@($lone) + $rest + @(@{ after = 40; input = 1 }) + $rest)
Fed 'a key in the same look as a lone report is somebody when it comes up' 0 $true @($lone, @{ after = 80; input = 1 }); Fed 'a button is somebody at once' 0 $true @(@{ after = 40; input = 1; reports = 1; button = 1 })
Fed 'a report that moves the pointer is somebody at once' 0 $true @(@{ after = 40; input = 1; reports = 1; move = 1 }); Fed 'and when the pointer goes a look later' 0 $true @($lone, @{ after = 40; move = 1 })
Fed 'a hand in a game that holds the pointer is somebody, by its second report' 0 $true @($lone, @{ after = 40; input = 1; reports = 1 }); Fed 'and when Windows gives both the same time' 0 $true @(@{ after = 40; input = 1; reports = 2 })
# Where the PC's own pointer goes, so that it doesn't lie over the lane's window. The first is lane2's screen and window.
function Lies([string]$What, [string]$At, [int[]]$Window, [object[]]$Screens) { $script:n++; $s = New-Object 'int[][]' $Screens.Count; foreach ($i in 0..($Screens.Count - 1)) { $s[$i] = [int[]]$Screens[$i] }; $is = "$([Real]::Beside($Window, $s))"; if ($is -ne $At) { $script:bad++; "RED   $($What): '$is', and it should be '$At'" } }
Lies 'beside the window, where most of the screen is free' '2120 720' (0, 0, 1936, 1121) @(, (0, 0, 2304, 1440)); Lies 'below it, where it is as wide as the screen' '960 1140' (0, 0, 1920, 1080) @(, (0, 0, 1920, 1200))
Lies 'on another screen, where one is free' '-600 881' (0, 0, 3840, 1600) @((0, 0, 3840, 1600), (-1200, -79, 0, 1841)); Lies 'nowhere, where it covers all there is' '' (-8, -8, 1928, 1088) @(, (0, 0, 1920, 1080))
foreach ($f in 'Pointer-Says') { Invoke-Expression $all.Find({ param($a) $a -is [Management.Automation.Language.FunctionDefinitionAst] -and $a.Name -eq $f }, $true).Extent.Text }
foreach ($c in @(0, 0, ''), @(9, 0, 'with this PC''s own pointer beside its window'), @(9, 2, 'with this PC''s own pointer over its window in 2 of 9 looks')) { $n++; $looks, $over, $says = $c; if ((Pointer-Says) -ne $says) { $bad++; "RED   what it says of $over in $($looks): '$(Pointer-Says)', and it should be '$says'" } }
if ($bad) { "$bad not so"; exit 1 }; "who was at a PC last, and where its pointer goes: $n cases as they should be"
