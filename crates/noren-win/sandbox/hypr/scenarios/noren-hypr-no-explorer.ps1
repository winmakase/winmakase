# The checks of the stand-in's hypr-no-explorer that say something about Noren, copied: does the desktop come
# up, and stay up, without Explorer: before it is there, as at sign-in, in its first seconds, and while it starts again.
. C:\t\tiler\behind.ps1
. C:\t\hypr\tools.ps1; . $asNoren
$winlogon = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon'
function Tray { [Desk]::FindWindowW('Shell_TrayWnd', [NullString]::Value) -ne [IntPtr]::Zero }
function No-Explorer { Set-ItemProperty $winlogon AutoRestartShell 0 -Type DWord; Stop-Process -Name explorer -Force -ErrorAction SilentlyContinue; Until 10 { -not (Tray) -and -not (Get-Process explorer -ErrorAction SilentlyContinue) } | Out-Null }
function All-Off { Stop-Process -Name winmakase-hypr -Force -ErrorAction SilentlyContinue; Until 10 { -not (Get-Process winmakase-hypr -ErrorAction SilentlyContinue) } | Out-Null }
function Start-Ours([string]$Name) {
  $words = Words; $script:ours = Start-Process $hypr @words -NoNewWindow -PassThru -RedirectStandardOutput "$Out\$Name.out.txt" -RedirectStandardError "$Out\$Name.err.txt"
  $script:up = $false; $w = [Diagnostics.Stopwatch]::StartNew(); Until 25 { $script:up = [bool][Desk]::Request($hyprPipe, 'j/monitors'); $script:up -or $ours.HasExited } | Out-Null; if ($up) { Prove-Hypr }
  "$(if ($up) { "up after $([int]$w.ElapsedMilliseconds) ms" } else { 'did not come up' }), Explorer's taskbar there: $(Tray). $(Get-Content "$Out\$Name.err.txt" -Raw -ErrorAction SilentlyContinue)"
}
function Switches([string]$When) {
  Press 'Caps+2'; $a = Until 5 { (Workspace) -eq 2 -and (Hidden 'one') }; Press 'Caps+1'; $b = Until 5 { (Workspace) -eq 1 -and -not (Hidden 'one') }
  Check "$When, workspaces switch and windows hide" ($a -ge 0 -and $b -ge 0) "away after $a ms, back after $b ms"
}
Make-Demo; No-Explorer; $said = Start-Ours 'before Explorer'; Check 'before Explorer, the desktop comes up' $up $said
if ($up) { Open-Demo 'one' 'SteelBlue'; Switches 'without Explorer'; Start-Process explorer.exe; $ms = Until 30 { Tray }; Start-Sleep 6; Note 'Explorer then has its taskbar' "after $ms ms"; Switches 'once Explorer is there' }
Close-Demos; All-Off
$died = @(foreach ($after in 0, 100, 400, 1000, 2000) { No-Explorer; Start-Process explorer.exe; Start-Sleep -Milliseconds $after; $said = Start-Ours "after-$after"; Start-Sleep 2; if (-not $up -or $ours.HasExited) { "$after ms: $said" }; All-Off; Until 30 { Tray } | Out-Null })
Check 'it survives a start in the first seconds of Explorer' ($died.Count -eq 0) ($died -join '; ')
Start-Sleep 5; Set-ItemProperty $winlogon AutoRestartShell 1 -Type DWord; $said = Start-Ours 'beside Explorer'; Check 'beside Explorer, the desktop comes up' $up $said
if ($up) {
  Open-Demo 'one' 'SteelBlue'; Switches 'before the crash'; Stop-Process -Name explorer -Force; $gone = Until 5 { -not (Tray) }; Switches 'right after it crashed'
  $back = Until 10 { Tray }; if ($back -lt 0) { Start-Process explorer.exe; Until 30 { Tray } | Out-Null }; Start-Sleep 6; Check 'it is still there after Explorer crashed' (-not $ours.HasExited) "taskbar gone after $gone ms, back after $back ms"
  Switches 'after Explorer came back'; Shot 'back'
}
Copy-Item C:\t\run\hypr\*\hyprland.log $Out -ErrorAction SilentlyContinue; Close-Demos; All-Off; Set-ItemProperty $winlogon AutoRestartShell 1 -Type DWord
if (-not (Tray)) { Start-Process explorer.exe; Until 30 { Tray } | Out-Null }
