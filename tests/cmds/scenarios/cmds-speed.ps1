# Red means: a speed test, the disk's or the line's, says that it doesn't work on Windows (ec2737a and before), its numbers are wrong, or something of it goes on or stays behind when its panel is closed.
# Runs once: compare the disk and process counters while the command is measuring.
# No lane has the internet, so Omarchy's client asks a service of the test's own on this PC, which sends and takes 200 Mbps altogether. That is what the dials have to say.
# Must have run: quickshell, winmakase-hypr, omarchy-disk-speedtest, omarchy-network-speedtest, omarchy-speedtest
function Native([string]$Exe, [string]$Arguments = '', [int]$Seconds = 90) {
  $i = New-Object Diagnostics.ProcessStartInfo "C:\t\cmds\$Exe.exe", $Arguments; $i.UseShellExecute = $false; $i.CreateNoWindow = $true; $i.RedirectStandardOutput = $true; $i.RedirectStandardError = $true
  $p = [Diagnostics.Process]::Start($i); $o = $p.StandardOutput.ReadToEndAsync(); $e = $p.StandardError.ReadToEndAsync(); if (-not $p.WaitForExit($Seconds * 1000)) { $p.Kill(); return @{ code = -1; said = @("no answer in $Seconds s") } }
  @{ code = $p.ExitCode; said = @("$($o.Result)$($e.Result)".Replace("`r", '').Trim() -split "`n") }
}
# Compare the command with its own Windows byte counts over the same seven seconds.
# An independent run even a few seconds later can see a different disk load.
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class DiskBytes {
  [StructLayout(LayoutKind.Sequential)]
  struct Counts {
    public ulong Reads, Writes, Other, ReadBytes, WriteBytes, OtherBytes;
  }
  [DllImport("kernel32.dll", SetLastError = true)]
  static extern bool GetProcessIoCounters(IntPtr process, out Counts counts);
  public static ulong Transferred(IntPtr process, bool writing) {
    Counts counts;
    if (!GetProcessIoCounters(process, out counts))
      throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error());
    return writing ? counts.WriteBytes : counts.ReadBytes;
  }
}
'@
function Measure-DiskCommand {
  $i = New-Object Diagnostics.ProcessStartInfo 'C:\t\cmds\omarchy-disk-speedtest.exe'
  $i.UseShellExecute = $false; $i.CreateNoWindow = $true; $i.RedirectStandardOutput = $true; $i.RedirectStandardError = $true
  $p = [Diagnostics.Process]::Start($i)
  try {
    $handle = $p.Handle; $errText = $p.StandardError.ReadToEndAsync()
    $clock = [Diagnostics.Stopwatch]::StartNew(); $lines = @(); $points = @{ read = @(); write = @() }
    while ($true) {
      $line = $p.StandardOutput.ReadLineAsync()
      if (-not $line.Wait([math]::Max(0, 90000 - [int]$clock.ElapsedMilliseconds))) { break }
      if ($null -eq $line.Result) { break }
      $lines += $line.Result
      if ($line.Result -match '^(read|write) [\d.]+$') {
        $way = $Matches[1]
        # The ninth line is the average. The first eight are written at one-second intervals.
        if ($points[$way].Count -lt 8) {
          $bytes = [DiskBytes]::Transferred($handle, ($way -eq 'write'))
          $points[$way] += [pscustomobject]@{ seconds = $clock.Elapsed.TotalSeconds; bytes = $bytes }
        }
      }
    }
    if (-not $p.WaitForExit([math]::Max(0, 90000 - [int]$clock.ElapsedMilliseconds))) {
      $p.Kill(); return @{ code = -1; said = @('no answer in 90 s'); points = $points }
    }
    @{ code = $p.ExitCode; said = $lines + @($errText.Result.Trim()); points = $points }
  } finally { $p.Dispose() }
}
# As much of speed.omarchy.org as its client asks for.
Add-Type @'
using System; using System.Diagnostics; using System.IO; using System.Net; using System.Net.Sockets; using System.Text; using System.Text.RegularExpressions; using System.Threading;
public static class Service {
  public static int Port, Open; public static long Down, Up; static readonly object turn = new object(); static long next; const int Piece = 65536; const double Bytes = 200e6 / 8; static readonly byte[] none = new byte[Piece];
  public static void Start() {
    var l = new TcpListener(IPAddress.Loopback, 0); l.Start(); Port = ((IPEndPoint)l.LocalEndpoint).Port;
    new Thread(() => { while (true) { var c = l.AcceptTcpClient(); new Thread(() => { Interlocked.Increment(ref Open); try { using (c) Serve(c.GetStream()); } catch (IOException) { } finally { Interlocked.Decrement(ref Open); } }) { IsBackground = true }.Start(); } }) { IsBackground = true }.Start();
  }
  // Every byte has its turn. A thread that woke up late may catch up a tenth of a second.
  static void Pace(int bytes) {
    double wait; lock (turn) { var now = Stopwatch.GetTimestamp(); next = Math.Max(next, now - Stopwatch.Frequency / 10) + (long)(bytes / Bytes * Stopwatch.Frequency); wait = (next - now) * 1000.0 / Stopwatch.Frequency; }
    if (wait > 1) Thread.Sleep((int)wait);
  }
  static void Say(Stream s, string text) { var b = Encoding.ASCII.GetBytes(text); s.Write(b, 0, b.Length); }
  static void Serve(Stream s) {
    var from = new BufferedStream(s, Piece); var b = new byte[Piece];
    while (true) {
      var head = new StringBuilder(); while (!head.ToString().EndsWith("\r\n\r\n")) { var c = from.ReadByte(); if (c < 0) return; head.Append((char)c); }
      var asked = head.ToString(); var counts = asked.Contains("X-Speedtest-Phase: measure");
      if (asked.StartsWith("GET /latency ")) Say(s, "HTTP/1.1 204 No Content\r\n\r\n");
      else if (asked.StartsWith("GET /down?bytes=67108864 ")) {
        Say(s, "HTTP/1.1 200 OK\r\nContent-Length: 67108864\r\n\r\n"); for (var i = 0; i < 1024; i++) { Pace(Piece); s.Write(none, 0, Piece); if (counts) Interlocked.Add(ref Down, Piece); }
      } else if (asked.StartsWith("POST /upload ")) {
        var size = long.Parse(Regex.Match(asked, "Content-Length: (\\d+)").Groups[1].Value); for (var left = size; left > 0;) { var n = from.Read(b, 0, (int)Math.Min(left, Piece)); if (n == 0) return; Pace(n); left -= n; if (counts) Interlocked.Add(ref Up, n); }
        var said = "{\"acceptedBytes\":" + size + "}"; Say(s, "HTTP/1.1 200 OK\r\nContent-Length: " + said.Length + "\r\n\r\n" + said);
      } else return;
    }
  }
}
'@
[Service]::Start(); $env:WINMAKASE_MOUNT = 'C:/t'; $env:OMARCHY_SPEEDTEST_URL = "http://127.0.0.1:$([Service]::Port)"; $kept = 'C:\t\home\.cache\omarchy'; $null = New-Item -ItemType Directory -Force $kept
function Free { [IO.DriveInfo]::new('C').AvailableFreeSpace / 1MB }
function Running([string[]]$Of = 'omarchy-disk-speedtest') { @(Get-Process $Of -ErrorAction SilentlyContinue).Count }; $client = 'omarchy-speedtest', 'omarchy-network-speedtest'
Check-Omarchy 'before'; Limit 'the shell answers' (Start-Shell) 30000

