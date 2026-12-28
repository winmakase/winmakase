# The stand-in's own hypr-letter with Noren behind it. A letter behind a chord goes to the window that is in front, and nothing keeps it. So one that
# is typed 0 to 30 ms behind it has to be in one of the two windows, once, and one from 40 ms on in the new one, quiet and with every processor busy.
# Then two chords and the letters around them, over, abc, back, de. In one piece the new window is in front for a few ms only, and a letter for it can
# get lost: noren-probe-lost shows the same with nothing of ours running. So there nothing may come twice or out of order, and what is lost is said. With
# 10 ms between the pieces each letter has to be there. Letters that are all in the window before would also be what two chords leave that do nothing, so
# whether both windows came to the front is watched by itself. How many letters are in the new window at each delay is said.
# It needs the rig's Start-Load.
. C:\t\tiler\behind.ps1
Add-Type @'
using System; using System.Collections.Generic; using System.Diagnostics; using System.Runtime.InteropServices; using System.Threading;
public static class Front {
  [DllImport("user32")] static extern IntPtr GetForegroundWindow(); static List<long> seen = new List<long>(); static int go, on;
  // Looked at all the time from Reset to Rest: the one a chord goes to can be there for a few ms only.
  public static void Watch() { var t = new Thread(delegate() { long last = -1; var turn = 0; while (true) { if (Thread.VolatileRead(ref on) == 0) { Thread.Sleep(1); continue; } var now = GetForegroundWindow().ToInt64(); var is_ = Thread.VolatileRead(ref go); if (now != last || turn != is_) { last = now; turn = is_; lock (seen) seen.Add(now); } Thread.SpinWait(200); } }); t.IsBackground = true; t.Priority = ThreadPriority.Highest; t.Start(); }
  public static void Reset() { lock (seen) { seen.Clear(); Thread.VolatileWrite(ref go, go + 1); Thread.VolatileWrite(ref on, 1); } var w = Stopwatch.StartNew(); while (w.ElapsedMilliseconds < 3000) { lock (seen) if (seen.Count > 0) return; Thread.Sleep(0); } throw new Exception("NOT A RESULT: nobody watches which window is in front"); }
  // It has been in front since then, and that one is now.
  public static bool ThereAndBack(long there, long back) { lock (seen) return seen.Contains(there) && seen[seen.Count - 1] == back; }
  public static void Rest() { Thread.VolatileWrite(ref on, 0); }
  public static void Pause(double ms) { var w = Stopwatch.StartNew(); while (w.Elapsed.TotalMilliseconds < ms) Thread.SpinWait(50); }
}
'@
[Front]::Watch()
function Sorted([string]$Text) { ($Text.ToCharArray() | Sort-Object) -join '' }
# All in one piece, or with so many ms between the four.
function Send-Burst([int]$There, [int]$Back, [int]$Pause) {
  $four = @($caps, $There, -$There, -$caps), @(65, -65, 66, -66, 67, -67), @($caps, $Back, -$Back, -$caps), @(68, -68, 69, -69)
  if ($Pause -lt 0) { [Load1]::Keys([int[]]@($four | ForEach-Object { $_ })) | Out-Null; return }
  foreach ($piece in $four) { [Load1]::Keys([int[]]$piece) | Out-Null; [Front]::Pause($Pause) }
}
# What each of the two got: whether nothing is there twice or out of order, and which of the five are missing.
function Read-Burst([string]$Old, [string]$New) {
  $all = "$Old$New"; $clean = $all -cnotmatch '[^a-e]' -and @($all.ToCharArray() | Select-Object -Unique).Count -eq $all.Length -and (Sorted $Old) -ceq $Old -and (Sorted $New) -ceq $New
  $clean; -join @('abcde'.ToCharArray() | Where-Object { $all.IndexOf($_) -lt 0 })
}
function Say-Bursts([string]$When, [int]$Bursts, $Told) {
  foreach ($pause in -1, 10) {
    $clean, $whole, $came, $lost = $Told["$pause"]; $what = "$When, over, abc, back, de $(if ($pause -lt 0) { 'in one piece' } else { "with $pause ms between them" })"
    $gone = if ($lost.Count) { 'lost: ' + (($lost.GetEnumerator() | Sort-Object Name | ForEach-Object { "$($_.Name) in $($_.Value)" }) -join ', ') } else { 'nothing lost' }
    Check "$($what): nothing twice and nothing out of order" ($clean -eq $Bursts) "$clean of $Bursts"
    Check "$($what): both chords bring their windows" ($came -eq $Bursts) "$came of $Bursts"
    if ($pause -lt 0) { Note "$($what): what got lost" "all five there in $whole of $Bursts; $gone" } else { Check "$($what): each letter is there" ($whole -eq $Bursts) "$whole of $Bursts; $gone" }
  }
}
. (Behind 'hypr-letter' @(
    @('Get-Process winmakase-hypr, glazewm, explorer', 'Get-Process winmakase-hypr, explorer'),
    @('$good = $now[$to] -ceq "$($was[$to])$letter" -and $now[$from] -ceq $was[$from]; if ($good) { $new["$d"]++ } else { $wrong++ }',
      '$there = $now[$to] -ceq "$($was[$to])$letter" -and $now[$from] -ceq $was[$from]; $good = $there -or ($d -lt 40 -and $now[$to] -ceq $was[$to] -and $now[$from] -ceq "$($was[$from])$letter"); if ($there) { $new["$d"]++ }; if (-not $good) { $wrong++ }'),
    @('  $right5 = 0', '  $told5 = @{}; foreach ($pause in -1, 10) { $right5 = 0; $clean5 = 0; $came5 = 0; $lost5 = @{}'),
    @('[Load1]::Keys([int[]]@($caps, $there, -$there, -$caps, 65, -65, 66, -66, 67, -67, $caps, $back, -$back, -$caps, 68, -68, 69, -69)) | Out-Null; $now = Texts-After $was 5',
      '$aim = [long](Place $to).Handle; $home5 = [long](Place $from).Handle; [Front]::Reset(); Send-Burst $there $back $pause; $came = (Until 1.5 { [Front]::ThereAndBack($aim, $home5) }) -ge 0; [Front]::Rest(); if ($came) { $came5++ }; $now = Texts-After $was 5'),
    @('$good = $now[$to] -ceq "$($was[$to])abc" -and $now[$from] -ceq "$($was[$from])de"',
      '$parts = @($from, $to | ForEach-Object { $now[$_].Substring([math]::Min($was[$_].Length, $now[$_].Length)) }); $clean, $gone = Read-Burst $parts[0] $parts[1]; if ($clean) { $clean5++ }; if ($gone) { $lost5[$gone]++ }; $good = $clean -and -not $gone'),
    @('$lines += "burst from $($from): $(if ($good)', '$lines += "burst from $($from), pause $($pause): $(if (-not $came) { "THE CHORDS DID NOT BOTH BRING THEIR WINDOW, " })$(if ($good)'),
    @('  $lines | Set-Content', '  $told5["$pause"] = $clean5, $right5, $came5, $lost5 }; $lines | Set-Content'),
    @('  Check "$When, over, abc, back, de: each in its window and in order" ($right5 -eq $Bursts) "$right5 of $Bursts"', '  Say-Bursts $When $Bursts $told5'),
    @('every letter 0 to 100 ms behind a chord is in the new window, and only there', 'every letter 0 to 100 ms behind a chord is there once, from 40 ms on in the new window')
  ))
