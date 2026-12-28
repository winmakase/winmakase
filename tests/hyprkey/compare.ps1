#Requires -Version 7
<#
.SYNOPSIS
Puts to winmakase-hypr what real Hyprland was asked, and says where the answers differ.
.DESCRIPTION
Builds winmakase-hypr from its worktree into this one's target folder, starts it with --mock, which has
no window manager and no keyboard behind it, and Omarchy's config untouched. Only on a PC where
Winmakase doesn't run: where it does, this starts nothing and ends with 2. Every ">" and "$" step of
the recorded transcripts is asked again, in order, and its reply and events are set against the recording.

Its answers land in target/hyprkey/<recording>/, in the recordings' own format, so any diff tool can show
the two side by side. Exits 1 when there are differences.
.EXAMPLE
pwsh -File tests/hyprkey/compare.ps1
.EXAMPLE
pwsh -File tests/hyprkey/compare.ps1 -Program D:/x/winmakase-hypr.exe -All
#>
param(
  [string]$Source = "$PSScriptRoot/../..",       # the worktree to build
  [string]$Program,                               # or an exe that is built already, with its hyprctl.exe beside it
  [string]$Omarchy = (Join-Path (& "$PSScriptRoot/../sandbox/host/lab.ps1") 'src/omarchy'),
  [string]$Fixtures,                              # default: the newest folder in fixtures/
  [switch]$All,                                   # every step that differs, not one example of each kind
  [string]$Keeper = 'winmakase-session'           # the program that means a session runs here. Another only to try the refusal
)
$ErrorActionPreference = 'Stop'
if (& "$PSScriptRoot/../keeper-here.ps1" $Keeper) { exit 2 }
$root = (Resolve-Path "$PSScriptRoot/../..").Path.Replace('\', '/')
if (-not $Fixtures) { $Fixtures = (Get-ChildItem "$PSScriptRoot/fixtures" -Directory | Sort-Object Name | Select-Object -Last 1).FullName }
if (-not $Program) {
  cargo build --quiet --locked -j 8 --manifest-path "$Source/Cargo.toml" -p winmakase-hypr --target-dir "$root/target/hypr"
  if ($LASTEXITCODE) { throw 'winmakase-hypr does not build' }
  $Program = "$root/target/hypr/debug/winmakase-hypr.exe"
  $built = "$(git -C $Source rev-parse --short HEAD)$(if (git -C $Source status --porcelain -- crates) { ' with uncommitted changes' })"
}

Add-Type @'
using System; using System.Collections.Generic; using System.IO; using System.IO.Pipes; using System.Text; using System.Threading;
public static class Pipe {
  static NamedPipeClientStream Open(string name, PipeDirection way) { var p = new NamedPipeClientStream(".", name, way); p.Connect(5000); return p; }
  public static string Ask(string name, string request) {
    using (var p = Open(name, PipeDirection.InOut)) {
      var bytes = Encoding.UTF8.GetBytes(request); p.Write(bytes, 0, bytes.Length); p.Flush();
      var all = new MemoryStream(); try { p.CopyTo(all); } catch (IOException) { }
      return Encoding.UTF8.GetString(all.ToArray());
    }
  }
  static readonly List<string> lines = new List<string>();
  static long last;
  public static void Listen(string name) {
    var p = Open(name, PipeDirection.In); lock (lines) lines.Clear();
    var t = new Thread(() => { try { using (var r = new StreamReader(p)) { string l; while ((l = r.ReadLine()) != null) lock (lines) { lines.Add(l); last = Environment.TickCount64; } } } catch (IOException) { } });
    t.IsBackground = true; t.Start();
  }
  // What was heard since the last call, once nothing has been for a while. Something is waited for longer when it is due.
  public static string[] Heard(int quiet, int due) {
    var from = Environment.TickCount64;
    while (Environment.TickCount64 - from < due) { lock (lines) if (lines.Count > 0) break; Thread.Sleep(10); }
    from = Environment.TickCount64;
    while (Environment.TickCount64 - Math.Max(from, Interlocked.Read(ref last)) < quiet) Thread.Sleep(10);
    lock (lines) { var all = lines.ToArray(); lines.Clear(); return all; }
  }
}
'@

# --- Reading a recording

# A transcript's steps: what was asked, how, the reply (null for none), the exit code, the events.
function Read-Transcript([string]$Path) {
  $step = $null
  foreach ($line in [IO.File]::ReadAllLines($Path) + '') {
    $mark = if ($line.Length) { $line[0] } else { '' }
    $rest = if ($line.Length -gt 2) { $line.Substring(2) } else { '' }
    if ($step -and ($mark -eq '' -or ($mark -in '>', '$', '!' -and $step.Reply.Count + $step.Events.Count))) { $step; $step = $null }
    if ($mark -in '>', '$', '!') {
      if ($step) { $step.Text += "`n$rest" } else { $step = [pscustomobject]@{ How = [string]$mark; Text = $rest; Reply = [Collections.Generic.List[string]]::new(); Code = $null; Events = [Collections.Generic.List[string]]::new() } }
    }
    elseif ($mark -eq '<') { $step.Reply.Add($rest) }
    elseif ($mark -eq '=') { $step.Code = [int]$rest }
    elseif ($mark -eq '*') { $step.Events.Add($rest) }
  }
}
# The pretend windows have addresses of their own.
$windows = @{ '5e00000000a1' = '1001'; '5e00000000b1' = '1002'; '5e00000000ff' = '1fff' }
function To-Ours([string]$Text) { foreach ($w in $windows.GetEnumerator()) { $Text = $Text.Replace($w.Key, $w.Value) }; $Text }
function To-Theirs([string]$Text) { [regex]::Replace($Text, '(?<=0x|>>|,|^)(1001|1002|1fff)\b(?!\.)', { param($m) ($windows.GetEnumerator() | Where-Object Value -eq $m.Value).Key }) }

# --- Finding differences

$found = [ordered]@{}
function Add-Difference([string]$Kind, [string]$What, [string]$Where, [string]$Real, [string]$Ours) {
  $key = "${Kind}: $What"
  if (-not $found.Contains($key)) { $found[$key] = [Collections.Generic.List[object]]::new() }
  $found[$key].Add([pscustomobject]@{ Where = $Where; Real = $Real; Ours = $Ours })
}
function Read-Json([string]$Text) { if ($Text -notmatch '^\s*[\[{]') { return $null }; try { , (ConvertFrom-Json $Text -AsHashtable -NoEnumerate) } catch { $null } }
function Name-Type($Value) {
  if ($null -eq $Value) { 'null' } elseif ($Value -is [Collections.IDictionary]) { 'object' } elseif ($Value -is [string]) { 'string' }
  elseif ($Value -is [bool]) { 'bool' } elseif ($Value -is [Collections.IEnumerable]) { 'list' } else { 'number' }
}
# True of pretend windows and a monitor that isn't there, whoever answers.
$ownValues = '(^|\.)(at|size|pid|x|y|w|h|width|height|description|make|model|serial|scale|reserved|availableModes|refreshRate|address|stableId|name|mice|numLock|capsLock)(\[\])?$'
# What a request answers with, so that a window is a window whether it came alone or in a list.
$things = @{ clients = 'window'; activewindow = 'window'; workspaces = 'workspace'; activeworkspace = 'workspace'; monitors = 'monitor' }
function Get-Thing([string]$Request) { if ($Request -match '^j/(\w+)( all)?$') { if ($things[$Matches[1]]) { $things[$Matches[1]] } else { $Matches[1] } } else { '' } }
function Compare-Json($Real, $Ours, [string]$Path, [string]$Where) {
  $a = Name-Type $Real; $b = Name-Type $Ours
  $at = if ($Path) { $Path } else { '(all)' }
  if ($a -ne $b) { Add-Difference 'type' "$at is $a, ours $b" $Where "$Real" "$Ours"; return }
  if ($a -eq 'object' -and [bool]$Real.Count -ne [bool]$Ours.Count) { Add-Difference 'value' "$at is $(if ($Real.Count) { 'there, ours is empty' } else { 'empty, ours is not' })" $Where "$($Real.class)$($Real.name)" "$($Ours.class)$($Ours.name)"; return }
  if ($a -eq 'object') {
    foreach ($name in $Real.Keys) {
      $inner = if ($Path) { "$Path.$name" } else { $name }
      if ($Ours.Contains($name)) { Compare-Json $Real[$name] $Ours[$name] $inner $Where } else { Add-Difference 'field missing' $inner $Where (ConvertTo-Json $Real[$name] -Compress -Depth 9) '' }
    }
    foreach ($name in $Ours.Keys) { if (-not $Real.Contains($name)) { Add-Difference 'field of ours only' $(if ($Path) { "$Path.$name" } else { $name }) $Where '' (ConvertTo-Json $Ours[$name] -Compress -Depth 9) } }
  }
  elseif ($a -eq 'list') {
    # Windows, workspaces and monitors are told apart by who they are, not by where they stand in the list.
    $id = { param($item) if ($item -is [Collections.IDictionary]) { foreach ($n in 'class', 'name') { if ($item[$n]) { return $item[$n] } } } }
    if ($Real.Count -and (& $id $Real[0])) {
      $theirs = @($Real | ForEach-Object { & $id $_ }); $mine = @($Ours | ForEach-Object { & $id $_ })
      if ($Path -notmatch 'keyboards|mice' -and (Compare-Object $theirs $mine)) { Add-Difference 'value' "$(if ($Path) { $Path } else { 'which there are' })" $Where ($theirs -join ' ') ($mine -join ' ') }
      foreach ($item in $Real) { $twin = if ($Path -match 'keyboards|mice') { $Ours[0] } else { $Ours | Where-Object { (& $id $_) -eq (& $id $item) } | Select-Object -First 1 }; if ($twin) { Compare-Json $item $twin $(if ($Path -in $things.Values) { $Path } else { "$Path[]" }) $Where } }
    }
    elseif ($Path -notmatch $ownValues -and (ConvertTo-Json $Real -Compress -Depth 9) -ne (ConvertTo-Json $Ours -Compress -Depth 9)) { Add-Difference 'value' $Path $Where (ConvertTo-Json $Real -Compress -Depth 9) (ConvertTo-Json $Ours -Compress -Depth 9) }
  }
  elseif ($Path -notmatch $ownValues -and "$Real" -cne "$Ours") { Add-Difference 'value' $Path $Where "$Real" "$Ours" }
}
function Compare-Reply([string]$Real, [string]$Ours, [string]$Where, [string]$Request) {
  $a = Read-Json $Real; $b = Read-Json $Ours
  if ($null -ne $a -and $null -ne $b) { Compare-Json $a $b (Get-Thing $Request) $Where; return }
  if ($Real -ceq $Ours) { return }
  if ($Real.TrimEnd() -ceq $Ours.TrimEnd()) { Add-Difference 'reply' 'only the newlines at its end differ' $Where ($Real | ConvertTo-Json) ($Ours | ConvertTo-Json); return }
  $kind = { param($t) if ($t -match '^(ok|error|warning|info|unknown request|unsafe state|no such option|Invalid|device not found)\b') { $Matches[1] } elseif (-not $t.Trim()) { 'nothing' } else { 'text' } }
  $a = & $kind $Real; $b = & $kind $Ours
  Add-Difference 'reply' $(if ($a -eq $b) { "both say $a, in other words" } else { "real says $a, ours $b" }) $Where $Real $Ours
}
function Compare-Events($Real, $Ours, [string]$Where) {
  $a = @($Real); $b = @($Ours)
  if (($a -join "`n") -ceq ($b -join "`n")) { return }
  $rest = [Collections.Generic.List[string]]::new([string[]]$b); $missing = @(foreach ($e in $a) { if (-not $rest.Remove($e)) { $e } })
  $real = $a -join '  '; $ours = $b -join '  '
  if (-not $missing.Count -and -not $rest.Count) { Add-Difference 'events' 'the same ones in another order' $Where $real $ours; return }
  $name = { param($e) ($e -split '>>')[0] }
  $names = @($missing | ForEach-Object { & $name $_ }); $extra = @($rest | ForEach-Object { & $name $_ })
  # focusedmonv2 says what focusedmon does, so it counts only when focusedmon was right.
  $says = { param($n) -not ($n -match '^(.+)v2$' -and $Matches[1] -in $names + $extra) }
  foreach ($n in $names | Select-Object -Unique | Where-Object { & $says $_ }) {
    if ($n -in $extra) { Add-Difference 'event says something else' $n $Where (@($missing | Where-Object { (& $name $_) -eq $n }) -join '  ') (@($rest | Where-Object { (& $name $_) -eq $n }) -join '  ') }
    else { Add-Difference 'event missing' $n $Where $real $ours }
  }
  foreach ($n in $extra | Select-Object -Unique | Where-Object { & $says $_ }) { if ($n -notin $names) { Add-Difference 'event of ours only' $n $Where $real $ours } }
}
# Binds by content: the same keys, in the same order, meaning the same.
function Compare-Binds($Real, $Ours) {
  $id = { param($b) "$($b.modmask) $(if ($b.keycode) { "code:$($b.keycode)" } else { "$($b.key)".ToLower() })$(if ($b.release) { ' release' }) $($b.description)" }
  $theirs = @($Real | ForEach-Object { & $id $_ }); $mine = @($Ours | ForEach-Object { & $id $_ })
  foreach ($gap in Compare-Object $theirs $mine) { Add-Difference 'bind' $(if ($gap.SideIndicator -eq '<=') { 'missing' } else { 'ours only' }) $gap.InputObject '' '' }
  if (-not (Compare-Object $theirs $mine) -and ($theirs -join "`n") -cne ($mine -join "`n")) { Add-Difference 'bind' 'the same ones in another order' 'binds.json' '' '' }
  $by = @{}; foreach ($b in $Ours) { $k = & $id $b; if (-not $by[$k]) { $by[$k] = [Collections.Generic.Queue[object]]::new() }; $by[$k].Enqueue($b) }
  foreach ($b in $Real) {
    $k = & $id $b; if (-not $by[$k] -or -not $by[$k].Count) { continue }
    $twin = $by[$k].Dequeue()
    foreach ($field in $b.Keys) {
      if (-not $twin.Contains($field)) { Add-Difference 'bind field missing' $field $k "$($b[$field])" ''; continue }
      if ((Name-Type $b[$field]) -ne (Name-Type $twin[$field])) { Add-Difference 'bind field type' "$field is $(Name-Type $b[$field]), ours $(Name-Type $twin[$field])" $k "$($b[$field])" "$($twin[$field])"; continue }
      # What a Lua bind runs is only a number to Hyprland, and an address when it is a function.
      if ($field -eq 'arg') { continue }
      $a = "$($b[$field])" -replace '0x[0-9a-f]+', '0x'; $c = "$($twin[$field])" -replace '0x[0-9a-f]+', '0x'
      if ($a -cne $c) {
        $what = if ($field -eq 'dispatcher') { "dispatcher, real's is a $(if ($a -match '^function') { 'function' } else { 'HL.Dispatcher' })" } else { $field }
        Add-Difference 'bind field' $what $k $b[$field] "$($twin[$field])  $($twin.arg)"
      }
    }
    foreach ($field in $twin.Keys) { if (-not $b.Contains($field)) { Add-Difference 'bind field of ours only' $field $k '' "$($twin[$field])" } }
  }
}

# --- Asking ours

$posix = { param($p) $p = $p.Replace('\', '/'); "/$($p.Substring(0, 1).ToLower())$($p.Substring(2))" }
$runs = "$root/target/hyprkey"
foreach ($recording in @{ Name = 'one-monitor'; Monitors = 1 }, @{ Name = 'two-monitors'; Monitors = 2 }) {
  $from = "$Fixtures/$($recording.Name)"; $to = "$runs/$($recording.Name)"
  $base = "$runs/homes/$(Get-Date -Format MMdd-HHmmss)-$($recording.Name)"   # a new home every time, as the recording had
  $null = New-Item -ItemType Directory -Force $to, "$base/run", "$base/home/.config", "$base/home/.local/state/omarchy/current", "$base/home/.local/state/omarchy/toggles/hypr"
  Copy-Item -Recurse "$Omarchy/config/hypr" "$base/home/.config/hypr"
  Copy-Item -Recurse "$Omarchy/themes/tokyo-night" "$base/home/.local/state/omarchy/current/theme"
  [IO.File]::WriteAllText("$base/home/.local/state/omarchy/current/theme.name", 'tokyo-night')

  $home_ = & $posix "$base/home"; $run = & $posix "$base/run"; $git = 'C:\Program Files\Git\usr\bin'
  $environment = @{
    HOME = $home_; USER = 'tester'; OMARCHY_PATH = (& $posix $Omarchy); XDG_RUNTIME_DIR = $run; XDG_CONFIG_HOME = "$home_/.config"; XDG_STATE_HOME = "$home_/.local/state"
    HYPRLAND_INSTANCE_SIGNATURE = 'hyprkey'; QS_BASH = "$git\bash.exe"; MSYS2_ARG_CONV_EXCL = '*'; MSYS_NO_PATHCONV = '1'
    PATH = "$(Split-Path $Program);$git;$($Omarchy.Replace('/', '\'))\bin;$env:SystemRoot\System32"
  }
  $start = [Diagnostics.ProcessStartInfo]::new($Program); $start.UseShellExecute = $false; $start.CreateNoWindow = $true
  '--mock', $recording.Monitors, '--config', "$base/home/.config/hypr/hyprland.lua" | ForEach-Object { $start.ArgumentList.Add("$_") }
  foreach ($e in $environment.GetEnumerator()) { $start.Environment[$e.Key] = $e.Value }
  $process = [Diagnostics.Process]::Start($start)
  $requests = "$run/hypr/hyprkey/.socket.sock"; $ask = { param($what) To-Theirs ([Pipe]::Ask($requests, (To-Ours $what))) }
  try {
    foreach ($try in 1..200) { try { $null = [Pipe]::Ask($requests, 'j/status'); break } catch { if ($process.HasExited -or $try -eq 200) { throw "winmakase-hypr did not start: see $base/run" }; Start-Sleep -Milliseconds 50 } }
    # Our monitors get the recording's names, the way the shell gives them.
    $screens = @(1..$recording.Monitors | ForEach-Object { @{ name = "KEY-$_"; device = "\\.\DISPLAY$_"; x = 1920 * ($_ - 1); y = 0; width = 1920; height = 1080; scale = 1 } })
    $named = [Pipe]::Ask($requests, "winmakase/screens $($screens | ConvertTo-Json -Compress -AsArray)")
    if ($named -ne 'ok') { throw "winmakase-hypr would not take the monitors' names: $named" }
    [Pipe]::Listen("$run/hypr/hyprkey/.socket2.sock"); $null = [Pipe]::Heard(700, 0)

    foreach ($file in Get-ChildItem "$from/*.json") {
      if ($file.BaseName -eq 'version') { continue }
      $real = [IO.File]::ReadAllText($file); $ours = & $ask "j/$($file.BaseName)"
      [IO.File]::WriteAllText("$to/$($file.Name)", $ours)
      if ($file.BaseName -eq 'binds') { if ($recording.Monitors -eq 1) { Compare-Binds (Read-Json $real) (Read-Json $ours) } }
      else { Compare-Reply $real $ours "$($recording.Name)/$($file.Name)" "j/$($file.BaseName)" }
    }
    if ($recording.Monitors -eq 1) {
      # Omarchy's keybindings menu reads the plain list.
      $real = [IO.File]::ReadAllText("$from/binds.txt"); $ours = & $ask 'binds'; [IO.File]::WriteAllText("$to/binds.txt", $ours)
      $shape = { param($t) ($t -split "`n`n")[0] -split "`n" | ForEach-Object { ($_ -split ': ')[0] } }
      $a = (& $shape $real) -join ' '; $b = (& $shape $ours) -join ' '
      if ($a -cne $b) { Add-Difference 'reply' 'the plain list of binds has other lines' 'binds.txt' $a $b }
    }
    foreach ($name in 'options', 'session', 'hyprctl') {
      if (-not (Test-Path "$from/$name.txt")) { continue }
      $said = [Collections.Generic.List[string]]::new()
      foreach ($step in Read-Transcript "$from/$name.txt") {
        $where = "$($recording.Name)/$name.txt  $($step.Text.Replace("`n", ' ') -replace '\s+', ' ')"
        $real = $step.Reply -join "`n"
        if ($step.How -eq '$') {
          $i = [Diagnostics.ProcessStartInfo]::new("$(Split-Path $Program)/hyprctl.exe"); $i.UseShellExecute = $false; $i.CreateNoWindow = $true; $i.RedirectStandardOutput = $true
          (To-Ours $step.Text).Split("`t") | ForEach-Object { $i.ArgumentList.Add($_) }
          foreach ($e in $environment.GetEnumerator()) { $i.Environment[$e.Key] = $e.Value }
          $p = [Diagnostics.Process]::Start($i); $ours = (To-Theirs $p.StandardOutput.ReadToEnd()) -replace "\r?\n$"; $p.WaitForExit()
          if ($p.ExitCode -ne $step.Code) { Add-Difference 'hyprctl' "exits $($step.Code), ours $($p.ExitCode)" $where "$real" "$ours" }
        } else { $ours = & $ask $step.Text }
        $events = @([Pipe]::Heard(150, $(if ($step.Text -eq 'reload') { 15000 } elseif ($step.Events.Count) { 1000 } else { 0 })) | ForEach-Object { To-Theirs $_ })
        $said.Add(''); $step.Text.Split("`n") | ForEach-Object { $said.Add("$($step.How) $_") }
        if ($ours) { $ours.Split("`n") | ForEach-Object { $said.Add("< $_") } }
        if ($step.How -eq '$') { $said.Add("= $($p.ExitCode)") }
        $events | ForEach-Object { $said.Add("* $_") }
        Compare-Reply $real $ours $where $step.Text
        Compare-Events $step.Events $events $where
      }
      [IO.File]::WriteAllText("$to/$name.txt", ($said -join "`n") + "`n")
    }
  } finally { if (-not $process.HasExited) { $process.Kill() } }
}

# --- Saying so

$cut = { param($t) $t = "$t".Replace("`n", ' / '); if (-not $All -and $t.Length -gt 230) { $t.Substring(0, 230) + ' ...' } else { $t } }
"real: Hyprland $(Split-Path $Fixtures -Leaf)    ours: $(if ($built) { "winmakase-hypr $built" } else { $Program })"
foreach ($entry in $found.GetEnumerator()) {
  ''
  "$($entry.Key)   ($($entry.Value.Count) time$(if ($entry.Value.Count -ne 1) { 's' }))"
  foreach ($one in $(if ($All) { $entry.Value } else { $entry.Value | Select-Object -First 1 })) {
    "    at    $(& $cut $one.Where)"
    if ($one.Real) { "    real  $(& $cut $one.Real)" }
    if ($one.Ours) { "    ours  $(& $cut $one.Ours)" }
  }
}
''
"$($found.Count) kinds of difference. Ours, in full: $runs"
exit [int]($found.Count -gt 0)