# ---- The disk ----
# As from the menu. The panel is closed while the test still reads, and then nothing of it may stay.
$room = Free; $null = Native 'omarchy-shell' 'shell summon omarchy.disk-speedtest'; $ms = Until 10 { (Running) -eq 1 }; $took = if ($ms -ge 0) { Until 10 { $room - (Free) -gt 900 } } else { -1 }; if ($took -ge 0) { Pause 2500 'the dial is to be seen while it moves' }; Shot 'speed-panel'; $on = Running; $least = [int]($room - (Free))
Check 'the panel measures the disk' ($ms -ge 0 -and $took -ge 0 -and $on -eq 1) "started after $ms ms, a gigabyte in use $took ms later, now $least MB, still running: $on"
$null = Native 'omarchy-shell' 'shell hide omarchy.disk-speedtest'; $ms = Until 5 { (Running) -eq 0 }; $ran = $on -eq 1 -and $took -ge 0; $back = Until 5 { $room - (Free) -lt 200 }; $names = @(Get-ChildItem $kept -Filter 'disk-speedtest-*' -Force)
Check 'closed in the middle it ends, and the disk has its room again' ($ran -and $ms -ge 0 -and $back -ge 0 -and -not $names) "gone after $ms ms, $([int]($room - (Free))) MB less than before after $back ms, files left: $($names.Name -join ' ')"

