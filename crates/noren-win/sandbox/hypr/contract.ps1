# tests/contract/replay.ps1 for the Sandbox: the same recorded session and the same rules, asked of the stand-in with Noren and
# real windows behind it. That one wants PowerShell 7, and a stand-in it starts itself with --mock.
. C:\t\hypr\tools.ps1
Add-Type -ReferencedAssemblies System.Web.Extensions @'
using System; using System.Collections.Generic; using System.Web.Script.Serialization;
public static class Shape {
  public static object Read(string text) { return new JavaScriptSerializer { MaxJsonLength = int.MaxValue }.DeserializeObject(text); }
  static string Kind(object o) { return o == null ? "Null" : o is bool ? "Boolean" : o is string ? "String" : o is IDictionary<string, object> ? "Object" : o is object[] ? "Array" : "Number"; }
  // What is missing from a reply, or of another type than recorded. More than was recorded is fine.
  public static List<string> Compare(object want, object got, string at) { var wrong = new List<string>(); Go(want, got, at, wrong); return wrong; }
  static void Go(object want, object got, string at, List<string> wrong) {
    var w = Kind(want); var g = Kind(got); if (w == "Null") return; if (w != g) { wrong.Add(at + " is " + g + ", was " + w); return; }
    if (w == "Object") { var has = (IDictionary<string, object>)got; foreach (var p in (IDictionary<string, object>)want) { object v; if (has.TryGetValue(p.Key, out v)) Go(p.Value, v, at + "." + p.Key, wrong); else wrong.Add(at + "." + p.Key + " is gone"); } }
    if (w == "Array" && ((object[])want).Length > 0) { var all = (object[])got; if (all.Length == 0) wrong.Add(at + " is empty"); for (var n = 0; n < all.Length; n++) Go(((object[])want)[0], all[n], at + "[" + n + "]", wrong); }
  }
}
'@
$session = [IO.File]::ReadAllText('C:\t\tiler\contract\session.json') | ConvertFrom-Json
$recorded = [Shape]::Read([IO.File]::ReadAllText('C:\t\tiler\contract\replies.json'))['replies']
function Right([string]$Name, $Wrong) { $Wrong = @($Wrong | Where-Object { $_ }); Check $Name ($Wrong.Count -eq 0) (($Wrong | Select-Object -First 8) -join '; ') }
function Ask([string]$Request) { [Desk]::Request($hyprPipe, $Request) }
function Heard { @([Hyp]::Since($from) | ForEach-Object { $_.Substring([math]::Min(13, $_.Length)) }) }
# Which of these events did not come within 3 s, in this order.
function Missing([string[]]$Want) {
  $script:n = 0; $ms = Until 3 { $script:n = 0; foreach ($e in Heard) { if ($script:n -lt $Want.Count -and $e -eq $Want[$script:n]) { $script:n++ } }; $script:n -eq $Want.Count }
  if ($ms -lt 0) { "'$($Want[$script:n])' did not come$(if ($script:n) { " after '$($Want[$script:n - 1])'" }). Heard: $((Heard) -join ' | ')" }
}
Start-Hypr
# The pretend window manager has two windows, too.
Open-Demo 'one' 'SteelBlue'; Open-Demo 'two' 'DarkOrange'; Start-Sleep 1
Check 'listening on the event socket' ([Hyp]::Listen('/t/run/hypr/rig/.socket2.sock')); $from = [Hyp]::Count(); $name = $null
foreach ($step in $session.steps) {
  $ask = $step.ask; $from = [Hyp]::Count()
  if ($ask -like 'winmakase/screens*') { $name = ($ask.Substring(18) | ConvertFrom-Json)[0].name }
  $reply = Ask $ask
  $parts = @(if ($ask.StartsWith('[[BATCH]]')) { $ask.Substring(9).Split(';') | ForEach-Object { $_.Trim() } } else { $ask })
  $answers = @(if ($parts.Count -gt 1) { $reply -split "`n`n`n" } else { $reply })
  if ($ask -match '^(dispatch|reload|winmakase/screens)') {
    $about = if ($ask -match 'focus\((\d+)') { "^(workspacev2|createworkspacev2|focusedmon)>>(.*,)?$($Matches[1])\b" } elseif ($ask -match 'global\("(.+?)"') { "^globalshortcut>>$([regex]::Escape($Matches[1]))," } else { '^configreloaded>>' }
    $want = @($step.events | Where-Object { $_ -match $about })
    Right "$ask$(if ($want) { ", then $($want.Count) event(s)" })" @($(if ($reply -ne 'ok') { "said '$reply'" }), $(if ($want) { Missing $want })); continue
  }
  $wrong = if ($answers.Count -ne $parts.Count) { "$($answers.Count) answers to $($parts.Count) questions" } else {
    foreach ($n in 0..($parts.Count - 1)) {
      if (-not $recorded.ContainsKey($parts[$n])) { "no recorded answer to $($parts[$n])"; continue }
      $want = $recorded[$parts[$n]]
      if ($want -is [string]) { if ([bool]$want -ne [bool]$answers[$n] -or $answers[$n] -match '^(unknown request|error)') { "said '$($answers[$n])', was '$want'" }; continue }
      try { $got = [Shape]::Read($answers[$n]) } catch { "not JSON: $($answers[$n])"; continue }
      [Shape]::Compare($want, $got, $parts[$n])
    }
  }
  Right $ask $wrong
}
function Names { $m = @(Hyprctl monitors | ForEach-Object { $_ }); $w = @(Hyprctl workspaces | ForEach-Object { $_ }); $c = @(Hyprctl clients | ForEach-Object { $_ })
  if (($m.name -join '|') -ne $name) { "monitors go by $($m.name -join ', '), the shell calls it $name" }
  $w | Where-Object { $_.monitor -notin $m.name } | ForEach-Object { "workspace $($_.id) is on '$($_.monitor)', which is no monitor" }
  $m | Where-Object { $_.activeWorkspace.id -notin $w.id } | ForEach-Object { "$($_.name) shows workspace $($_.activeWorkspace.id), which is not listed" }
  $c | Where-Object { $_.workspace.id -notin $w.id } | ForEach-Object { "window $($_.address) is on workspace $($_.workspace.id), which is not listed" } }
Right 'everything goes by the name the shell gave the screen' (Names)
$screens = @(@($session.steps.ask | Where-Object { $_ -like 'winmakase/screens*' })[0].Substring(18) | ConvertFrom-Json | ForEach-Object { $_ }); $old = $screens[0].name; $name = $screens[0].name = 'Some Monitor'; $from = [Hyp]::Count()
Right 'a screen with a name of its own' @($(if (($r = Ask "winmakase/screens $(ConvertTo-Json $screens -Compress)") -ne 'ok') { "said '$r'" }), (Names))
$ms = Until 3 { @(Heard | Where-Object { $_ -like "monitoraddedv2>>*,$name,*" }).Count }; $added = @(Heard | Where-Object { $_ -like "monitoraddedv2>>*,$name,*" })
Right 'and the shell hears of the new name before the old one goes' $(if (-not $added) { "no monitoraddedv2 for $name. Heard: $((Heard) -join ' | ')" } else { Missing @($added[0], "monitorremoved>>$old") })
Check 'the stand-in is still running' ([bool](Get-Process winmakase-hypr -ErrorAction SilentlyContinue))
Copy-Item C:\t\run\hypr\rig\hyprland.log $Out; Close-Demos
