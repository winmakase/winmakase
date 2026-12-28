# The far end of the second lane, on the PC with the machine: takes one word a line, {id, word, with}, and answers {id, gave} or {id, wrong}. Lines are JSON
# in Base64, so that no console on the way changes a letter. Started over SSH; it ends when the connection does.
# On lane1 a word that came while this already waited for it in ReadLine never arrived, and the end of the input was not noticed either. One that was there
# before did. So it looks first, and only reads what has come. Why it is so is not known.
$ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'; . "$PSScriptRoot/machine.ps1"
$utf8 = New-Object Text.UTF8Encoding $false; $out = New-Object IO.StreamWriter ([Console]::OpenStandardOutput()), $utf8; $out.AutoFlush = $true
function Answer($What) { $out.WriteLine([Convert]::ToBase64String($utf8.GetBytes((ConvertTo-Json $What -Depth 8 -Compress)))) }
Add-Type @'
using System; using System.Runtime.InteropServices; using System.Text; using System.Threading;
public static class Come {
  [DllImport("kernel32")] static extern IntPtr GetStdHandle(int which);
  [DllImport("kernel32", SetLastError = true)] static extern bool PeekNamedPipe(IntPtr h, IntPtr to, int size, IntPtr read, out int there, IntPtr left);
  [DllImport("kernel32", SetLastError = true)] static extern bool ReadFile(IntPtr h, byte[] to, int size, out int read, IntPtr o);
  static readonly StringBuilder have = new StringBuilder();
  // The next line, or null when nobody is there any more.
  public static string Line() {
    var h = GetStdHandle(-10); var b = new byte[65536];
    while (true) {
      var s = have.ToString(); int end = s.IndexOf('\n'); if (end >= 0) { have.Remove(0, end + 1); return s.Substring(0, end); }
      int there, got; if (!PeekNamedPipe(h, IntPtr.Zero, 0, IntPtr.Zero, out there, IntPtr.Zero)) return null;
      if (there == 0) { Thread.Sleep(15); continue; }
      if (!ReadFile(h, b, Math.Min(there, b.Length), out got, IntPtr.Zero) || got == 0) return null;
      have.Append(Encoding.ASCII.GetString(b, 0, got));
    }
  }
}
'@
Answer @{ id = 0; gave = @{ hello = $env:COMPUTERNAME; powershell = "$($PSVersionTable.PSVersion)"; machine = $machine } }
$line = [Come]::Line()
while ($null -ne $line) {
  if ($line.Trim()) {
    $q = $null
    # Whatever a word writes on the way goes nowhere: the answer is what it gives.
    try { $q = $utf8.GetString([Convert]::FromBase64String($line.Trim())) | ConvertFrom-Json; $gave = Do-Word $q.word $q.with 3>$null 4>$null 5>$null 6>$null; Answer @{ id = $q.id; gave = $gave } } catch { Answer @{ id = $q.id; wrong = "$_" } }
  }
  $line = [Come]::Line()
}
Unlink
