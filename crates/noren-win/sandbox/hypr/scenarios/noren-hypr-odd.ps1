# Windows that are otherwise than we last heard, or than Windows shows them. One that was minimised before the stand-in came: Windows keeps the place
# it goes back to counted from the corner of the work area, which is not that of the screen when a bar has a strip of it. And one whose
# program hangs: Windows hides it after 5 s and shows a picture of it, a window of its own, which is nobody's client. In between, one that is
# minimised in the very moment in which we give it another place, which must not bring it up again.
. C:\t\tiler\behind.ps1
. C:\t\hypr\tools.ps1; . $asNoren
. C:\t\tiler\apps.ps1
Add-Type 'using System; using System.Runtime.InteropServices; public static class Odd { [DllImport("user32")] public static extern bool ShowWindow(IntPtr h, int c); [DllImport("user32")] public static extern bool IsIconic(IntPtr h);
  // Minimises it so many microseconds from now.
  public static void Later(IntPtr h, int us) { var w = System.Diagnostics.Stopwatch.StartNew(); var t = new System.Threading.Thread(() => { while (w.Elapsed.TotalMilliseconds * 1000 < us) { } ShowWindow(h, 6); }); t.IsBackground = true; t.Start(); }
}'
$i = New-Object Diagnostics.ProcessStartInfo 'C:\t\tiler\bar.exe'; $i.UseShellExecute = $false; $i.CreateNoWindow = $true; $i.RedirectStandardInput = $true; $i.RedirectStandardOutput = $true; $i.WorkingDirectory = 'C:\Windows'
$bar = [Diagnostics.Process]::Start($i); $bar.StandardOutput.ReadLine() | Out-Null
# Explorer does nothing about the first strip a window asks for.
foreach ($l in 'reserve 26', 'release', 'reserve 26') { $bar.StandardInput.WriteLine($l); if ($bar.StandardOutput.ReadLine() -ne 'ok') { throw "the bar would not $l" }; Start-Sleep 1 }
Note 'the work area' "$([Windows.Forms.Screen]::PrimaryScreen.WorkingArea)"
function At([string]$Title) { $c = Client $Title; "$($c.at -join ',') $($c.size -join 'x')" }
function Spots($Window) { "$($Window.X),$($Window.Y) $($Window.W)x$($Window.H)" }

$apps = @(Open-App 'low' 'at=300,200,700,500'; Open-App 'up' 'at=900,300,700,500'); $was = Place 'noren-try low'
[Odd]::ShowWindow([IntPtr]$apps[0].Handle, 6) | Out-Null; Start-Sleep 1; Start-Hypr; Until 10 { @(Hyprctl clients | ForEach-Object { $_ }).Count -eq 2 } | Out-Null; Start-Sleep 1
$c = Client 'noren-try low'; Check 'a window minimised before we came is told of where it was' ([Odd]::IsIconic([IntPtr]$apps[0].Handle) -and $c.at[1] -eq $was.Y) "it was at $(Spots $was), we say $(At 'noren-try low') on $($c.workspace.name)"

# ---- One that is minimised as it is moved ----
$low = [IntPtr]$apps[0].Handle; $undone = @(); foreach ($i in 0..59) {
  [Odd]::ShowWindow($low, 9) | Out-Null; Until 3 { (Client 'noren-try low').workspace.name -eq '1' } | Out-Null; Start-Sleep -Milliseconds 250
  $x = if ($i % 2) { 60 } else { -60 }; [Odd]::Later($low, $i * 200); Hypr-Do "hl.dsp.window.resize({ x = $x, y = 0, relative = true })"; Start-Sleep -Milliseconds 400; if (-not [Odd]::IsIconic($low)) { $undone += $i / 5 }
}
Check 'a window that is minimised as we move it stays down' ($undone.Count -eq 0) "$($undone.Count) of 60 came up again, those minimised so many ms after the request: $($undone -join ' ')"
[Odd]::ShowWindow($low, 6) | Out-Null; Start-Sleep 1

