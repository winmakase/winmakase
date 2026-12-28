# Not in the gate, as its line there is "keys from lane1-desk". The rig's builder runs this before a change of tests/real/keys.ps1 goes out.
# What runs on a real PC's desktop as "keys from lane1-desk" (tests/real/keys.ps1), tried here first: with a window of somebody's in front.
# Its plain numbers for workspaces are right in a lane with one screen, and wrong on a PC with more: there each monitor has ten of its own, and Super+9 on the third goes to 29.
# Must have run: quickshell, winmakase-hypr
Start-Hypr | Out-Host; Check 'the shell answers' ((Start-Shell) -ge 0); $null = Steady-Strip
$zip = @(Get-Item C:\t\install\zip-next\*.zip)[0].FullName; $with = "-NoProfile -ExecutionPolicy Bypass -File C:\kit\rig\keys.ps1 -Zip $zip -Place here -By rig -Data C:\t -Signature rig -Out"
function Active { try { (Hyprctl activeworkspace).id } catch { 0 } }
function His { @([Desk]::Visible() | Where-Object Title -eq 'Character Map')[0] }
$his = Start-Process charmap.exe -PassThru; $ms = Until 20 { (Front).Title -eq 'Character Map' }; Check 'set-up: a window of his is in front' ($ms -ge 0) (Say-Front (Front)); Pause 2000 'it has its place'; $was = Active; $at = His
$p = Start-Process powershell.exe -PassThru -WindowStyle Hidden -ArgumentList "$with $Out\keys"; $null = $p.Handle; $null = Until 120 { $p.HasExited }; $said = Get-Content "$Out\keys\run.txt" -ErrorAction SilentlyContinue; $said | ForEach-Object { "  $_" } | Out-Host
Check 'every key does what it should' ($p.HasExited -and $p.ExitCode -eq 0 -and @($said -match '^PASS').Count -eq 12) "exit $($p.ExitCode), $(@($said -match '^PASS').Count) so; $(@($said -notmatch '^PASS') -join ' / ')"
$now = His; Check 'his window is there as before, on the workspace that was shown' ($now -and (Active) -eq $was -and "$($now.X),$($now.Y) $($now.W)x$($now.H)" -eq "$($at.X),$($at.Y) $($at.W)x$($at.H)") "workspace $(Active), was $was; $($now.X),$($now.Y) $($now.W)x$($now.H), was $($at.X),$($at.Y) $($at.W)x$($at.H)"
Check 'and nothing of it is written down' (@(Get-ChildItem "$Out\keys" -File | Where-Object { [IO.File]::ReadAllText($_.FullName) -match 'Character Map|charmap' }).Count -eq 0 -and $said) (@(Get-ChildItem "$Out\keys" -File).Name -join ' ')
Shot 'afterwards'
# A window of another program opens in the middle. No real key can be had here, but this stops it by the same way, and nothing may land in there. It opens while the script goes
# to and fro between its two workspaces and looks before every key. At its first key a window that comes is a red one, as it can't be told from a fault of ours.
Add-Type -ReferencedAssemblies System.Windows.Forms -OutputAssembly C:\t\another.exe -OutputType WindowsApplication -TypeDefinition 'using System.Windows.Forms; static class P { [System.STAThread] static void Main() { var f = new Form { Text = "another", Width = 500, Height = 300 }; f.Controls.Add(new TextBox { Dock = DockStyle.Top }); Application.Run(f); } }'
$p = Start-Process powershell.exe -PassThru -WindowStyle Hidden -ArgumentList "$with $Out\cut"; $null = $p.Handle; $ms = Until 60 { (Active) -eq 9 }; $ms = Until 20 { (Active) -eq 8 }; $pad = Start-Process C:\t\another.exe -PassThru; $null = Until 60 { $p.HasExited }; $r = Get-Content "$Out\cut\result.json" -Raw | ConvertFrom-Json
Get-Content "$Out\cut\run.txt" | ForEach-Object { "  $_" } | Out-Host
Check 'a window that is not ours comes in front: it stops, says the way back, and is no result' ($ms -ge 0 -and $p.ExitCode -eq 3 -and $r.notResult -match '^STOPPED: (a window that is not ours was|its window is not) in front' <# before a key, or before the text: it is looked before either #> -and $r.notResult -match "The workspace that was shown is $was") "exit $($p.ExitCode), $($r.notResult)"
$n = @([Desk]::Visible() | Where-Object Title -eq 'another')[0]; $text = if ($n) { [Desk]::TextAfterAll($n.Handle, 5000) }; Check 'nothing was typed into that one, and no key stays down' ($n -and $text -eq '' -and -not @([Desk]::Held()).Count) "'$text', held: $([Desk]::Held() -join ' ')"
Stop-Process -Id $pad.Id, $his.Id -Force -ErrorAction SilentlyContinue
