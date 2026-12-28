# Who is asked over the internet, for which name, by which program, and what they are told. The Sandbox has no network, so a real answer never
# comes, and what the shell would ask after it isn't asked either. So a small server in here gives the answers. It writes down every request.
Add-Type -TypeDefinition @'
using System; using System.IO; using System.Net; using System.Net.Security; using System.Net.Sockets; using System.Security.Authentication; using System.Security.Cryptography.X509Certificates; using System.Text; using System.Threading;
public static class Answers {
  static TcpListener listener; static string log; static readonly object gate = new object();
  static void Say(string what) { lock (gate) File.AppendAllText(log, DateTime.Now.ToString("o") + "\t" + what + "\r\n"); }
  public static void Start(X509Certificate2 own, string file) {
    log = file; File.WriteAllText(log, ""); listener = new TcpListener(IPAddress.Loopback, 443); listener.Start();
    var t = new Thread(delegate() { while (true) { TcpClient c; try { c = listener.AcceptTcpClient(); } catch { return; } var one = c; ThreadPool.QueueUserWorkItem(delegate { One(one, own); }); } }); t.IsBackground = true; t.Start();
  }
  public static void Stop() { if (listener != null) listener.Stop(); }
  static void One(TcpClient c, X509Certificate2 own) {
    try {
      using (c) using (var s = new SslStream(c.GetStream(), false)) {
        s.AuthenticateAsServer(own, false, SslProtocols.Tls12, false); var r = new StreamReader(s, Encoding.ASCII); var first = r.ReadLine(); string host = "", more = "", l;
        while (!string.IsNullOrEmpty(l = r.ReadLine())) { if (l.StartsWith("Host:", StringComparison.OrdinalIgnoreCase)) host = l.Substring(5).Trim(); else more += (more == "" ? "" : "; ") + l; }
        var path = first.Split(' ')[1]; Say(host + "\t" + path + "\t" + more); var body = Encoding.UTF8.GetBytes(Body(host, path));
        var head = Encoding.ASCII.GetBytes("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: " + body.Length + "\r\nConnection: close\r\n\r\n"); s.Write(head, 0, head.Length); s.Write(body, 0, body.Length); s.Flush();
      }
    } catch (Exception e) { Say("no request\t" + e.GetBaseException().Message.Trim() + "\t"); }
  }
  // Just enough for the shell to go on to the next one. A place that isn't there, and the same weather everywhere.
  static string Body(string host, string path) {
    const string now = "\"current\":{\"temperature_2m\":7,\"apparent_temperature\":5,\"relative_humidity_2m\":70,\"wind_speed_10m\":10,\"weather_code\":2,\"is_day\":1}";
    const string days = "\"daily\":{\"time\":[\"2026-12-24\",\"2026-12-25\",\"2026-12-26\",\"2026-12-27\"],\"weather_code\":[2,3,61,0],\"temperature_2m_max\":[8,9,7,6],\"temperature_2m_min\":[1,2,3,0]}";
    if (host == "geo.omarchy.org") return "{\"name\":\"Testville\",\"latitude\":12.25,\"longitude\":34.5,\"country\":\"DE\",\"timezone\":\"Europe/Berlin\"}";
    if (host == "wttr.in") return "{\"current_condition\":[{\"temp_C\":\"7\",\"temp_F\":\"45\",\"FeelsLikeC\":\"5\",\"FeelsLikeF\":\"41\",\"weatherCode\":\"116\",\"windspeedKmph\":\"10\",\"windspeedMiles\":\"6\",\"humidity\":\"70\",\"weatherDesc\":[{\"value\":\"Partly cloudy\"}]}],\"nearest_area\":[{\"areaName\":[{\"value\":\"Testville\"}],\"country\":[{\"value\":\"Germany\"}],\"latitude\":\"12.25\",\"longitude\":\"34.5\"}],\"weather\":[]}";
    if (host == "geocoding-api.open-meteo.com") return "{\"results\":[{\"name\":\"Testville\",\"latitude\":21.5,\"longitude\":43.25,\"country\":\"Nowhere\",\"timezone\":\"Etc/UTC\"}]}";
    var q = path.IndexOf("latitude=") < 0 ? "" : path.Substring(path.IndexOf("latitude=") + 9).Split('&')[0]; var n = q.Replace("%2C", ",").Split(',').Length; var one = "{" + now + "," + days + "}"; if (n == 1) return one;
    var all = new string[n]; for (var i = 0; i < n; i++) all[i] = one; return "[" + string.Join(",", all) + "]";
  }
}
'@
$names = 'geo.omarchy.org', 'wttr.in', 'api.open-meteo.com', 'geocoding-api.open-meteo.com'
$hostsFile = 'C:\Windows\System32\drivers\etc\hosts'; $lookups = 'Microsoft-Windows-DNS-Client/Operational'; $server = "$Out\requests.tsv"
# The home is the one of the session: curl reads .curlrc there, and takes the server's own certificate because of it.
function Start-Asking([string]$SessionHome) {
  $script:hostsWere = [IO.File]::ReadAllText($hostsFile); [IO.File]::WriteAllText($hostsFile, "$hostsWere`r`n$(($names | ForEach-Object { "127.0.0.1 $_" }) -join "`r`n")`r`n")
  $script:ownCert = New-SelfSignedCertificate -DnsName $names -CertStoreLocation Cert:\CurrentUser\My; [Answers]::Start($ownCert, $server)
  New-Item -ItemType Directory -Force $SessionHome | Out-Null; [IO.File]::WriteAllText("$SessionHome\.curlrc", "insecure`n")
  wevtutil sl $lookups /e:true /ms:104857600
  # Windows' record of started programs, with their command lines, as cmds-weather reads it.
  foreach ($g in '{0CCE922B-69AE-11D9-BED3-505054503030}', '{0CCE922C-69AE-11D9-BED3-505054503030}') { auditpol /set "/subcategory:$g" /success:enable | Out-Null }
  reg add 'HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System\Audit' /v ProcessCreationIncludeCmdLine_Enabled /t REG_DWORD /d 1 /f | Out-Null; wevtutil sl Security /ms:209715200
  $script:running = @(Get-CimInstance Win32_Process | ForEach-Object { [pscustomobject]@{ at = [datetime]::MinValue; id = [uint64]$_.ProcessId; parent = [uint64]$_.ParentProcessId; exe = "$($_.ExecutablePath)"; line = '' } }); $script:audited = Get-Date
}
function Stop-Asking { [Answers]::Stop(); wevtutil sl $lookups /e:false; if ($hostsWere) { [IO.File]::WriteAllText($hostsFile, $hostsWere) }; if ($ownCert) { Remove-Item "Cert:\CurrentUser\My\$($ownCert.Thumbprint)" -ErrorAction SilentlyContinue } }
# An address after a plus is not asked: the weather panel names its project so, in what it calls itself (session-asks-1225-044012).
# Every lookup and every address on a command line since a moment, with the program and those that started it. "ours" means that it is one of
# Winmakase's own programs, or was started by one. Windows' and anybody else's are told apart by that, and not by what they ask for.
function Asked([datetime]$From, [string]$File) {
  $all = $running + @(Get-WinEvent -FilterHashtable @{ LogName = 'Security'; Id = 4688; StartTime = $audited } -Oldest -ErrorAction SilentlyContinue | ForEach-Object { $e = $_.Properties; [pscustomobject]@{ at = $_.TimeCreated; id = [uint64]$e[4].Value; parent = [uint64]$e[7].Value; exe = [string]$e[5].Value; line = [string]$e[8].Value -replace '\s+', ' ' } })
  $byId = @{}; foreach ($s in $all) { if (-not $byId["$($s.id)"]) { $byId["$($s.id)"] = New-Object Collections.ArrayList }; $byId["$($s.id)"].Add($s) | Out-Null }
  # Numbers are used again, so it is the last start before that moment.
  $who = { param([uint64]$Id, [datetime]$At) $hit = $null; foreach ($s in $byId["$Id"]) { if ($s.at -le $At.AddSeconds(1)) { $hit = $s } }; $hit }
  $line = { param($First, [datetime]$At) $chain = @(); $s = $First; while ($s -and $chain.Count -lt 12) { $chain += $s.exe; $up = & $who $s.parent $At; if (-not $up -or $up.id -eq $s.id) { break }; $s = $up }; $chain }
  $found = @(Get-WinEvent -FilterHashtable @{ LogName = $lookups; StartTime = $From } -Oldest -ErrorAction SilentlyContinue | Where-Object { $_.Id -in 3006, 3008, 3018, 3020 } | ForEach-Object { [pscustomobject]@{ at = $_.TimeCreated; name = "$($_.Properties[0].Value)".TrimEnd('.').ToLowerInvariant(); from = 'lookup'; id = [uint64]$_.ProcessId } })
  $found += @($all | Where-Object { $_.at -ge $From -and $_.line -match 'https?://' } | ForEach-Object { $s = $_; [regex]::Matches($s.line, '(?<!\+)https?://([^/ ?"'']+)') | ForEach-Object { [pscustomobject]@{ at = $s.at; name = $_.Groups[1].Value.ToLowerInvariant(); from = 'command line'; id = $s.id } } })
  $said = @(foreach ($f in $found | Sort-Object at) { $chain = @(& $line (& $who $f.id $f.at) $f.at); [pscustomobject]@{ at = $f.at; name = $f.name; from = $f.from; ours = @($chain | Where-Object { $_ -like "$app\*" }).Count -gt 0; by = @($chain | Where-Object { $_ } | ForEach-Object { Split-Path $_ -Leaf -ErrorAction SilentlyContinue }) -join ' < ' } })
  [IO.File]::WriteAllLines("$Out\$File", [string[]]@($said | ForEach-Object { $_.at.ToString('o'), $_.ours, $_.from, $_.name, $_.by -join "`t" })); $said
}
# What the server was asked since a moment: when, whom, and the rest of the address.
function Requests([datetime]$From) { @(Get-Content $server -ErrorAction SilentlyContinue | ForEach-Object { $p = $_ -split "`t"; if ($p.Count -ge 3 -and [datetime]$p[0] -ge $From) { [pscustomobject]@{ at = [datetime]$p[0]; name = $p[1]; path = $p[2]; more = "$($p[3])" } } }) }
function Run-It([string]$Line) { [Desk]::Request($hyprPipe, "dispatch hl.dsp.exec_cmd('$Line')") | Out-Null }
# Somebody is there all the time, or Omarchy locks the screen, and nobody can sign in to a Sandbox again.
function Wait-Awake([double]$Seconds) { $end = (Get-Date).AddSeconds($Seconds); $by = 1; while ((Get-Date) -lt $end) { [Desk]::mouse_event(1, $by, 0, 0, [UIntPtr]::Zero); $by = -$by; Pause 5000 'a mouse that moves this often keeps the screen on' } }
function Hers($Asked) { @($Asked | Where-Object ours | ForEach-Object name | Sort-Object -Unique) }
function Say-Requests([string]$When, $All) { Note "what they were told $When" (@($All | Group-Object name | ForEach-Object { "$($_.Name), $($_.Count) times: $(@($_.Group | Group-Object path | ForEach-Object { "$($_.Name) at $(@($_.Group | ForEach-Object { [int]($_.at - $began).TotalSeconds }) -join ', ') s" }) -join ' | ')" }) -join ' || ') }
function Say-Others([string]$When, $Asked) { Note "asked by programs that aren't ours $When" (@($Asked | Where-Object { -not $_.ours } | Group-Object { $_.by -replace ' < .*' } | ForEach-Object { "$($_.Name): $(@($_.Group.name | Sort-Object -Unique) -join ' ')" }) -join '; ') }
$page = @($names | Sort-Object); $clock = 'api.open-meteo.com', 'geocoding-api.open-meteo.com'
# Whether Windows' log of lookups works in here at all, without a network, and whose program it names.
function Prove-Lookups {
  $said = & C:\Windows\System32\curl.exe -sSk --max-time 10 https://geo.omarchy.org/ 2>&1 | Out-String
  Check 'set-up: the server in here answers for the names it has' ($said -match 'Testville') "exit ${LASTEXITCODE}: $(($said -replace '\s+', ' ').Trim()); hosts: $(@(Select-String -LiteralPath $hostsFile -Pattern 'geo.omarchy').Count); at 443: $(@(Get-NetTCPConnection -LocalPort 443 -State Listen -ErrorAction SilentlyContinue | ForEach-Object LocalAddress) -join ' ')"
  $from = Get-Date; $p = Start-Process C:\Windows\System32\curl.exe '-s https://nobody-has-this-name.example/' -PassThru -WindowStyle Hidden; $p.WaitForExit(20000) | Out-Null
  # The lookup and the program that did it come from two of Windows' logs, and the second can be the later one.
  $by = { @($a | Where-Object { $_.from -eq 'lookup' -and $_.name -eq 'nobody-has-this-name.example' -and $_.by -match '^curl' }).Count -gt 0 }; Until 20 { $script:a = @(Asked $from 'probe.tsv'); & $by } | Out-Null
  Check 'set-up: Windows writes down who looks up which name' (& $by) (@($a | ForEach-Object { "$($_.from): $($_.name) by $($_.by)" }) -join '; ')
  Check 'and whose program it is' (@($a | Where-Object { $_.name -eq 'nobody-has-this-name.example' }).Count -gt 0 -and -not (Hers $a)) "ours: $(Hers $a)"
}
