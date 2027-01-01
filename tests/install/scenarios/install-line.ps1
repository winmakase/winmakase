# The line that installs Winmakase, irm https://winmakase.org/install.ps1 | iex, against a web server of the rig's own. In Windows PowerShell, which every PC has.
# Red means: somebody types the line and has a program opened that isn't the developer's, or half of one, or is left without a word of what to do.
# The run against the real address is release day's.
# Must have run: nothing of the kit, as it goes as far as the installer's window
. C:\kit\rig\session-tools.ps1
. C:\t\install\session.ps1
. C:\t\install\installer.ps1
$at = 'http://localhost:8177'; $script = [IO.File]::ReadAllText('C:\t\install\install.ps1'); $address = 'https://api.github.com/repos/winmakase/winmakase/releases/latest'; $temp = [IO.Path]::GetTempPath()
# /<case>/install.ps1 is the line's own script but for its one address, /<case>/latest what GitHub says of a release, and /<case>/setup the file. Each path that was asked for goes into $asked.
$serve = {
  param($At, $Script, $Address, $Files, $Asked)
  $l = New-Object Net.HttpListener; $l.Prefixes.Add("$At/"); $l.Start()
  while ($l.IsListening) {
    $c = $l.GetContext(); $r = $c.Response; $path = $c.Request.Url.AbsolutePath; [void]$Asked.Add($path); $case, $what = $path.Trim('/') -split '/'
    try {
      if ($case -eq 'end') { $r.Close(); $l.Stop(); break }
      $file = $Files[$case]; $text = $null
      if ($what -eq 'install.ps1') { $text = $Script.Replace($Address, "$At/$case/latest"); if ($case -eq 'half') { $text = $text.Substring(0, [int]($text.Length * 0.8)) }; $r.ContentType = 'text/plain' }
      elseif ($what -eq 'latest' -and $case -like 'git-*') { $text = '{"assets":[]}'; $r.ContentType = 'application/json' }
      elseif ($what -eq 'latest') { $text = ConvertTo-Json @{ tag_name = 'v9.9.9'; assets = @(@{ name = 'winmakase-9.9.9.zip'; size = 1; browser_download_url = "$At/$case/zip" }, @{ name = 'winmakase-9.9.9-setup.exe'; size = (Get-Item $file).Length; browser_download_url = "$At/$case/setup" }) } -Depth 4; $r.ContentType = 'application/json' }
      if ($text) { $b = [Text.Encoding]::UTF8.GetBytes($text); $r.ContentLength64 = $b.Length; $r.OutputStream.Write($b, 0, $b.Length); $r.Close(); continue }
      $f = [IO.File]::OpenRead($file); $size = $f.Length; $r.ContentLength64 = $size; $left = if ($case -eq 'short') { [long]($size / 2) } else { $size }; $b = New-Object byte[] 1048576
      while ($left -gt 0 -and ($n = $f.Read($b, 0, [Math]::Min($b.Length, $left))) -gt 0) { $r.OutputStream.Write($b, 0, $n); $left -= $n }; $f.Close(); if ($case -eq 'short') { $r.OutputStream.Flush(); $r.Abort() } else { $r.Close() }
    } catch { try { $r.Abort() } catch {} }
  }
}
function Line([string]$Case) { $script:said = "$Out\line-$Case.txt"; Start-Process powershell.exe "-NoProfile -Command `"irm $at/$Case/install.ps1 | iex`"" -PassThru -WindowStyle Hidden -RedirectStandardOutput $said -RedirectStandardError "$said.err" }
function Said { ((Get-Content $said, "$said.err" -Raw -ErrorAction SilentlyContinue) -join ' ') -replace '\s+', ' ' }
function Left { @(Get-ChildItem $temp -Directory -Filter 'winmakase-*' -ErrorAction SilentlyContinue).Count }
function Check-Stops([string]$When, [string]$Case, [string]$Words, [string[]]$Fetched) {
  $asked.Clear(); $p = Line $Case; $done = $p.WaitForExit(120000); $w = Wizard; if (-not $done) { Stop-Process -Id $p.Id -Force }
  Check "$When it stops, says why, and opens nothing" ($done -and (Said) -match $Words -and -not $w) "ended: $done; $(Said)"; Check "$When it fetches no more than it has to, and leaves nothing behind" ("$asked" -eq "$($Fetched | ForEach-Object { "/$Case/$_" })" -and (Left) -eq 0) "asked for $asked; $(Left) folders left"
}
function Offer([string]$Case, [string]$Answer, [string]$Action, [string]$Words) {
  $asked.Clear()
  $env:OfferLog = "$Out\$Case-call.txt"
  $script:said = "$Out\line-$Case.txt"
  # Give this child one console line or EOF. The rig's desktop can change focus between keys.
  $reply = if ($Case -eq 'git-eof') { "''" } else { "'$Answer' + [Environment]::NewLine" }
  $p = Start-Process powershell.exe "-NoProfile -Command `"[Console]::SetIn([IO.StringReader]::new($reply)); irm $at/$Case/install.ps1 | iex`"" -PassThru -WindowStyle Hidden -RedirectStandardOutput $said -RedirectStandardError "$said.err"
  try {
    $done = $p.WaitForExit(15000)
    $call = if (Test-Path $env:OfferLog) { Get-Content $env:OfferLog }
    $want = if ($Action) { "$Action --id Git.Git --exact --source winget" }
    $requests = "/$Case/install.ps1"
    if ($Words -eq 'newest release has no installer') { $requests += " /$Case/latest" }
    Check "$Case runs only the requested command" ("$call" -ceq "$want") "winget $call"
    Check "$Case asks once and continues only with a usable Git" ($done -and (Said) -match $Words -and [regex]::Matches((Said),'\[Y/n\]').Count -eq 1 -and "$asked" -eq $requests -and -not (Wizard)) "asked for $asked; $(Said)"
  } finally { if (-not $p.HasExited) { $p.Kill() } }
}
try {
  Rig-Fonts; Open-Mine; if (-not (Make-Installer)[-1]) { return }
  Check 'the line''s script has one address to ask' (([regex]::Matches($script, 'https?://[^\s''"]+') | Where-Object { $_.Value.StartsWith($address) }).Count -eq 1) (([regex]::Matches($script, 'https?://[^\s''"]+') | ForEach-Object Value) -join ' ')
  # Windows' own, signed, and by somebody else.
  $files = @{ none = $exe; old = $exe; half = $exe; short = $exe; good = $exe; other = 'C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe' }; $asked = [Collections.ArrayList]::Synchronized((New-Object Collections.ArrayList))
  $ps = [PowerShell]::Create(); [void]$ps.AddScript($serve).AddArgument($at).AddArgument($script).AddArgument($address).AddArgument($files).AddArgument($asked); $run = $ps.BeginInvoke()
  Must 'set-up: the web server answers' ((Until 10 { try { (Invoke-WebRequest "$at/good/install.ps1" -UseBasicParsing).StatusCode -eq 200 } catch { $false } }) -ge 0) "$($ps.Streams.Error.ReadAll())"

  # No outside package source. Stand in for winget, recording the command and registering the guest's own Git.
  $path = $env:PATH
  try {
    $env:PATH = "$PSHOME;$env:SystemRoot\System32"
    $forOne, $forAll | Where-Object { Test-Path $_ } | Remove-Item
    $manual = '(?!.*winget (install|upgrade))(?=.*2\.42)(?=.*https://git-scm\.com/)(?=.*open a new PowerShell)'
    Check-Stops 'without Git or winget' 'none' "^$manual.*this PC has none" 'install.ps1'
    Git-Is $forOne 'C:\git' '2.41.0.3'; Check-Stops 'with an old Git and no winget' 'old' "^$manual.*this PC has 2\.41\.0\.3" 'install.ps1'
    Remove-Item $forOne
    $shim = (New-Item -ItemType Directory "$temp\offer-$([guid]::NewGuid())").FullName
    Add-Type -OutputAssembly "$shim\winget.exe" -OutputType ConsoleApplication -TypeDefinition @'
using System;
using Microsoft.Win32;
public class GitOffer {
  public static int Main(string[] args) {
    string log = Environment.GetEnvironmentVariable("OfferLog");
    System.IO.File.AppendAllText(log, string.Join(" ", args) + Environment.NewLine);
    if (log.EndsWith("git-fail-call.txt")) return 9;
    if (log.EndsWith("git-stale-call.txt")) return 0;
    using (var key = Registry.CurrentUser.CreateSubKey(@"SOFTWARE\GitForWindows")) {
      key.SetValue("InstallPath", @"C:\git");
      key.SetValue("CurrentVersion", Environment.GetEnvironmentVariable("OfferVersion"));
    }
    return 0;
  }
}
'@
    $env:PATH = "$shim;$env:PATH"; $env:OfferVersion = $gitVersion
    Offer 'git-eof' '' '' 'this PC has none'
    Offer 'git-no' 'n' '' 'this PC has none.*winget install Git\.Git'
    Offer 'git-typo' 'x' '' 'this PC has none'
    Offer 'git-fail' 'y' 'install' 'winget exited with code 9'
    Offer 'git-stale' 'y' 'install' 'not found after winget'
    Offer 'git-yes' 'y' 'install' 'newest release has no installer'
    Git-Is $forOne 'C:\git' '2.41.0.3'
    Offer 'git-decline' 'n' '' 'this PC has 2\.41\.0\.3.*winget upgrade Git\.Git'
    Offer 'git-upgrade' '' 'upgrade' 'newest release has no installer'
    Git-Is $forOne 'C:\git' $gitVersion
    Check-Stops 'with current Git and winget' 'git-present' 'newest release has no installer' 'install.ps1','latest'
  } finally { $env:PATH = $path; Git-Is $forOne 'C:\git' $gitVersion }
  Check-Stops 'of half a script' 'half' 'Missing closing|TerminatorExpected|IncompleteString|MissingEndCurlyBrace' 'install.ps1'
  # Red here: any signed program goes through, whoever signed it.
  Check-Stops 'for a file that somebody else has signed' 'other' 'signed by Microsoft Windows and not by Christopher Hynes' 'install.ps1', 'latest', 'setup'
  Check-Stops 'for a download that was cut short' 'short' 'was not installed' 'install.ps1', 'latest', 'setup'

  $is = Signer $exe; $asked.Clear(); $p = Line 'good'
  if ($is -match '^CN=Christopher Hynes') {
    $ms = Until 90 { Goes-On 'Install' }; $w = Wizard; Check 'the good one opens the installer''s window, and nothing is installed before somebody says so' ($ms -ge 0 -and -not (Is-SetUp)) "$is; after $ms ms; $(Said)"; Shot 'the-window'
    if ($w) { [Desk]::Visible() | Where-Object { $_.Title -match '^Setup - Winmakase' } | ForEach-Object { [Rough]::PostMessageW([IntPtr]$_.Handle, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null }; $null = Until 5 { [Desk]::Visible() | Where-Object { $_.Class -eq '#32770' } }; Keys '%y' }
    $done = $p.WaitForExit(20000); Check 'closed again it leaves nothing behind' ($done -and (Left) -eq 0 -and -not (Is-SetUp)) "ended: $done; $(Left) folders left; $(Said)"
    Check 'PowerShell reports cancellation when the wizard closes' ($done -and (Said) -match 'setup was cancelled') (Said)
  } else { $done = $p.WaitForExit(90000); Check 'a try''s installer, which nobody signed, is not opened' ($done -and (Said) -match 'signature valid' -and -not (Wizard) -and (Left) -eq 0) "$is; $(Said)"; Note 'the good run' 'wants a kit with its signed installer' }
} finally {
  try { Invoke-WebRequest "$at/end" -UseBasicParsing -TimeoutSec 5 | Out-Null } catch {}
  Get-Process winmakase-*-setup* -ErrorAction SilentlyContinue | Stop-Process -Force
  # Later scenarios in this session need the fonts that this test took out of Windows.
  try { Rig-Fonts -Back } finally { Clean-Up }
}
