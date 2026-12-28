# What a coding agent finds in the window that Omarchy opens for it, and a program of the user's own that a key opens in a terminal: what an ordinary terminal of the user's has, and nothing beside it. A made-up agent makes a commit in a repository of this test's own, with a made-up name and a key made here.
# Red means: the program has the session's surroundings and not the user's. An agent's commit has no name and no signature, ssh finds no key, and its python, sudo and jq are ours. Or it was given more than a terminal has.
# Runs once: nothing in it is a matter of time.
# Must have run: omarchy-agent, omarchy-launch-tui
. C:\t\cmds\plugins.ps1
$utf8 = New-Object Text.UTF8Encoding $false; $work = 'C:\work'; $agent = "$git\agent"; $users = [Environment]::GetFolderPath('UserProfile'); $ssh = "$users\.ssh"; $keygen = "$env:SystemRoot\System32\OpenSSH\ssh-keygen.exe"
function Got([string]$File) { if (Test-Path "$work\$File") { "$(Still "$work\$File")".Trim() } else { 'nothing' } }
function Put([string]$File, [string]$Text) { [IO.File]::WriteAllText($File, $Text, $utf8) }
# Git as in an ordinary terminal, where nobody has set HOME. This one has the session's.
function Users-Git([string]$Words) { $was = $env:HOME; $env:HOME = $null; try { Git-Says $Words } finally { $env:HOME = $was } }
Must 'set-up: whoever is signed in here has no name in Git and no key, so none is touched' (-not (Test-Path "$users\.gitconfig") -and -not (Test-Path $ssh)) $users
try {
  Check-Omarchy 'before'; Put-Git; $null = New-Item -ItemType Directory -Force $work, "$agent\node_modules\agent", "$git\etc"
  Copy-Item C:\git\etc\fstab "$git\etc"; Put "$git\etc\nsswitch.conf" "db_home: env windows cygwin desc`n" # as Git for Windows has them: its sh knows C:\ as /c, and the user's home is Windows'
  $null = New-Item -ItemType Directory $ssh; $said = Native $keygen "-q -t ed25519 -N `"`" -C made-up -f `"$ssh\id_ed25519`""; Must 'set-up: a key is made for this test' ($code -eq 0 -and (Test-Path "$ssh\id_ed25519")) "exit $code $said"
  Put "$ssh\allowed" "noreply@example.org $([IO.File]::ReadAllText("$ssh\id_ed25519.pub"))"
  Put "$users\.gitconfig" "[user]`n`tname = Some One`n`temail = noreply@example.org`n`tsigningkey = ~/.ssh/id_ed25519`n[commit]`n`tgpgsign = true`n[gpg]`n`tformat = ssh`n[gpg `"ssh`"]`n`tallowedSignersFile = ~/.ssh/allowed`n"
  $null = Git-Says "init -q --template= $work\repo"

  # The agent is installed as npm does it: node.exe and two scripts beside it, one for Windows and one for bash. This node.exe notes what it was given,
  # works as Claude Code does, through the user's Git Bash, gets a Ctrl+C and then waits for a key. Under another name it only notes.
  Add-Type -OutputType ConsoleApplication -OutputAssembly "$agent\node.exe" -TypeDefinition @'
using System; using System.Collections; using System.Collections.Generic; using System.Diagnostics; using System.IO; using System.Runtime.InteropServices; using System.Threading;
static class Agent {
  delegate bool Handler(uint what);
  [DllImport("kernel32")] static extern bool SetConsoleCtrlHandler(Handler handler, bool add);
  [DllImport("kernel32")] static extern bool GenerateConsoleCtrlEvent(uint what, uint group);
  static readonly ManualResetEvent heard = new ManualResetEvent(false);
  static readonly Handler hear = delegate { heard.Set(); return true; };
  static void Main(string[] args) {
    string here = AppDomain.CurrentDomain.BaseDirectory, me = Path.GetFileNameWithoutExtension(AppDomain.CurrentDomain.FriendlyName);
    if (args.Length > 1 && args[1] == "auth") me = "auth";
    var has = new List<string>(); foreach (DictionaryEntry e in Environment.GetEnvironmentVariables()) has.Add(e.Key + "=" + e.Value);
    has.Sort(StringComparer.OrdinalIgnoreCase);
    File.WriteAllText(@"C:\work\" + me + "-folder.txt", Environment.CurrentDirectory);
    File.WriteAllLines(@"C:\work\" + me + "-has.txt", has);
    File.WriteAllText(@"C:\work\" + me + "-words.txt", string.Join("|", args));
    if (me != "node") return;
    using (Process bash = Process.Start(new ProcessStartInfo(here + @"..\usr\bin\sh.exe", '"' + here + "work.sh\"") { UseShellExecute = false })) bash.WaitForExit();
    File.WriteAllText(@"C:\work\node-ran.txt", "ran");
    SetConsoleCtrlHandler(hear, true); GenerateConsoleCtrlEvent(0, 0);
    File.WriteAllText(@"C:\work\node-after.txt", heard.WaitOne(10000) ? "went on" : "no Ctrl+C came");
    File.WriteAllText(@"C:\work\node-key.txt", Console.IsInputRedirected || Console.IsOutputRedirected ? "no terminal" : Console.ReadKey(true).KeyChar + " of " + (Console.WindowWidth > 0));
  }
}
'@
  foreach ($n in 'mine', 'plain', 'python') { Copy-Item "$agent\node.exe" "$agent\$n.exe" }
  Put "$agent\claude.cmd" (@'
@ECHO off
GOTO start
:find_dp0
SET dp0=%~dp0
EXIT /b
:start
SETLOCAL
CALL :find_dp0

IF EXIST "%dp0%\node.exe" (
  SET "_prog=%dp0%\node.exe"
) ELSE (
  SET "_prog=node"
  SET PATHEXT=%PATHEXT:;.JS;=;%
)

endLocal & goto #_undefined_# 2>NUL || title %COMSPEC% & "%_prog%"  "%dp0%\node_modules\agent\cli.js" %*

'@ -replace "`r?`n", "`r`n")
  Put "$agent\claude" "#!/bin/sh`nexec '$($agent.Replace('\', '/'))/node.exe' '$agent\node_modules\agent\cli.js' `"`$@`"`n"
  Put "$agent\work.sh" (@'
cd /c/work/repo
git commit --quiet --allow-empty -m 'by an agent' > ../agent-commit.txt 2>&1
git -C /c/work/repo rev-parse --git-dir > ../agent-path.txt 2>&1
for name in python sudo jq; do echo "$name: $(command -v $name)"; done > ../agent-names.txt
'@ -replace "`r", '')
  # On the user's PATH, before Windows' own python.exe, which opens the Store. Explorer hears of it, as from an installer.
  $path = (Get-Item HKCU:\Environment).GetValue('Path', '', 'DoNotExpandEnvironmentNames'); Set-ItemProperty HKCU:\Environment Path "$agent;$path" -Type ExpandString; [Environment]::SetEnvironmentVariable('WINMAKASE_NOBODY', $null, 'User')
  $name = Users-Git 'config --global user.name'; Must 'set-up: in an ordinary terminal Git knows the user''s name' ($name -eq 'Some One') $name
  # What Windows gives a program that the user starts, from Explorer, as every terminal of his is.
  $ms = Until 30 { & "$env:SystemRoot\explorer.exe" "$agent\plain.exe"; (Until 5 { (Got 'plain-has.txt').Contains("$agent;") }) -ge 0 }; Must 'set-up: Windows starts a program for the user' ($ms -ge 0) "after $ms ms, $((Got 'plain-has.txt').Split("`n").Count) variables"

  # ---- The agent, as its key starts it ----
  Set-Location $users; Start-Process C:\t\cmds\omarchy-agent.exe -ArgumentList '--agent', 'claude', '--prompt', "`"first line`nand \`"a second\`", 100%`"" # not -Wait: the window stays open for a key
  $ms = Until 60 { Test-Path "$work\node-ran.txt" }; Shot 'agent'; Must 'the agent runs in a window of its own' ($ms -ge 0) "after $ms ms, words $(Got 'node-words.txt')"
  Check 'its first message arrives whole' ((Got 'node-words.txt') -eq "$agent\node_modules\agent\cli.js|--permission-mode|auto|--|first line`nand `"a second`", 100%") (Got 'node-words.txt')
  $by = Users-Git "-C $work\repo log -1 --format=%an,%G?"
  Check 'its commit has the user''s name, and the signature that the user''s key makes' ($by -eq 'Some One,G') "$by; Git told it: $(Got 'agent-commit.txt')"
  # Beside what a terminal has there is what Omarchy's script hands on, and what a terminal says of itself. Two are Windows' own: the session's name, which came when this Explorer was there already, and a mark that Explorer gives to all it starts.
  $has = (Got 'node-has.txt') -split "`r?`n"; $plain = (Got 'plain-has.txt') -split "`r?`n"; $less = @($plain | Where-Object { $has -cnotcontains $_ -and $_ -notmatch '^__COMPAT_LAYER=' })
  $more = @($has | Where-Object { $plain -cnotcontains $_ -and $_ -notmatch '^(OMARCHY_AGENT_CLAUDE_HOME=$|(TERM|COLORTERM|TERM_PROGRAM|TERM_PROGRAM_VERSION|SESSIONNAME)=)' })
  Check 'it has what a terminal of the user''s has, and nothing beside it' (-not $more -and -not $less) "$($has.Count) variables, a terminal $($plain.Count); beside them: $($more -join ' '); missing: $($less -join ' ')"
  Check 'it works in the user''s own folder' ((Got 'node-folder.txt') -eq $users) (Got 'node-folder.txt')
  Check 'its Git understands a path as bash writes it' ((Got 'agent-path.txt') -match '\.git$') (Got 'agent-path.txt')
  Check 'its python, sudo and jq are not ours' ((Got 'agent-names.txt') -match 'python: \S*/agent/python' -and (Got 'agent-names.txt') -notmatch '/cmds/') (Got 'agent-names.txt')
  $null = Until 15 { Test-Path "$work\node-after.txt" }; Keys 'k'; $null = Until 10 { Test-Path "$work\node-key.txt" }
  Check 'a Ctrl+C is for the agent, which goes on and hears the next key' ((Got 'node-after.txt') -eq 'went on' -and (Got 'node-key.txt') -eq 'k of True') "$(Got 'node-after.txt'), $(Got 'node-key.txt')"

  $null = Native C:\t\cmds\omarchy-agent-account-add.exe 'claude'
  function Sessions([string]$File) { @((Got $File) -split "`r?`n" -match '^(HOME|XDG_\w+|OMARCHY_PATH)=') -join ' ' }
  Check 'the panel signs in where the agent looks for it' ((Got 'auth-words.txt') -match 'auth\|(status|login)$' -and -not (Sessions 'auth-has.txt')) "$(Got 'auth-words.txt') $(Sessions 'auth-has.txt')"

  # ---- As a binding of the user's own has it, { tui = "mine one two" }, and one that is written for bash ----
  Start-Process C:\t\cmds\omarchy-launch-tui.exe -ArgumentList '"mine one two"'; $ms = Until 30 { Test-Path "$work\mine-words.txt" }
  Check 'a program of the user''s own has the same in the terminal that a key opens' ((Got 'mine-words.txt') -eq 'one|two' -and -not (Sessions 'mine-has.txt')) "after $ms ms: $(Got 'mine-words.txt') $(Sessions 'mine-has.txt')"
  Start-Process C:\t\cmds\omarchy-launch-tui.exe -ArgumentList '"echo $HOME > /c/work/session.txt"'; $null = Until 30 { (Got 'session.txt') -match '/' }
  Check 'what is written for bash still has the session''s' ((Got 'session.txt') -match '/t/home$') (Got 'session.txt')

  $line = [IO.File]::ReadAllLines("$ssh\id_ed25519")[1]; $all = @(Get-ChildItem C:\t\home, C:\t\run, $work, "$env:LOCALAPPDATA\winmakase*" -Recurse -File -Force -ErrorAction SilentlyContinue); $found = @($all | Select-String -SimpleMatch $line -List -ErrorAction SilentlyContinue)
  Check 'and the key is nowhere but where the user has it' ($all.Count -gt 20 -and -not $found) "$($all.Count) files read, in $($found.Count): $($found.Filename -join ', ')"
  Check-Omarchy 'after'
} finally { Take-Git; Remove-Item "$users\.gitconfig", $ssh -Recurse -Force -ErrorAction SilentlyContinue }
