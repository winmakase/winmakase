# Red means: a desk switch misses the import, rewrites user settings or reclaims a manual theme.
# Not in the gate. No application binaries, accounts or installations. This observes commands, not pixels.
# Wants a new Windows: disposable settings, no network
# Must have run: winmakase-omarchy, omarchy
if (!(Test-Path C:\box\winmakase-test-machine.txt)) { throw 'NOT A RESULT: guest only' }
$nic = @([Net.NetworkInformation.NetworkInterface]::GetAllNetworkInterfaces() | Where-Object { $_.NetworkInterfaceType -notin 'Loopback','Tunnel' })
if ($nic.Count -ne 0 -or $env:XDG_STATE_HOME -ne '/t/home/.local/state' -or $env:WINMAKASE_MOUNT -ne 'C:/t') { throw 'NOT A RESULT: need the offline test desktop' }
$port = 'C:\t\cmds\winmakase-omarchy.exe'
$aliasExe = 'C:\t\cmds\omarchy.exe'
foreach ($path in $port,'C:\t\noren\winmakase-hypr.exe','C:\t\noren\hyprctl.exe',$aliasExe) {
    Note "binary $(Split-Path $path -Leaf)" (Get-FileHash -LiteralPath $path).Hash
}
if ((Get-FileHash $aliasExe).Hash -ne (Get-FileHash $port).Hash) { throw 'NOT A RESULT: wrong omarchy alias' }

$root = 'C:\t\run\theme-apps-14'
$palette = 'C:\t\home\.local\state\winmakase\theme-apps\muxel.json'
$dir = Join-Path $env:APPDATA 'alacritty'
if ((Test-Path $root) -or (Test-Path $dir) -or (Test-Path $palette) -or (Get-Command muxel.exe -ErrorAction SilentlyContinue)) {
    throw 'NOT A RESULT: expected fresh guest'
}
$null = New-Item -ItemType Directory -Path $root,$dir -ErrorAction Stop
$config = "$dir\alacritty.toml"
$import = "$dir\omarchy.toml"
[IO.File]::WriteAllText($config,"general.import = ['omarchy.toml'] # keep this line")
$original = (Get-FileHash $config).Hash
# Only accept the three documented forms. Record verbs, never raw command arguments.
$fixture = "$root\muxel.exe"
Add-Type -OutputAssembly $fixture -OutputType ConsoleApplication -ErrorAction Stop -TypeDefinition @'
using System;
using System.IO;
public class ThemeFixture {
    public static int Main(string[] args) {
        string file = @"C:\t\home\.local\state\winmakase\theme-apps\muxel.json";
        string folder = AppDomain.CurrentDomain.BaseDirectory;
        string status = Path.Combine(folder, "status.json");
        string verb = "unexpected";
        if (args.Length >= 2 && args[0] == "ctl" && args[1] == "theme") {
            if (args.Length == 2) {
                verb = "query";
                Console.WriteLine(File.ReadAllText(status));
            } else if (args.Length == 5 && args[2] == "--file" && args[4] == "Winmakase" &&
                       String.Equals(Path.GetFullPath(args[3]), file, StringComparison.OrdinalIgnoreCase) && File.Exists(file)) {
                verb = "file";
                File.Copy(Path.Combine(folder, "ours.json"), status, true);
            } else if (args.Length == 3 && args[2] == "--clear") {
                verb = "clear";
                File.Copy(Path.Combine(folder, "settings.json"), status, true);
            }
        }
        File.AppendAllText(Path.Combine(folder, "calls"), verb + "\n");
        return verb == "unexpected" ? 1 : 0;
    }
}
'@
$env:PATH = "$root;$env:PATH"
if ((Get-Command muxel.exe -CommandType Application).Source -ne $fixture) { throw 'NOT A RESULT: fixture not selected' }
[IO.File]::WriteAllText("$root\settings.json", '{"source":"settings","following":null}')
$ours = @{ source='file'; following=@{ source='file'; path=$palette; name='Winmakase' } }
[IO.File]::WriteAllText("$root\ours.json", ($ours | ConvertTo-Json -Compress))
Copy-Item "$root\settings.json" "$root\status.json"
function Calls {
    try { [IO.File]::ReadAllLines("$root\calls") -join ',' } catch { '' }
}
$script:expectedVerbs = @()
function Expect-Calls([string]$label, [string]$verbs) {
    $script:expectedVerbs += $verbs
    $elapsed = Until 30 { (Calls) -eq ($script:expectedVerbs -join ',') }
    Must "$label fixture commands" ($elapsed -ge 0) (Calls)
}
function Check-Import([string]$name) {
    $source = 'C:\t\home\.local\state\omarchy\current\theme\alacritty.toml'
    Must "$name import matches render" ((Get-FileHash $source -ErrorAction Stop).Hash -eq (Get-FileHash $import -ErrorAction Stop).Hash)
    Check "$name config intact" ((Get-FileHash $config).Hash -eq $original)
}
function Switch-Desk([string]$name, [string]$bg) {
    & $aliasExe theme set $name | Out-Null
    Must "$name switch succeeded" ($LASTEXITCODE -eq 0)
    Expect-Calls $name 'query,file'
    Check-Import $name
    Check "$name import background" ([IO.File]::ReadAllText($import).Contains("background = ""$bg"""))
    $set = [IO.File]::ReadAllText($palette) | ConvertFrom-Json
    Check "$name fixture palette" ($set.themes[0].colors.background -eq $bg)
}

$env:WINMAKASE_THEME_APPS = '0'
& $port build-menu | Out-Null
& $aliasExe theme set gruvbox | Out-Null
Must 'disabled keeps both absent' (!(Test-Path $import) -and !(Test-Path $palette) -and !(Calls))
$env:WINMAKASE_THEME_APPS = '1'
& $port build-menu | Out-Null
Expect-Calls 'start' 'query,file'
Check-Import 'start'
Switch-Desk 'tokyo-night' '#1a1b26'
Switch-Desk 'catppuccin-latte' '#eff1f5'
$env:WINMAKASE_THEME_APPS = '0'
& $port build-menu | Out-Null
Expect-Calls 'off' 'query,clear'
Must 'off removes owned files' ((Until 30 { !(Test-Path $palette) -and !(Test-Path $import) }) -ge 0)

$env:WINMAKASE_THEME_APPS = '1'
& $port build-menu | Out-Null
Expect-Calls 'on again' 'query,file'
# Model picking a theme in Settings. Run the worker synchronously to observe completed decisions.
Copy-Item "$root\settings.json" "$root\status.json" -Force
$before = (Get-FileHash $palette).Hash
& $port theme-muxel | Out-Null
& $port theme-muxel | Out-Null
Check 'manual choice leaves file untouched' ((Get-FileHash $palette).Hash -eq $before)
[IO.File]::WriteAllText($import, '# user edit')
$env:WINMAKASE_THEME_APPS = '0'
& $port give-back | Out-Null
Check 'no follow or clear after manual choice' ((Calls) -eq (($script:expectedVerbs + 'query,query,query') -join ',')) (Calls)
Check 'cleanup drops stale palette' (!(Test-Path $palette))
Check 'cleanup keeps edited import' ([IO.File]::ReadAllText($import) -ceq '# user edit')
Check 'cleanup keeps config' ((Get-FileHash $config).Hash -eq $original)
