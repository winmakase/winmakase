# The kit that one scenario is done with, for the next one in the same Windows. Unpacking it takes half a minute where a virus scanner reads every file. By then a session has run from it and a
# scenario may have changed it on purpose, so nothing in it is believed: what differs from what was unpacked comes out of the zip again, and what came on top goes. A program that a scenario
# made smaller, moved away or replaced has another size or time. Dot-sourced by session.ps1.
$keptAt = 'C:\old\kit'
Add-Type -TypeDefinition @'
using System; using System.Collections.Generic; using System.IO;
public static class Kept {
  // Every file with its size and time. A folder that leads elsewhere is one thing, and nobody looks behind it.
  public static SortedDictionary<string, string> Files(string at) {
    var all = new SortedDictionary<string, string>(StringComparer.OrdinalIgnoreCase); var next = new Stack<DirectoryInfo>(); next.Push(new DirectoryInfo(at)); int n = at.TrimEnd('\\').Length + 1;
    while (next.Count > 0) foreach (var e in next.Pop().EnumerateFileSystemInfos()) {
      var f = e as FileInfo; bool leads = (e.Attributes & FileAttributes.ReparsePoint) != 0;
      if (f != null && !leads) all[e.FullName.Substring(n)] = f.Length + " " + f.LastWriteTimeUtc.Ticks; else if (leads) all[e.FullName.Substring(n)] = "leads elsewhere"; else next.Push((DirectoryInfo)e);
    }
    return all;
  }
  public static void Write(string at, string list) { var lines = new List<string>(); foreach (var p in Files(at)) lines.Add(p.Key + "|" + p.Value); File.WriteAllLines(list, lines.ToArray()); }
  // What came on top goes. What is missing or another one is said, and goes too if it is there.
  public static string[] Differs(string at, string list) {
    var was = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase); foreach (var l in File.ReadAllLines(list)) { int i = l.LastIndexOf('|'); was[l.Substring(0, i)] = l.Substring(i + 1); }
    var again = new List<string>(); var now = Files(at);
    foreach (var p in now) { string s; bool ours = was.TryGetValue(p.Key, out s); if (ours && s == p.Value) continue; var f = Path.Combine(at, p.Key); if (Directory.Exists(f)) Directory.Delete(f); else { File.SetAttributes(f, FileAttributes.Normal); File.Delete(f); } }
    foreach (var p in was) { string s; if (!now.TryGetValue(p.Key, out s) || s != p.Value) again.Add(p.Key.Replace('\\', '/')); }
    return again.ToArray();
  }
}
'@
# From within, as tar can't be told of a folder with letters that this Windows' code page lacks (session-look-1225-150600).
function Unpack([string]$Zip, [string]$To, [string[]]$Only) {
  $names = @(if ($Only) { [IO.File]::WriteAllLines("$keptAt-names.txt", [string[]]($Only -replace '([\[\]*?])', '\$1')) <# as tar reads them as patterns #>; '-T', "$keptAt-names.txt" }); Push-Location -LiteralPath $To; C:\Windows\System32\tar.exe -xf $Zip @names | Out-Host; $code = $LASTEXITCODE; Pop-Location
  if ($code) { throw "set-up: $Zip can't be unpacked, exit $code" }
}
# The kit in $App, unpacked or the one that was kept, and which of the two in words. $Keep: it may be kept for the next.
function Bring-Kit([string]$Zip, [string]$App, [bool]$Keep) {
  if (-not $Keep -or -not (Test-Path $keptAt) -or -not (Test-Path "$keptAt.txt")) { Unpack $Zip $App; if ($Keep) { [Kept]::Write($App, "$keptAt.txt") }; return 'unpacked' }
  [IO.Directory]::Delete($App); [IO.Directory]::Move($keptAt, $App); $again = @([Kept]::Differs($App, "$keptAt.txt")); if ($again) { Unpack $Zip $App $again }
  $still = @([Kept]::Differs($App, "$keptAt.txt")); if ($still) { throw "set-up: the kit that was kept is not whole: $($still -join ' ')" }
  "kept from the scenario before, $($again.Count) files taken out of the zip again: $(($again | Select-Object -First 5) -join ' ')"
}
