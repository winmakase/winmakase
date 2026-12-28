# What the shell-ledger scenarios share: Step does one thing a person can do and records what came of it, with the programs it
# started and their exit codes (Windows' own record, events 4688 and 4689), what the shell logged and a picture.
# The verdicts: works, wrong, empty, errors, not there, not run. They are a first reading; the pictures are for a person's.
Add-Type -AssemblyName System.Drawing
$items = New-Object Collections.ArrayList; $usual = New-Object 'Collections.Generic.HashSet[string]'; $read = @{}
$state0 = 'C:\t\home\.local\state\omarchy\current'; $dry = 'C:\t\run\would-start.txt'; $unknown = 'C:\t\run\not-found.txt'
try { [Console]::OutputEncoding = New-Object Text.UTF8Encoding $false } catch { }
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Sound {
  [Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IDevices { int a(); [PreserveSig] int GetDefaultAudioEndpoint(int flow, int role, out IDevice d); }
  [Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IDevice { [PreserveSig] int Activate(ref Guid id, int ctx, IntPtr p, [MarshalAs(UnmanagedType.IUnknown)] out object o); }
  [Guid("5CDF2C82-841E-4546-9722-0CF74078229A"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IVolume { int a(); int b(); int c(); int d(); int e(); int f(); [PreserveSig] int GetMasterVolumeLevelScalar(out float v); int h(); int i(); int j(); int k(); int l(); [PreserveSig] int GetMute(out bool m); }
  [ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")] class Devices { }
  // Volume in percent and whether it is muted, or nothing without a device.
  public static object[] Now() { IDevice d; object o; if (((IDevices)new Devices()).GetDefaultAudioEndpoint(0, 1, out d) != 0) return null; var id = typeof(IVolume).GUID; if (d.Activate(ref id, 23, IntPtr.Zero, out o) != 0) return null; float v; bool m; ((IVolume)o).GetMasterVolumeLevelScalar(out v); ((IVolume)o).GetMute(out m); return new object[] { (int)Math.Round(v * 100), m }; }
}
'@

# Before Start-Shell. What a command would start is written down instead of started, and bash writes down every command it can't find.
function Open-Ledger {
  foreach ($g in '{0CCE922B-69AE-11D9-BED3-505054503030}', '{0CCE922C-69AE-11D9-BED3-505054503030}') { auditpol /set "/subcategory:$g" /success:enable | Out-Null }
  reg add 'HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System\Audit' /v ProcessCreationIncludeCmdLine_Enabled /t REG_DWORD /d 1 /f | Out-Null
  wevtutil sl Security /ms:209715200
  [IO.File]::WriteAllText('C:\t\run\ledger.sh', "command_not_found_handle() { printf '%s\t%s\n' `"`$1`" `"`$0`" >> /t/run/not-found.txt; echo `"`$0: `$1: command not found`" >&2; return 127; }`n")
  $env:BASH_ENV = '/t/run/ledger.sh'; $env:WINMAKASE_OMARCHY_DRY_RUN = $dry
  New-Item -ItemType Directory -Force C:\t\home\.config\omarchy\bar\modules | Out-Null; Copy-Item C:\kit\rig\Ledger.qml C:\t\home\.config\omarchy\bar\modules\
  $c = [IO.File]::ReadAllText('C:\t\omarchy\config\omarchy\shell.json') | ConvertFrom-Json
  $c.bar.layout.right = @($c.bar.layout.right) + (New-Object psobject -Property @{ id = 'ledger'; type = 'qml'; source = '~/.config/omarchy/bar/modules/Ledger.qml' })
  [IO.File]::WriteAllText('C:\t\home\.config\omarchy\shell.json', (ConvertTo-Json $c -Depth 20)); $script:layout = $c.bar.layout
}
# What the bar and every open window of the shell show right now.
# Without an answer the ledger is blind, which says nothing about the shell: such a step is never "wrong".
function See {
  foreach ($try in 1..3) { $said = (Ipc ledger see).Trim(); try { $seen = $said | ConvertFrom-Json; if ($seen.bar) { return $seen } } catch { }; "the ledger's module says: $($said.Substring(0, [math]::Min(300, $said.Length)))" | Out-Host; Start-Sleep 2 }
  [pscustomobject]@{ bar = @(); windows = @(); blind = $true }
}
function Texts($Of) { @($Of | ForEach-Object { $_.texts } | Where-Object { $_ } | ForEach-Object { $_.t }) }
function Slot($Seen, [string]$Id) { $Seen.bar | Where-Object { $_.id -eq $Id } | Select-Object -First 1 }
# Lines a file has got since the last look.
function Fresh([string]$File) {
  if (-not (Test-Path $File)) { return }
  $f = [IO.File]::Open($File, 'Open', 'Read', 'ReadWrite, Delete')
  try { if ($read[$File]) { [void]$f.Seek($read[$File], 'Begin') }; $t = (New-Object IO.StreamReader $f).ReadToEnd(); $read[$File] = $f.Position } finally { $f.Dispose() }
  $t -split '\r?\n' | Where-Object { $_.Trim() }
}
# Every program started since a moment, oldest first: what started it, its command line and how it ended.
function Starts([datetime]$From) {
  $live = @{}
  @(Get-WinEvent -FilterHashtable @{ LogName = 'Security'; Id = 4688, 4689; StartTime = $From } -Oldest -ErrorAction SilentlyContinue | ForEach-Object {
    $p = $_.Properties
    if ($_.Id -eq 4688) { $s = [pscustomobject]@{ id = $p[4].Value; exe = [string]$p[5].Value; by = [string]$p[13].Value; code = $null; line = ([string]$p[8].Value -replace '\s+', ' ').Trim() }; $live[$s.id] = $s; $s }
    elseif ($live[$p[5].Value]) { $live[$p[5].Value].code = $p[4].Value }
  })
}
function Short([string]$Line, [int]$Max = 160) { $l = $Line -replace 'C:\\git\\usr\\bin\\bash\.exe /t/omarchy/bin/', 'bash: ' -replace 'C:\\t\\cmds\\([\w.-]+)\.exe', '$1' -replace '^"?C:\\[^ ]*\\([\w.-]+)\.exe"?', '$1'; if ($l.Length -gt $Max) { "$($l.Substring(0, $Max))..." } else { $l } }
# The shell's complaints, without the ones that came up while nobody touched anything.
function Complaints($Lines) { @($Lines | Where-Object { $_ -match '^\s*(WARN|ERROR|CRITICAL|FATAL)|Error:|command not found' -and -not $usual.Contains(($_ -replace '\d+', '#')) } | ForEach-Object { $_.Trim() } | Select-Object -Unique) }
# Exit codes that are an answer (a question like --check or grep) and not a failure.
function Bad($Start) { $Start.code -and $Start.line -notmatch '--(check|active|status)|-(enabled|available|present|availability)\b|\\(grep|test|cmp|diff)\.exe|is-|has-|cmd-' }

function Record([string]$Item, [string]$Action, [string]$Verdict, [string]$Why, $More = @{}) {
  $r = [ordered]@{ item = $Item; action = $Action; verdict = $Verdict; why = $Why; sandbox = ''; behind = @(); exits = @(); missing = @(); log = @(); shot = '' }
  foreach ($k in $More.Keys) { $r[$k] = $More[$k] }; [void]$items.Add($r)
  "{0,-9} {1}, {2}: {3}" -f $Verdict.ToUpper(), $Item, $Action, $Why | Out-Host
  [IO.File]::WriteAllText("$Out\ledger.json", (ConvertTo-Json @{ scenario = $Scenario; kit = $Kit.version; items = @($items) } -Depth 6)) # kept as it goes, in case the walk is cut short
}
# What a person can set, as one text to compare. Read so that nobody is kept from replacing the files.
function Settings {
  $files = @(Get-Item C:\t\home\.config\omarchy\shell.json, "$state0\theme.name", "$state0\background" -ErrorAction SilentlyContinue) + @(Get-ChildItem C:\t\home\.local\state\omarchy\toggles, C:\t\home\.local\state\omarchy\windows -Recurse -File -ErrorAction SilentlyContinue)
  (($files | ForEach-Object { $f = $_; try { $h = [IO.File]::Open($f.FullName, 'Open', 'Read', 'ReadWrite, Delete'); try { "$($f.Name) $($f.Length) $((New-Object IO.StreamReader $h).ReadToEnd().GetHashCode())" } finally { $h.Dispose() } } catch { $f.Name } }) -join ' ') + (Ipc notifications isDnd)
}
# Does one thing and records it. -Judge gets what was seen before and after and says 'wrong: ...', 'empty: ...' or 'works: ...';
# without one, something has to change. -Sandbox says why this machine can't show it properly.
function Step([string]$Item, [string]$Action, [scriptblock]$Do, [double]$Wait = 2.5, [scriptblock]$Judge, [string]$Sandbox = '', [switch]$NoShot) {
  if (-not (Shell-Alive)) { Record $Item $Action 'errors' 'the shell is no longer running'; return }
  $before = See; $null = Fresh "$Out\shell.txt"; $null = Fresh "$Out\shell.err.txt"; $null = Fresh $dry; $null = Fresh $unknown
  $set = Settings; $space = Hyprctl activeworkspace | ConvertTo-Json -Compress; $from = Get-Date; $script:from0 = $from
  & $Do | Out-Null; Start-Sleep -Milliseconds ([int]($Wait * 1000))
  $after = See; $shot = if ($NoShot) { '' } else { ("$Item $Action" -replace '[^\w]+', '-').Trim('-').ToLower() }; if ($shot) { Shot $shot }
  $all = @(Starts $from | Where-Object { $_.exe -notmatch '\\(qs|conhost|svchost|taskhostw|auditpol|RuntimeBroker|backgroundTaskHost)\.exe$' -and -not $usual.Contains($_.line) })
  $direct = @($all | Where-Object { $_.by -match '\\quickshell\.exe$' }); $would = @(Fresh $dry); $gone = @(Fresh $unknown | Select-Object -Unique | Where-Object { $_ -match '/bash$' -or -not $usual.Contains($_) } | ForEach-Object { $c, $s = $_ -split "`t"; "$c (asked for by $(($s -split '/')[-1]))" })
  $log = @(Complaints (@(Fresh "$Out\shell.txt") + @(Fresh "$Out\shell.err.txt")))
  $bad = @($direct | Where-Object { Bad $_ }); $notStarted = @($log | Where-Object { $_ -match 'failed to start' }); $threw = @($log | Where-Object { $_ -match '(Type|Reference|Syntax|Range)Error|threw' })
  $setNow = Settings; $changed = (ConvertTo-Json $before.windows -Depth 5 -Compress) -ne (ConvertTo-Json $after.windows -Depth 5 -Compress) -or ((Texts $before.bar) -join '|') -ne ((Texts $after.bar) -join '|') -or $would -or $space -ne (Hyprctl activeworkspace | ConvertTo-Json -Compress) -or $set -ne $setNow
  $new = @($after.windows | Where-Object { $w = $_; $w.window -notmatch '^(Bar|Tooltip)' -and -not ($before.windows | Where-Object { $_.window -eq $w.window }) })
  $first = @(Texts $new)[0..2] -join ', '; $kind = if ($new) { $new[0].window.Split('(')[0] }
  $said = if ($Judge) { [string](& $Judge $before $after | Select-Object -Last 1) } elseif ($new -and -not (Texts $new) -and -not ($new | Where-Object { $_.pictures })) { "empty: opens $kind, with nothing in it" } elseif ($new -and ($sad = @(Texts $new) -match '(?i)could not|couldn''t|failed|is missing' | Select-Object -First 1)) { "errors: it opens and says '$sad'" } elseif ($new) { "works: opens '$first'" } elseif ($set -ne $setNow) { 'works: it changed a setting' } elseif ($changed) { 'works: ' } else { 'wrong: nothing came of it' }
  if (($before.blind -or $after.blind) -and $said -notmatch '^works') { $said = 'not seen: the shell gave the ledger no answer, so only the picture tells' }
  $verdict, $why = $said -split ': ', 2; $why = @($why | Where-Object { $_ })
  if ($would) { $why += "would start: $($would -join '; ')" }
  $errors = @(); if ($gone) { $errors += "no such command: $($gone -join ', ')" }; if ($notStarted) { $errors += "$($notStarted.Count) programs that don't exist" }; if ($threw) { $errors += "the shell's code failed: $(Short $threw[0])" }; if ($bad) { $errors += ($bad | ForEach-Object { "exit $($_.code) of $(Short $_.line 80)" }) }
  # What came of it counts. A step that did what it should stays "works", with what went wrong behind it said.
  if ($errors -and $verdict -eq 'works') { $why += "behind it: $($errors -join '. ')" } elseif ($errors) { $verdict = 'errors'; $why = $errors + $why }
  Record $Item $Action $verdict ($why -join '. ') @{ sandbox = $Sandbox; behind = @($direct | ForEach-Object { Short $_.line } | Select-Object -Unique); exits = @($all | Where-Object { $_.code } | ForEach-Object { "$($_.code) $(Short $_.line)" } | Select-Object -Unique -First 12); missing = $gone; log = @($log | Select-Object -First 8 | ForEach-Object { Short $_ 300 }); shot = $shot
    shows = @(Texts $after.windows | Select-Object -First 60); windows = @($after.windows | ForEach-Object { $_.window }) }
}
# How the desktop is when nobody touches it. What goes on then is not counted against the steps after it, but its failures are an item each.
function Rest([datetime]$Since, [int]$Seconds = 40, [switch]$Quiet) {
  [Desk]::SetCursorPos((Width) / 3, (Height) / 2) | Out-Null; Start-Sleep $Seconds
  $lines = @(Fresh "$Out\shell.txt") + @(Fresh "$Out\shell.err.txt"); $bad = Complaints $lines; $all = @(Starts $Since); $gone = @(Fresh $unknown | Select-Object -Unique)
  if (-not $Quiet) {
  foreach ($b in $bad | Where-Object { $_ -match 'failed to start' } | ForEach-Object { if ($_ -match 'QList\((.*)') { ($Matches[1] -replace '"|\)$', '') } else { $_ } } | Select-Object -Unique) { Record 'at rest' (Short $b 90) 'errors' 'the shell starts it by itself, and there is no such program' }
  foreach ($g in $gone) { $c, $s = $g -split "`t"; Record 'at rest' "$c, asked for by $(($s -split '/')[-1])" 'errors' 'no such command' }
  foreach ($g in $all | Where-Object { $_.by -match '\\quickshell\.exe$' -and (Bad $_) } | Group-Object line) { Record 'at rest' (Short $g.Name 90) 'errors' "started $($g.Count) times by itself, exit $(@($g.Group | ForEach-Object { $_.code } | Select-Object -Unique) -join ', ')" }
  $other = @($bad | Where-Object { $_ -notmatch 'failed to start' }); if ($other) { Record 'at rest' 'what the shell complains of' 'errors' "$($other.Count) different lines" @{ log = @($other | Select-Object -First 30 | ForEach-Object { Short $_ 300 }) } }
  }
  foreach ($l in $lines) { [void]$usual.Add(($l -replace '\d+', '#')) }; foreach ($s in $all) { [void]$usual.Add($s.line) }; foreach ($g in $gone) { [void]$usual.Add($g) }
}
function Mouse([int]$X, [int]$Y, [string]$Button = 'left', [int]$Turn = 0) {
  Need-Display; [Desk]::SetCursorPos($X, $Y) | Out-Null; Start-Sleep -Milliseconds 400
  if ($Turn) { [Desk]::mouse_event(0x800, 0, 0, [BitConverter]::ToUInt32([BitConverter]::GetBytes([int]$Turn), 0), [UIntPtr]::Zero); return }
  $d, $u = @{ left = 2, 4; right = 8, 16; middle = 32, 64 }[$Button]; [Desk]::mouse_event($d, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 40; [Desk]::mouse_event($u, 0, 0, 0, [UIntPtr]::Zero)
}
# A coarse picture of part of the screen, and how much two of them differ, in percent.
function Grab($R) { $b = New-Object Drawing.Bitmap $R.w, $R.h; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($R.x, $R.y, 0, 0, $b.Size); $g.Dispose(); $l = New-Object 'Collections.Generic.List[int]'; for ($y = 1; $y -lt $R.h; $y += 5) { for ($x = 1; $x -lt $R.w; $x += 5) { $l.Add($b.GetPixel($x, $y).ToArgb()) } }; $b.Dispose(); , $l }
function Differs($A, $B) { if ($A.Count -ne $B.Count) { return 100 }; $n = 0; for ($i = 0; $i -lt $A.Count; $i++) { if ($A[$i] -ne $B[$i]) { $n++ } }; [math]::Round(100 * $n / [math]::Max(1, $A.Count), 1) }
# Closes whatever is open. Says so when the shell doesn't.
function Close-All { $null = Ipc shell hideAll; if ((Until 4 { @((See).windows | Where-Object { $_.window -match 'KeyboardPanel|PopupCard|OverlayWindow|Menu' }).Count -eq 0 }) -lt 0) { Keys '{ESC}'; Start-Sleep 1 } }
# The scenario passes when the walk got to its end: the ledger is a list of findings, not a test.
function Close-Ledger {
  Note 'ledger' (($items | Group-Object { $_.verdict } | Sort-Object Count -Descending | ForEach-Object { "$($_.Count) $($_.Name)" }) -join ', ')
  Check 'the walk got to its end with the shell running' (Shell-Alive) "$($items.Count) things"
  Check-Omarchy 'after'
}
