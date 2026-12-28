# Which virtual machine the files in a folder are about. A mistake here renames or ends the wrong one.  powershell -File tests/sandbox/host/machine-test.ps1
$ErrorActionPreference = 'Stop'; $bad = 0; $file = "$PSScriptRoot\machine.ps1"
$all = [Management.Automation.Language.Parser]::ParseFile($file, [ref]$null, [ref]$null); Invoke-Expression $all.Find({ param($a) $a -is [Management.Automation.Language.FunctionDefinitionAst] -and $a.Name -eq 'Home-Of' }, $true).Extent.Text
$cases = @(
  @('D:\vm\winmakase-rig\agent', 'D:/vm/winmakase-rig'), @('D:/vm/winmakase-rig2/agent', 'D:/vm/winmakase-rig2'), @('d:\VM\winmakase-rig2\agent', 'D:/vm/winmakase-rig2'),
  @('D:\vm\winmakase-rig2\agent-try', 'D:/vm/winmakase-rig2'), # a file that is only being tried
  @('D:\vm\winmakase-rig2', ''), @('D:\vm\winmakase-rig22\agent', ''), @('D:\vm\winmakase-rig-until-1224\agent', ''), @('D:\vm\winmakase-rig2\agent\old', ''), @('C:\temp', ''), @('D:\vm\winmakase-sandbox\agent', ''), @('', ''))
foreach ($c in $cases) { $is = try { Home-Of $c[0] } catch { '' }; if ($is -ne $c[1]) { $bad++; "RED   from '$($c[0])' it is about '$is', and it should be '$($c[1])'" } }
$said = try { . $file; 'loaded' } catch { "$_" }; if ($said -notmatch 'has to lie in its folder') { $bad++; "RED   from here, where no machine is, it said '$said'" }
if ($bad) { "$bad not so"; exit 1 }; "whose machine it is: $($cases.Count + 1) cases as they should be"