# ---- One that hangs ----
$all = { @(Hyprctl clients | ForEach-Object { $_ }) }; $before = (& $all).Count; $wide = (Place 'noren-try up').W
$apps += Open-App 'stuck' 'at=500,300,700,500'; Until 5 { (& $all).Count -eq $before + 1 } | Out-Null; Start-Sleep 1; $spot = At 'noren-try stuck'
$apps[2].Process.StandardInput.WriteLine('hang 25000'); $null = Hear $apps[2] 'HANGING'
# Windows takes note of it only once somebody clicks on it. Keys are not enough: with one a second it did nothing for 14 s.
$stuck = Place 'noren-try stuck'; Start-Sleep 5; $ms = Until 12 { Click ($stuck.X + 200) ($stuck.Y + 15); Start-Sleep 1; @([Desk]::Visible() | Where-Object { $_.Class -eq 'Ghost' }).Count -gt 0 }; Start-Sleep 1
$ghost = @([Desk]::Visible() | Where-Object { $_.Class -eq 'Ghost' }) | Select-Object -First 1; $now = & $all; Shot 'hangs'; if (-not $ghost) { throw "Windows shows no picture of the window that hangs, after $ms ms" }
Note "Windows' picture of it" "after $ms ms: $($ghost.Title) of $((Get-Process -Id $ghost.Process -ErrorAction SilentlyContinue).ProcessName) at $(Spots $ghost), in front: $([Desk]::Describe([Desk]::GetForegroundWindow()).Class)"
Check 'a window that hangs is still one client' ($ms -ge 0 -and $now.Count -eq $before + 1 -and @($now | Where-Object { $_.title -like 'noren-try stuck*' }).Count -eq 1) (($now | ForEach-Object { "$($_.title) [$($_.class)] $($_.at -join ',') $($_.size -join 'x')" }) -join '; ')
# The picture belongs to dwm, which has more rights than we do: while it is in front Windows gives no program like ours any key.
Press 'Caps+2'; $a = Until 2 { (Workspace) -eq 2 }; Note 'a chord while the picture is in front' $(if ($a -lt 0) { 'does not come' } else { "works after $a ms" }); Hypr-Do 'hl.dsp.focus({ workspace = 1 })'; Until 2 { (Workspace) -eq 1 } | Out-Null
$front = [Desk]::Describe([Desk]::GetForegroundWindow()).Class; Hypr-Do 'hl.dsp.focus({ workspace = 2 })'; $a = Until 5 { (Workspace) -eq 2 }; Start-Sleep -Milliseconds 500; $over = [Desk]::At(($ghost.X + $ghost.W / 2), ($ghost.Y + $ghost.H / 2)); Shot 'hangs-elsewhere'; Note 'on another workspace, where the picture was there is' "$($over.Title) [$($over.Class)]"
Hypr-Do 'hl.dsp.focus({ workspace = 1 })'; $b = Until 5 { (Workspace) -eq 1 }; Check 'workspaces switch by a command meanwhile' ($a -ge 0 -and $b -ge 0) "$a ms with $front in front, back $b ms"
$up = Place 'noren-try up'; Click ($up.X + 200) ($up.Y + 15); $c = Until 2 { (Foreground) -eq 'noren-try up' }; Press 'Caps+2'; $a = Until 5 { (Workspace) -eq 2 }; Press 'Caps+1'; $b = Until 5 { (Workspace) -eq 1 }
Check 'and by keys once another window is in front' ($c -ge 0 -and $a -ge 0 -and $b -ge 0) "$c ms after a click on it, then $a ms, back $b ms"
$ms = Until 20 { -not @([Desk]::Visible() | Where-Object { $_.Class -eq 'Ghost' }) -and (At 'noren-try stuck') -eq $spot }; Start-Sleep 1
Check 'once it answers it is as it was' ($ms -ge 0 -and (& $all).Count -eq $before + 1 -and -not (Hidden 'noren-try stuck')) "after $ms ms: $((& $all).Count) clients, stuck at $(At 'noren-try stuck'), was $spot"
Copy-Item C:\t\run\hypr\rig\hyprland.log $Out; Hypr-Do 'hl.dsp.exit()'; Until 8 { -not (Get-Process winmakase-hypr -ErrorAction SilentlyContinue) } | Out-Null; Close-Apps $apps; $bar.StandardInput.Close(); if (-not $bar.WaitForExit(5000)) { $bar.Kill() }
