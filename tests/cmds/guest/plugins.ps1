# Somebody else's plugins, in a test machine. Their code is a stranger's: it runs there and nowhere else. For cmds-plugins-added and cmds-plugins-all.
function Native([string]$Exe, [string]$Arguments = '', [int]$Seconds = 90) {
  $i = New-Object Diagnostics.ProcessStartInfo $Exe, $Arguments; $i.UseShellExecute = $false; $i.CreateNoWindow = $true; $i.RedirectStandardInput = $true; $i.RedirectStandardOutput = $true; $i.RedirectStandardError = $true; $i.StandardOutputEncoding = [Text.Encoding]::UTF8; $i.StandardErrorEncoding = [Text.Encoding]::UTF8
  $p = [Diagnostics.Process]::Start($i); $p.StandardInput.Close(); $o = $p.StandardOutput.ReadToEndAsync(); $e = $p.StandardError.ReadToEndAsync(); $script:code = -1; if (-not $p.WaitForExit($Seconds * 1000)) { $p.Kill(); return "no answer in $Seconds s" }
  $script:code = $p.ExitCode; (@(foreach ($t in $o, $e) { if ($t.Wait(2000)) { $t.Result } }) -join '').Replace("`r", '').Trim()
}
function Bash([string]$Line) { Native C:\git\usr\bin\bash.exe ('-c "' + $Line.Replace('"', '\"') + '"') }
$cmds = 'C:\t\cmds'; $git = 'C:\git\installed' # below C:\git, where the rig knows whatever runs for Git's own
# Git as somebody has it who installed it, on the user's PATH and not on the session's: as much of it as a clone from this disk takes. A lane has only what bash needs.
function Put-Git {
  $null = New-Item -ItemType Directory -Force $git, "$git\tmp"; & "$env:SystemRoot\System32\tar.exe" -xf C:\t\cmds\git\git-2.56.1.tar.gz -C $git; $null = robocopy C:\git\usr\bin "$git\usr\bin" sh.exe msys-2.0.dll /NFL /NDL /NJH /NJS /NP
  $k = Get-Item HKCU:\Environment; $script:pathWas = $k.GetValue('Path', $null, 'DoNotExpandEnvironmentNames'); Set-ItemProperty HKCU:\Environment Path "$pathWas;$git\cmd" -Type ExpandString
  $said = Git-Says '--version'; Must 'set-up: Git is on this PC' ($code -eq 0 -and $said -match '^git version 2') $said
}
function Take-Git { if (-not (Test-Path $git)) { return }; if ($null -eq $pathWas) { Remove-ItemProperty HKCU:\Environment Path -ErrorAction SilentlyContinue } else { Set-ItemProperty HKCU:\Environment Path $pathWas -Type ExpandString }; Remove-Item $git -Recurse -Force -ErrorAction SilentlyContinue }
function Git-Says([string]$Words) { Native "$git\cmd\git.exe" $Words }
function Listed([string]$Id) { $t = Ipc shell listPlugins; try { @($t.Substring($t.IndexOf('[')) | ConvertFrom-Json | ForEach-Object { $_ } | Where-Object { $_.id -eq $Id })[0] } catch { } }
function Is-On([string]$Id) { [bool](Listed $Id).enabled }
# A repository around a pack of Git's, which holds one commit and what belongs to it: where it is, which commit, and what its manifest says. Of a pack with more of them it has to be told which.
function Bring([string]$Pack, [string]$Commit) {
  $name = [IO.Path]::GetFileNameWithoutExtension($Pack); $to = "C:\repos\$name"; if (Test-Path $to) { Remove-Item $to -Recurse -Force }; $null = Git-Says "init -q -b main --template= $to"; $null = New-Item -ItemType Directory -Force "$to\.git\objects\pack"; Copy-Item $Pack "$to\.git\objects\pack\$name.pack"; $null = Git-Says "index-pack $to\.git\objects\pack\$name.pack"
  if (-not $Commit) { $commit = [regex]::Match((Git-Says "-C $to cat-file --batch-all-objects --batch-check"), '(?m)^(\w{40}) commit ').Groups[1].Value }; [IO.File]::WriteAllText("$to\.git\shallow", "$commit`n"); $null = Git-Says "-C $to update-ref refs/heads/main $commit"
  $about = Git-Says "-C $to show HEAD:manifest.json"; Must "set-up: there is a repository of $name" ($code -eq 0 -and $commit) $commit; $m = $about | ConvertFrom-Json; @{ at = $to.Replace('\', '/'); commit = $commit; id = $m.id; name = $m.name }
}
function Add-It($It) {
  $said = Native "$cmds\omarchy.exe" "plugin add file:///$($It.at) --yes" 120; $added = $code; $listed = Listed $It.id
  Must "$($It.name) is added, that very commit, and is off, with Omarchy's words only" ($added -eq 0 -and $listed -and -not $listed.enabled -and $said -match "as of $($It.commit.Substring(0, 12))" -and $said -notmatch 'May not work') "exit $added, $($said -replace "`n", ' / ')"
}
function Turn-On($It, [string]$Where = '') { $said = Native "$cmds\omarchy.exe" "plugin enable $($It.id)$Where"; $ms = Until 10 { Is-On $It.id }; Check "$($It.name) turns on" ($code -eq 0 -and $ms -ge 0) "exit $code $said, after $ms ms" }
function Take-Away($It) { $up = Shell-Alive; $said = Native "$cmds\omarchy.exe" "plugin remove $($It.id) --yes"; $ms = Until 10 { -not (Listed $It.id) }; Check "$($It.name) is taken away, and the shell is still there" ($up -and (Shell-Alive) -and $code -eq 0 -and $ms -ge 0 -and -not (Test-Path "C:\t\home\.config\omarchy\plugins\$($It.id)")) "exit $code $said, after $ms ms" }
