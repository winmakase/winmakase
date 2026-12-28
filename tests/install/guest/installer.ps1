# Makes the one-button installer out of the zip, once in a turn of the Sandbox, and runs it and its uninstaller.
$appKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{6C0F6B0E-3E0B-4F0D-9B5E-6A1D0A4E7C52}_is1'
$quiet = '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART'
# Windows' own tar. The one that comes first in the rig's PATH is bash's, which can't read a zip.
function Unpack-Zip { $zip = Get-Item "$zips\winmakase-*.zip" | Select-Object -First 1; $to = "C:\pack\$($zip.BaseName)"; if (-not (Test-Path "$to\winmakase.exe")) { New-Item -ItemType Directory -Force $to | Out-Null; C:\Windows\System32\tar.exe -xf $zip.FullName -C $to | Out-Null; Say-Kit $zip }; $to }
# $From is the kit, unpacked, or another version. With $Signed, a folder with Inno's uninstaller in it, signed, the installer brings that one along. Inno Setup wants to know who is here, and the rig has put another name in its place.
function Compile([string]$Signed, [string]$From) {
  if (-not $From) { $From = Unpack-Zip }; $more = if ($Signed) { @{ Signed = $Signed } } else {
    # Not packed small: it is unpacked again in a moment, and packing took a minute of each turn. The one that people get is made with $Signed, and a kit's gate runs that very file.
    $quick = 'C:\pack\quick.iss'; $text = [IO.File]::ReadAllText('C:\t\install\inno\winmakase.iss'); if ($text -notmatch '(?m)^Compression=lzma2\r?$') { throw 'NOT A RESULT: winmakase.iss says nothing of how it packs' }
    # A version from before setup needed Git can't be asked for one, and its own installer didn't.
    if ($From -and -not (Test-Path "$From\git\perl-modules.pl")) { $asks = "AskIn('{tmp}', 'git find', Said)"; if (-not $text.Contains($asks)) { throw 'NOT A RESULT: winmakase.iss asks for Git in another way' }; $text = $text.Replace($asks, 'True') }
    [IO.File]::WriteAllText($quick, ($text -replace '(?m)^Compression=lzma2', 'Compression=none')); @{ Script = $quick }
  }
  $w = [Diagnostics.Stopwatch]::StartNew(); $env:USERNAME = [Environment]::UserName; $said = try { & C:\t\install\inno\inno.ps1 -Inno C:\t\install\inno\innosetup-6.7.4.exe -From $From -To C:\made @more } catch { "$_" }; $env:USERNAME = 'Somebody'; Note 'Inno Setup' "$([int]$w.Elapsed.TotalSeconds) s, on $($env:COMPUTERNAME) as $([Environment]::UserName): $said" | Out-Host
  "$said"
}
# A kit's own installer lies beside its zip and is signed. A try has none, so it is made here.
function Make-Installer {
  $script:ready = Get-Item "$zips\winmakase-*-setup.exe" -ErrorAction SilentlyContinue | Select-Object -First 1
  # install-over leaves both versions here. Only reuse the installer for this kit.
  if ($ready) {
    New-Item -ItemType Directory -Force C:\made | Out-Null
    $setup = "C:\made\$($ready.Name)"; Copy-Item -LiteralPath $ready.FullName -Destination $setup
  } else {
    $setup = "C:\made\winmakase-$(Split-Path $app -Leaf)-setup.exe"
    if (-not (Test-Path -LiteralPath $setup)) { Compile | Out-Null }
  }
  $script:exe = (Get-Item -LiteralPath $setup -ErrorAction SilentlyContinue).FullName
  Check 'there is an installer' ([bool]$exe) $(if ($exe) { "$(if ($ready) { 'the kit''s own' } else { 'made here' }), $(Split-Path $exe -Leaf), $([int]((Get-Item $exe).Length / 1MB)) MB, $((Get-FileHash $exe).Hash)" } else { "missing $setup" })
  [bool]$exe
}
function Signer([string]$File) { $s = Get-AuthenticodeSignature -LiteralPath $File; "$($s.SignerCertificate.Subject -replace ',.*$')$(if ($s.Status -in 'NotSigned', 'HashMismatch') { " $($s.Status)" })$(if ($s.SignerCertificate -and -not $s.TimeStamperCertificate) { ' without a time' })" }
function Run-It([string]$File, [string]$Words, [int]$Seconds = 180) { $w = [Diagnostics.Stopwatch]::StartNew(); $p = Start-Process $File $Words -PassThru; $null = $p.Handle; $done = $p.WaitForExit($Seconds * 1000); [pscustomobject]@{ code = if ($done) { $p.ExitCode } else { 'still running' }; seconds = [math]::Round($w.Elapsed.TotalSeconds, 1) } }
# The line in Windows' list of apps for an uninstall without a person there, as winget runs it.
function Quiet-Line([string]$Hive = 'HKCU:') { if ("$((Get-ItemProperty "$Hive\$appKey" -ErrorAction SilentlyContinue).QuietUninstallString)" -match '^"([^"]+)" *(.*)$') { $Matches[1], $Matches[2] } else { 'no-such-line', '' } }
# What is still in these folders, and which programs have it open, as Windows' Restart Manager knows them. An empty folder that stays is some program's current one, which it doesn't know.
Add-Type -TypeDefinition 'using System; using System.Runtime.InteropServices; public static class Held { [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct Info { public int Id; public int Low; public int High; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 256)] public string Name; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 64)] public string Service; public int Type; public uint Status; public uint Session; [MarshalAs(UnmanagedType.Bool)] public bool Restarts; } [DllImport("rstrtmgr", CharSet = CharSet.Unicode)] static extern int RmStartSession(out uint s, int f, System.Text.StringBuilder k); [DllImport("rstrtmgr", CharSet = CharSet.Unicode)] static extern int RmRegisterResources(uint s, uint n, string[] f, uint a, IntPtr p, uint b, string[] v); [DllImport("rstrtmgr")] static extern int RmGetList(uint s, out uint need, ref uint n, [In, Out] Info[] i, ref uint why); [DllImport("rstrtmgr")] static extern int RmEndSession(uint s); public static string By(string[] files) { uint s, need, n = 32, why = 0; var i = new Info[32]; int e = RmStartSession(out s, 0, new System.Text.StringBuilder(64)); if (e != 0) return "unknown, error " + e; try { e = RmRegisterResources(s, (uint)files.Length, files, 0, IntPtr.Zero, 0, null); if (e == 0) e = RmGetList(s, out need, ref n, i, ref why); if (e != 0) return "unknown, error " + e; var t = ""; for (int x = 0; x < n; x++) t += i[x].Name + " " + i[x].Id + "; "; return t == "" ? "nobody" : t; } finally { RmEndSession(s); } } }'
function Left-In([string[]]$Folders) {
  $there = @($Folders | Where-Object { Test-Path $_ }); if (-not $there) { return 'nothing left' }
  $files = @(Get-ChildItem $there -Recurse -Force -File -ErrorAction SilentlyContinue | ForEach-Object FullName); $by = if ($files) { [Held]::By(@($files | Select-Object -First 200)) } else { 'nobody, there is no file' }
  "left in $($there -join ' and '): $($files.Count) files, $((@($files | Select-Object -First 6) + @(Get-ChildItem $there -Recurse -Force -Directory -ErrorAction SilentlyContinue | Select-Object -First 4 | ForEach-Object { "$($_.FullName)\" })) -join ' '); open in: $by; running: $((Get-Process | Where-Object { $p = [Desk]::PathOf($_.Id); $p -and $p -notmatch '^C:\\Windows\\' } | ForEach-Object { "$($_.Name) $($_.Id)" }) -join ' ')"
}
# What it left. The font's list and the like are in Traces.
function Compare-Traces($Before, $After) { $more = @($After | Where-Object { $_ -notin $Before }); $less = @($Before | Where-Object { $_ -notin $After }); [pscustomobject]@{ clean = $more.Count -eq 0 -and $less.Count -eq 0; said = "new: $($more -join '; ') gone: $($less -join '; ')" } }
# The installer by hand, with Enter alone: a page with the choices, and one that starts it. Which one it is, the button that goes on says.
function Wizard { @([Desk]::Visible() | Where-Object { $_.Title -match '^Setup - Winmakase' })[0] }
function Goes-On([string]$By) { $w = Wizard; $h = [IntPtr]::Zero; if ($w) { while (($h = [W.Text]::FindWindowExW([IntPtr]$w.Handle, $h, 'TNewButton', [NullString]::Value)) -ne [IntPtr]::Zero) { if ([W.Seen]::IsWindowVisible($h) -and (Text-Of $h).Replace('&', '') -like "$By*") { return $true } } }; $false }
function Enter-Alone {
  Start-Process $exe; $ms = Until 30 { Goes-On 'Install' }; Must 'the installer comes up, and its first page installs' ($ms -ge 0) "$ms ms" | Out-Host
  # A script's program doesn't always get the front, as one that somebody has clicked does: then Enter went to another window (installer-1225-053826).
  $page = Wizard; if ((Front).Handle -ne $page.Handle) { Click ($page.X + 120) ($page.Y + 12) }; $ms = Until 5 { (Front).Handle -eq $page.Handle }; Check 'set-up: the installer''s page is in front' ($ms -ge 0) (Say-Front (Front)) | Out-Host
  Shot 'wizard-1'; Keys '{ENTER}'; $ms = Until 120 { (Is-SetUp) -and (Goes-On 'Finish') }; Must 'Enter installs it and sets it up' ($ms -ge 0) "$ms ms, set up: $(Is-SetUp)" | Out-Host
  Shot 'wizard-2'
}
# What Windows runs at the next sign-in, for a file that was still in use.
function Next-SignIn { $line = (Get-ItemProperty $once -ErrorAction SilentlyContinue).'Winmakase old program winmakase'; if ($line) { (New-Object -ComObject WScript.Shell).Run($line, 1, $true) | Out-Null; Remove-ItemProperty $once 'Winmakase old program winmakase' } }
# The user's PATH as it lies in the registry, with its kind: Windows' own functions put the values in place of names. However it was written, it has to be the same once all is gone.
function Raw-Path { $k = Get-Item HKCU:\Environment; if ('Path' -in $k.GetValueNames()) { "$($k.GetValueKind('Path')) $($k.GetValue('Path', '', 'DoNotExpandEnvironmentNames'))" } else { 'none' } }
function Set-Path([string]$Kind, [string]$Value) { Remove-ItemProperty HKCU:\Environment Path -ErrorAction SilentlyContinue; New-ItemProperty HKCU:\Environment Path -Value $Value -PropertyType $Kind | Out-Null }
# Setup puts its list in place anew for each thing it does, and nobody can read it in that moment.
function Is-SetUp { try { [bool]([IO.File]::ReadAllText("$data\state\setup.json") | ConvertFrom-Json).done } catch { $false } }
# For the end of a scenario that broke off. The next one may get the same Sandbox, and took what was left for a fault of its own (installer-user-1224-044926).
function Take-Away { if (Test-Path "HKCU:\$appKey") { $u = Quiet-Line; $r = Run-It $u[0] "$($u[1]) /EVERYTHING"; Note 'still installed at the end, and taken away' "exit $($r.code)" } }
# Setup copies the programs of bash that are on a list, which was cut down by hand, and the libraries they need. One that lacks a library says so only when it is started.
$everyProgram = @'
export HOME=/tmp
n=0
for p in $(tr -d '\r' <"$1"); do
  n=$((n + 1))
  [ "$p" = "[" ] && continue
  command -v "$p" >/dev/null || { echo "missing $p"; continue; }
  case $p in yes|start|cat|tee|sh|dash|bash|env|reset|clear|tabs|rebase|updatedb|sleep|kill) continue;; esac
  timeout 10 "$p" --version </dev/null >/dev/null 2>/tmp/said || ! grep -q "shared librar" /tmp/said || echo "broken $p"
