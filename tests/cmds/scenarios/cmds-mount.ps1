# Red means: theme, wallpaper, copied pictures or the bar fail in an installation as people have it, with a space and an accent in the name.
# Runs once: nothing here is a matter of chance.
# Must have run: quickshell, winmakase-hypr, wl-paste
# The session's folder below C:\Users, named to our programs by WINMAKASE_MOUNT, with neither a T: drive nor a link. Paths are then
# written without their drive, as /Users/x, for Qt, bash and our programs alike. The user's name has a space and a letter outside ASCII.
function Native([string]$Exe, [string]$Arguments = '') {
  $i = New-Object Diagnostics.ProcessStartInfo $Exe, $Arguments; $i.UseShellExecute = $false; $i.CreateNoWindow = $true; $i.RedirectStandardOutput = $true; $i.RedirectStandardError = $true; $i.StandardOutputEncoding = [Text.Encoding]::UTF8
  $p = [Diagnostics.Process]::Start($i); $o = $p.StandardOutput.ReadToEndAsync(); $e = $p.StandardError.ReadToEndAsync(); if (-not $p.WaitForExit(60000)) { $p.Kill(); return 'no answer in 60 s' }; $script:code = $p.ExitCode; $script:id = $p.Id; $script:err = $e.Result.Trim(); $o.Result -replace "`r", ''
}

Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition ([IO.File]::ReadAllText('C:\t\cmds\clip\Clip.cs'))
Check-Omarchy 'before'
$name = "Jos$([char]0xE9) W"; $box = "C:\Users\$name"; $unix = "/Users/$name"; $dir = "$box\home\.local\state\omarchy"; New-Item -ItemType Directory -Force "$box\run\pictures" | Out-Null
foreach ($d in 'omarchy', 'home') { robocopy "C:\t\$d" "$box\$d" /E /MT:8 /NFL /NDL /NJH /NJS /NP | Out-Null }
$before = @(Get-ChildItem C:\t\home, C:\t\run -Recurse -Force | ForEach-Object FullName); $fstab = 'C:\git\etc\fstab'; $was = [IO.File]::ReadAllText($fstab); $kept = @{}
$new = @{ WINMAKASE_MOUNT = 'C:/Users'; HOME = "$unix/home"; OMARCHY_PATH = "$unix/omarchy"; XDG_RUNTIME_DIR = "$unix/run"; XDG_STATE_HOME = "$unix/home/.local/state"; XDG_CONFIG_HOME = "$unix/home/.config"; PATH = $env:PATH.Replace('C:\t\omarchy', "$box\omarchy") }
foreach ($k in $new.Keys) { $kept[$k] = [Environment]::GetEnvironmentVariable($k) }
function Ipc { & C:\t\qs\bin\qs.exe --no-color ipc -n -p "$unix/omarchy/shell" call -- @args 2>&1 | Out-String }
function Bash([string]$Line) { (Native C:\git\usr\bin\bash.exe ('-c "' + $Line.Replace('"', '\"') + '"')).Trim() }
Set-Location C:\; subst T: /d | Out-Null
try {
  # Without the rig's own line: /t is a drive's name for bash too, and with T: gone it finds nothing below it, not even jq in PATH. C:/Users has no such twin.
  [IO.File]::WriteAllText($fstab, ($was -replace '(?m)^C:/t /t .*$').TrimEnd() + "`nC:/Users /Users ntfs binary,posix=0,noacl,user 0 0`n"); foreach ($k in $new.Keys) { [Environment]::SetEnvironmentVariable($k, $new[$k]) }
  $said = Bash 'head -c 12 "$HOME/.local/state/omarchy/current/theme/colors.toml" | wc -c'; Check 'there is no T: drive and no link, and bash finds the home' (-not (Test-Path T:\) -and -not (Test-Path C:\Users\Users) -and -not (Test-Path C:\c) -and $said -eq '12') "T: $(Test-Path T:\); $said $err"
  Start-Hypr | Out-Host
  $ms = Until 25 { (& hyprctl.exe -j monitors 2>&1 | Out-String) -match '"activeWorkspace"' }; Check 'set-up: the stand-in answers there' ($ms -ge 0) "$ms ms"
  $menu = "$box\home\.config\omarchy\extensions\omarchy-menu.jsonc"; Remove-Item $menu -ErrorAction SilentlyContinue; $said = Native C:\t\cmds\winmakase-omarchy.exe 'build-menu'; Check 'the menu is written there' ($code -eq 0 -and (Test-Path $menu)) "exit $code $said $err; $menu is there: $(Test-Path $menu)"
  $room = Once { $script:shell = Start-Process C:\t\qs\bin\quickshell.exe -ArgumentList "--no-color -n -p `"$unix/omarchy/shell`"" -PassThru -NoNewWindow -WorkingDirectory C:\ -RedirectStandardOutput "$Out\shell.txt" -RedirectStandardError "$Out\shell.err.txt"; $null = [Desk]::Keep($shell); $script:up = Until 60 { (Ipc shell ping) -match 'ok|pong' } } 'shell appbar space=there', 'shell appbar space=asked-and-there' 60
  Limit 'the shell answers' $up 30000; Must 'the bar is up' ($room -ge 0) "$room ms after that"
  $null = Native C:\t\cmds\omarchy-theme-set.exe 'catppuccin'; $now = try { [IO.File]::ReadAllText("$dir\current\theme.name").Trim() } catch { '' }; Check 'a theme can be set' ($code -eq 0 -and $now -eq 'catppuccin') "exit $code $err, $now"
  $i = New-Object Drawing.Bitmap 640, 360; $g = [Drawing.Graphics]::FromImage($i); $g.Clear([Drawing.Color]::Firebrick); $g.Dispose(); $i.Save("$box\run\pictures\red one.png", [Drawing.Imaging.ImageFormat]::Png); $i.Dispose()
  $null = Native C:\t\cmds\omarchy-theme-bg-set.exe "`"$unix/run/pictures/red one.png`""; $shown = Bash 'readlink -f "$HOME/.local/state/omarchy/current/background"'
  $ms = Until 10 { $p = [Desk]::Pixel(300, 500); $p[0] -gt 150 -and $p[1] -lt 70 }; Shot 'wallpaper'; Check 'a picture can be set, and is on the screen' ($shown -eq "$unix/run/pictures/red one.png" -and $ms -ge 0) "exit $code $err, $shown, after $ms ms"
  # As somebody types it who stands in the folder. Written down like that, neither the shell nor the next start would find it.
  $i = New-Object Drawing.Bitmap 640, 360; $g = [Drawing.Graphics]::FromImage($i); $g.Clear([Drawing.Color]::RoyalBlue); $g.Dispose(); $i.Save("$box\run\pictures\blue.png", [Drawing.Imaging.ImageFormat]::Png); $i.Dispose()
  $said = Bash 'cd "$XDG_RUNTIME_DIR/pictures" && /c/t/cmds/omarchy-theme-bg-set.exe blue.png'; $shown = Bash 'readlink -f "$HOME/.local/state/omarchy/current/background"'
  $ms = Until 10 { $p = [Desk]::Pixel(300, 500); $p[2] -gt 150 -and $p[0] -lt 120 }; Check 'and one that is given by its name alone, from its own folder' ($shown -eq "$unix/run/pictures/blue.png" -and $ms -ge 0) "$said $err, $shown, after $ms ms"
  $null = Until 20 { @(Get-Process wl-paste -ErrorAction SilentlyContinue).Count -eq 2 }; [Clip]::Picture(640, 360); $ms = Until 20 { @(Get-ChildItem "$dir\clipboard-images\*.png" -ErrorAction SilentlyContinue).Count -gt 0 }; $null = Until 20 { (Still "$dir\clipboard-history.json") -match '"path"' }
  $e = try { $h = Still "$dir\clipboard-history.json" | ConvertFrom-Json; @($h)[0] } catch { }; Check 'a copied picture is kept, by way of Omarchy''s script' ($ms -ge 0 -and $e.path -like "$unix/home/*") "after $ms ms, $($e.path)"
  $strip = Strip; $null = Native C:\t\cmds\omarchy-bar.exe 'position bottom'; $down = Until 10 { (Strip) -eq 0 }; Shot 'bar-bottom'; $null = Native C:\t\cmds\omarchy-bar.exe 'position top'; $back = Until 10 { (Strip) -gt 0 }
  Check 'the bar can be moved' ($strip -gt 0 -and $down -ge 0 -and $back -ge 0) "Windows kept $strip px free for it at the top, gone after $down ms and there again after $back ms"
  $ms = Once { Native C:\t\cmds\omarchy-menu.exe '' } $shellOpened; Shot 'menu'; Check 'the menu opens, with the keyboard' ($ms -ge 0 -and (Until 5 { (Front).Process -eq $shell.Id }) -ge 0) "$ms ms, in front $(Say-Front (Front))"; Keys '{ESC}'
  $more = @(Get-ChildItem C:\t\home, C:\t\run -Recurse -Force | ForEach-Object FullName | Where-Object { $_ -notin $before }); Check 'nothing is written where the paths used to lead' ($more.Count -eq 0) "$($more -join ', ')"
  Note 'what the shell could not open' ((@(Select-String -Path "$Out\shell.txt" -Pattern 'Cannot open|No such file|does not exist|T:/' | Select-Object -First 5 | ForEach-Object { $_.Line }) -join ' / '))
  Check 'the shell is still running' (Shell-Alive)
} finally {
  if ($shell -and -not $shell.HasExited) { Stop-Process -Id $shell.Id -Force }; Stop-Process -Name winmakase-hypr, glazewm -Force -ErrorAction SilentlyContinue; Get-Process bash -ErrorAction SilentlyContinue | Where-Object { [Desk]::PathOf($_.Id) -like 'C:\git\*' } | Stop-Process -Force
  [IO.File]::WriteAllText($fstab, $was); foreach ($k in $kept.Keys) { [Environment]::SetEnvironmentVariable($k, $kept[$k]) }; subst T: C:\t; Set-Location C:\t
}
Check-Omarchy 'after'