# The command to its end: which disk, a number each second, and last the average.
# Get-Disk has nothing to say in a Windows Sandbox (cmds-speed-1226-044224). The drivers' list has a name there, but another one for the same disk (cmds-speed-1226-071630). So where Get-Disk is silent, a name is all that is asked for.
$r = Measure-DiskCommand; $model = "$($r.said[0])" -replace '^disk '
$disks = @(Get-Disk -ErrorAction SilentlyContinue | ForEach-Object FriendlyName | Where-Object { $_ } | ForEach-Object { $_.Trim() -replace '\s+', ' ' } | Sort-Object -Unique)
Check 'it names the disk' ($r.code -eq 0 -and "$($r.said[0])" -match '^disk \S' -and (-not $disks -or $model -in $disks)) "exit $($r.code), $($r.said[0]); Windows says $(if ($disks) { $disks -join ', ' } else { 'nothing here' })"
$had = @{}; foreach ($way in 'read', 'write') { $had[$way] = @($r.said | Where-Object { $_ -match "^$way [\d.]+$" } | ForEach-Object { [double]::Parse($_.Split(' ')[1], [cultureinfo]::InvariantCulture) }) }
foreach ($way in 'read', 'write') {
  # Nothing to reckon with. On a kit without the test the sums below stopped the whole run once, "Argument types do not match" (cmds-speed-1225-200113), and nobody knows which of them.
  $n = $had[$way]; if (-not $n.Count) { Check "$($way): a number for each of eight seconds, and then their average" $false 'it gave no numbers'; continue }
  $last = $n[-1]; $mean = if ($n.Count -eq 9) { ($n[1..7] | Measure-Object -Average).Average } else { 0 }
  Check "$($way): a number for each of eight seconds, and then their average" ($n.Count -eq 9 -and $mean -gt 0 -and [math]::Abs($last - $mean) -le [math]::Max(1, $mean * 0.1)) "$($n -join ' '), average of the last seven $([math]::Round($mean, 1))"
  if ($n.Count -ne 9) { continue }
  $points = $r.points[$way]
  $span = $points[7].seconds - $points[0].seconds
  Must "set-up: $way counters cover the measured interval" ($points.Count -eq 8 -and $span -ge 6.5) "$span s"
  $delta = $points[7].bytes - $points[0].bytes
  $own = [math]::Round($delta / 1e6 / $span, 1)
  Check "$($way): the volume and command rates agree" ($last -gt 0 -and $own -gt 0 -and $last / $own -lt 3 -and $own / $last -lt 3) "volume $last MB/s, command $own MB/s ($delta bytes in $span s)"
}
$back = Until 5 { $room - (Free) -lt 200 }; Check 'and the disk has its room again' ($back -ge 0) "$([int]($room - (Free))) MB less than before"

# ---- The line ----
# The command: a bare number some four times a second, the last one for the whole.
foreach ($way in 'down', 'up') {
  $r = Native 'omarchy-network-speedtest' $way; $n = @($r.said | Where-Object { $_ -match '^\d+(\.\d)?$' } | ForEach-Object { [double]::Parse($_, [cultureinfo]::InvariantCulture) })
  Check "$($way): the line's 200 Mbps, and numbers on the way there" ($r.code -eq 0 -and $n.Count -ge 10 -and $n.Count -eq $r.said.Count -and $n[-1] -ge 160 -and $n[-1] -le 240) "exit $($r.code), $($r.said -join ' ')"
}

# As from the menu: one way after the other, and nothing goes on once it is closed.
$was = [Service]::Down, [Service]::Up; $null = Native 'omarchy-shell' 'shell summon omarchy.speedtest'
$down = Until 5 { [Service]::Down -gt $was[0] }; $up = if ($down -ge 0) { Until 15 { [Service]::Up -gt $was[1] } } else { -1 }; $end = if ($up -ge 0) { Until 15 { (Running $client) -eq 0 } } else { -1 }; Shot 'speed-line-panel'
Check 'the panel measures down and then up' ($down -ge 0 -and $up -ge 0 -and $end -ge 0) "down after $down ms, up $up ms later, over $end ms after that"
$null = Native 'omarchy-shell' 'shell hide omarchy.speedtest'; $was = [Service]::Down; $null = Native 'omarchy-shell' 'shell summon omarchy.speedtest'
$ms = if ($down -ge 0) { Until 5 { [Service]::Down -gt $was } } else { -1 }; $on = Running $client; $lines = [Service]::Open; $null = Native 'omarchy-shell' 'shell hide omarchy.speedtest'; $gone = Until 3 { (Running $client) -eq 0 -and [Service]::Open -eq 0 }
Check 'closed in the middle it ends, with all of its connections' ($ms -ge 0 -and $on -eq 2 -and $lines -eq 8 -and $gone -ge 0) "$on programs and $lines connections after $ms ms; after $gone ms $(Running $client) and $([Service]::Open)"

$env:OMARCHY_SPEEDTEST_URL = 'http://nobody.invalid'; $r = Native 'omarchy-network-speedtest' 'down'
Check 'without the internet it says so plainly' ($r.code -eq 1 -and ($r.said -join '|') -ceq "speed.omarchy.org can't be reached. Is this PC online?") "exit $($r.code), $($r.said -join ' ')"
Check 'the shell is still running' (Shell-Alive); Check-Omarchy 'after'