done
rm -f /tmp/said
perl -MEncode=decode,FB_CROAK,LEAVE_SRC -MJSON::PP=encode_json -e 'print encode_json([decode("UTF-8", "ok")]), "\n"'
for p in flock omarchy-update; do [ -f "/usr/bin/$p" ] || echo "missing $p"; done
echo "tokyo $(TZ=Asia/Tokyo date +%z)"
echo "looked at $n"
echo end
'@
function Check-Bash([string]$When) {
  $programs = @(Get-Content "$app\git\programs.txt" | Where-Object { $_ }).Count; [IO.File]::WriteAllText('C:\old\all.sh', $everyProgram.Replace("$([char]13)", '')); $path = $env:PATH; $env:PATH = "$app\git\usr\bin;C:\Windows\System32"
  try { $said = (& "$app\git\usr\bin\bash.exe" '/c/old/all.sh' "$($app.Replace('\', '/'))/git/programs.txt" 2>&1 | Out-String).Trim() -replace '\s+', ' ' } finally { $env:PATH = $path }
  Check "set-up: every program on the list was tried $When" ($programs -gt 50 -and $said -match "looked at $programs end$") "$programs on it: $said"; Check "every program of bash starts $When, and perl does what Omarchy asks of it" ($said -match '\["ok"\]' -and $said -match 'tokyo \+0900 ' -and $said -notmatch 'missing|broken') $said
}
