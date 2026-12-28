# The stand-in's own hypr-alttab with Noren behind it: which windows are in Windows' Alt+Tab, and what an agent opens. Whether a window
# is in sight is read from the stacking order there, as Noren cloaks nothing. So the stand-in leaves Windows' lists alone, and what its
# scenario expects of them changes:
# - with no word in config.toml Alt+Tab is Omarchy's, which steps through this workspace and shows nothing;
# - with alt_tab = "windows" Windows lists every window, whatever workspace it is on, before and after we have gone.
# An open special workspace is over the regular one, as it is on Hyprland.
. C:\t\tiler\behind.ps1
$every = "@('one', 'two', 'three', 'agents', 'codex')"
. (Behind 'hypr-alttab' @(
    @('static volatile bool stop; static Thread t;', '[DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n); static bool Backdrop(IntPtr h) { var s = new StringBuilder(64); GetClassNameW(h, s, 64); return s.ToString() == "noren-backdrop"; } static volatile bool stop; static Thread t;'),
    @('bool now = false; EnumWindows(delegate(IntPtr h, IntPtr l) { if (IsWindowVisible(h) && Title(h) == wanted && !Hyp_Cloaked(h)) now = true; return true; }, IntPtr.Zero);', 'bool now = false, under = false; EnumWindows(delegate(IntPtr h, IntPtr l) { if (!IsWindowVisible(h)) return true; if (Title(h) == wanted) { if (!under && !Hyp_Cloaked(h)) now = true; } else if (!under && Backdrop(h)) under = true; return true; }, IntPtr.Zero);'),
    # The setting comes first, with a step before it for what happens without one.
    @('Lists ''on workspace 2'' @(''three'')', 'Press ''Caps+1''; Until 3 { (Workspace) -eq 1 } | Out-Null; Start-Sleep 1; Steps ''with no word in config.toml''; Give-Alt-Tab ''windows''; Press ''Caps+2''; Until 3 { (Workspace) -eq 2 } | Out-Null; Start-Sleep 1; Lists ''on workspace 2'' @(''one'', ''two'', ''three'')'),
    @('Lists ''on workspace 1'' @(''one'', ''two'')', 'Lists ''on workspace 1'' @(''one'', ''two'', ''three'')'),
    @('Lists ''after a hidden window called for attention'' @(''one'', ''two'')', 'Lists ''after a hidden window called for attention'' @(''one'', ''two'', ''three'')'),
    @('Lists ''after Explorer started again'' @(''one'', ''two'')', 'Lists ''after Explorer started again'' @(''one'', ''two'', ''three'')'),
    @('Lists ''with an agent at work'' @(''one'', ''two'')', 'Lists ''with an agent at work'' @(''one'', ''two'', ''three'', ''agents'')'),
    @('Lists ''with special:agent open'' @(''agents'', ''codex'')', "Lists 'with special:agent open' $every"),
    @('Lists ''given back to Windows'' @(''one'', ''two'')', "Lists 'given back to Windows' $every"),
    @('Lists ''after a new start'' @($all | Where-Object { (Home-Of $_) -eq "$(Workspace)" })', 'Lists ''after a new start'' $all'),
    @('Lists ''after a hard kill and a new start'' (& $there)', 'Lists ''after a hard kill and a new start'' $all'),
    # Used from the start here, so moved up.
    @('function Loads {', 'function Give-Alt-Tab([string]$To) { $n = Loads; Set-Content $config "[keys]`nalt_tab = `"$To`"" -Encoding ascii; $ms = Until 15 { (Loads) -gt $n }; Start-Sleep 1; Check "a config that says $To is read by itself" ($ms -ge 0) "after $ms ms" }
function Steps([string]$When) {
  $from = Active; [Hyp]::Key(0xA4, $true); Start-Sleep -Milliseconds 40; [Hyp]::Key(9, $true); [Hyp]::Key(9, $false); Start-Sleep -Milliseconds 700; $class = [Desk]::Describe([Desk]::GetForegroundWindow()).Class; Shot ''by-itself''; [Hyp]::Key(0xA4, $false); Start-Sleep -Milliseconds 400
  Check "$($When): Alt+Tab is Omarchy''s, it steps to this workspace''s next window and shows nothing" ($class -like ''WindowsForms*'' -and (Active) -ne $from -and (Active) -in ''one'', ''two'' -and (Foreground) -eq (Active)) "$from to $(Active), in front with Alt held: $class"
}
Remove-Item $config -ErrorAction SilentlyContinue
function Loads {'),
    @('Until 8 { -not (Get-Process glazewm -ErrorAction SilentlyContinue) }', 'Until 8 { -not (Get-Process winmakase-hypr, glazewm -ErrorAction SilentlyContinue) }')
  ))
