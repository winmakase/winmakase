# Read both the rule and the window's actual alpha, first in front and then behind.
# A named fixture proves only the class match. The four Windows programs are real.
# Must have run: winmakase-hypr
. C:\t\tiler\behind.ps1
. C:\t\hypr\tools.ps1
. $asNoren
. C:\t\tiler\apps.ps1
. C:\t\cmds\plugins.ps1
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class GlassRead {
  [DllImport("user32", EntryPoint="GetWindowLongPtrW")] static extern IntPtr Style(IntPtr h, int n);
  [DllImport("user32")] static extern bool IsWindow(IntPtr h);
  [DllImport("user32", EntryPoint="GetClassLongPtrW")] static extern UIntPtr ClassBits(IntPtr h, int n);
  [DllImport("user32", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h,System.Text.StringBuilder b,int n);
  public static string Info(long h) {
    IntPtr w = new IntPtr(h); var b = new System.Text.StringBuilder(160);
    GetClassName(w,b,160);
    return b.ToString()+" dc="+(ClassBits(w,-26).ToUInt64() & 96);
  }
  [DllImport("user32")] static extern bool GetLayeredWindowAttributes(IntPtr h,out uint key,out byte alpha,out uint flags);
  public static int Alpha(long h) {
    IntPtr w = new IntPtr(h); uint key, flags; byte a;
    if(!IsWindow(w)) return -2;
    if((Style(w,-20).ToInt64() & 0x80000)==0) return 255;
    if(!GetLayeredWindowAttributes(w,out key,out a,out flags) || (flags & 2)==0) return -1;
    return a;
  }
  [DllImport("user32", CharSet=CharSet.Unicode)] static extern IntPtr GetProp(IntPtr h,string name);
  public static long Mark(long h) { return GetProp(new IntPtr(h),"noren-glass").ToInt64(); }
  public static bool Layered(long h) { return (Style(new IntPtr(h),-20).ToInt64() & 0x80000)!=0; }
}
'@
$subjects = [ordered]@{}
$programs = @()
function Windows-Here { @(Hyprctl clients | ForEach-Object { $_ }) }
function Named-Class([string]$Class) { Windows-Here | Where-Object { $_.class -eq $Class } | Select-Object -First 1 }
function Address-Of([long]$H) { '0x' + $H.ToString('x') }
function Find-Client([long]$H) { Windows-Here | Where-Object { [Convert]::ToInt64($_.address,16) -eq $H } | Select-Object -First 1 }
function Real-Subject([string]$Label,[string]$Class) {
    $t = Until 14 { Named-Class $Class }
    if ($t -lt 0) { Note "no client $Label" ((Windows-Here | ForEach-Object { $_.class }) -join ','); return }
    $subjects[$Label] = [Convert]::ToInt64((Named-Class $Class).address,16)
    Note "native $Label" ([GlassRead]::Info($subjects[$Label]))
}
function Sample-App([string]$Image,[string]$Label) {
    $copy = "C:\t\sample\$Image.exe"
    Copy-Item $tryApp $copy
    $original = $script:tryApp
    $script:tryApp = $copy
    try { $app = Open-App "sample$($subjects.Count)" 'at=100,100,600,350' }
    finally { $script:tryApp = $original }
    $script:programs += $app
    $h = $app.Handle
    if ((Until 5 { Find-Client $h }) -ge 0) { $subjects[$Label] = $h }
    else { Note "no client $Label" 'test form' }
}
function Pick-Client([long]$H) {
    $addr = Address-Of $H
    Hypr-Do "hl.dsp.focus({ window = 'address:$addr' })"
    (Until 3 { [Desk]::GetForegroundWindow().ToInt64() -eq $H -and (Hyprctl activewindow).address -eq $addr }) -ge 0
}
function Measure-Clients([string]$Choice) {
    $rows = @()
    foreach ($label in $subjects.Keys) {
        $h = $subjects[$label]
        $c = Find-Client $h
        if (!$c) { throw "lost $label during $Choice" }
        # The rule still says 0.75. With Glassy, the floating fixture must
        # stay solid in both focus states (docs/limits.md, Window Opacity).
        $solidFloat = $Choice -eq 'glassy' -and $label -eq '1Password-fixture'
        if ($solidFloat) {
            Check 'Glassy subject is the floating 1Password fixture' ($c.floating -and $c.class -eq '1password') "class $($c.class), floating $($c.floating)" | Out-Host
        }
        $addr = $c.address
        $active = [Desk]::Request($hyprPipe,"getprop address:$addr opacity").Trim()
        $idle = [Desk]::Request($hyprPipe,"getprop address:$addr opacity_inactive").Trim()
        $expected = if ($Choice -eq 'glassy') { '0.75','0.75' }
                    elseif ($Choice -eq 'opaque' -or ($label -eq 'plain-fixture' -and $Choice -eq 'default')) { '1','1' }
                    else { '0.985','0.96' }
        $pair = foreach ($on in $true,$false) {
            $goal = if ($on) { $h } else { $control.Handle }
            $ref = if ($on) { $active } else { $idle }
            $asked = if ($ref -match '^[0-9.]+$') { [int]([double]$ref * 255) } else { -99 }
            if ($solidFloat) { $asked = 255 }
            # tmp-tiler-mintty-1228-1228-221410. With no manager, mintty
            # dropped the layer on six focus changes. First require the actual
            # alpha with focus held still. Only then let it remove the layer.
            $mintty = $label -eq 'mintty-real' -and $asked -ne 255
            if ($mintty) {
                $before = if ($on) { $control.Handle } else { $h }
                $prior = if ($on) { $idle } else { $active }
                $alpha = [int]([double]$prior * 255)
                $focused = Pick-Client $before
                Hypr-Do "hl.dsp.window.set_prop({ window = 'address:$addr', prop = 'opaque', value = 'true' })"
                $solid = Until 2 { ![GlassRead]::Layered($h) }
                Hypr-Do "hl.dsp.window.set_prop({ window = 'address:$addr', prop = 'opaque', value = 'false' })"
                $faded = Until 2 { [GlassRead]::Alpha($h) -eq $alpha -and [GlassRead]::Layered($h) }
                $proved = $focused -and $solid -ge 0 -and $faded -ge 0 -and [Desk]::GetForegroundWindow().ToInt64() -eq $before
                Check "$Choice mintty receives $alpha before changing focus to front=$on" $proved ([GlassRead]::Alpha($h)) | Out-Host
            }
            $got = Pick-Client $goal
            $layer = $asked -ne 255 -or $label -eq 'console-real'
            $seen = Until 2 { [GlassRead]::Alpha($h) -eq $asked -and [GlassRead]::Layered($h) -eq $layer }
            $a = [GlassRead]::Alpha($h)
            $valid = $got -and [Desk]::GetForegroundWindow().ToInt64() -eq $goal
            $want = if ($on) { $expected[0] } else { $expected[1] }
            $actual = "$a/$([int][GlassRead]::Layered($h))/$([int]$valid)"
            $ok = $valid -and $ref -eq $want -and $seen -ge 0 -and $a -eq $asked -and [GlassRead]::Layered($h) -eq $layer
            if ($solidFloat) { $ok = $ok -and [GlassRead]::Mark($h) -eq 0 }
            if ($mintty -and $proved -and $a -eq 255 -and ![GlassRead]::Layered($h)) {
                $ok = $valid -and $ref -eq $want
            }
            Check "$Choice $label front=$on" $ok "rule $ref, alpha/layer/focus $actual, mark $([GlassRead]::Mark($h))" | Out-Host
            $actual
        }
        $rows += "$Choice,$label,$($c.class),$($c.tags -join '+'),$active,$idle,$($pair -join ',')"
    }
    $rows | Add-Content "$Out\alpha.csv"
    Note $Choice ($rows -join ' | ')
}
function Menu-Choice([string]$Choice) {
    $cmd = 'omarchy-hyprland-window-transparency'
    $said = Bash "$cmd $Choice"
    $exitCode = $script:code
    $value = Bash $cmd
    Note "action $Choice" "exit $exitCode, reads $value, output $said"
    Check "selection reads $Choice" ($value -eq $Choice -and $exitCode -eq 0) "exit $exitCode, reads $value"
}
$null = New-Item -ItemType Directory -Force C:\t\sample
Note 'session helpers' (Native 'C:\t\cmds\winmakase-omarchy.exe' 'lay-out-git')
$control = Open-App 'neutral' 'at=50,60,510,350'
Start-Hypr
Must 'neutral managed window' ((Until 10 { Find-Client $control.Handle }) -ge 0)
if (Get-Command wt.exe -ErrorAction SilentlyContinue) {
    Start-Process wt.exe -ArgumentList '-w', 'new', 'cmd', '/k', 'title opacityterm'
    Real-Subject 'WT-real' 'WindowsTerminal'
}
Start-Process "$env:SystemRoot\System32\conhost.exe" -ArgumentList 'cmd.exe /k title opacityconsole'
Real-Subject 'console-real' 'cmd'
if (Named-Class 'conhost') { Real-Subject 'conhost-real' 'conhost' }
Start-Process explorer.exe -ArgumentList 'C:\t\sample'
Real-Subject 'files-real' 'explorer'
$mint = Get-Command mintty.exe -ErrorAction SilentlyContinue
if ($mint) {
    Start-Process $mint.Source -ArgumentList '/usr/bin/bash.exe -i'
    Real-Subject 'mintty-real' 'mintty'
}
Must 'all four real clients present' ($subjects.Contains('WT-real') -and $subjects.Contains('console-real') -and $subjects.Contains('files-real') -and $subjects.Contains('mintty-real')) ($subjects.Keys -join ' ')
Sample-App '1Password' '1Password-fixture'
Sample-App 'Alacritty' 'Alacritty-fixture'
Sample-App 'wezterm-gui' 'wezterm-fixture'
Sample-App 'folio' 'folio-fixture'
Sample-App 'omawrite' 'omawrite-fixture'
Sample-App 'plain' 'plain-fixture'
Must 'all class fixtures managed' ($programs.Count -eq 6 -and $subjects.Count -ge 10) ($subjects.Keys -join ' ')
'choice,label,class,tags,ruleFront,ruleBack,frontAlphaLayerFocus,backAlphaLayerFocus' | Set-Content "$Out\alpha.csv"
Note 'config' "$(Hyprctl configerrors)"
Note 'control style' ([GlassRead]::Info($control.Handle))
Measure-Clients 'default'
$null = Pick-Client $subjects['plain-fixture']
Note 'per-window command' (Bash 'omarchy-hyprland-window-transparency-toggle')
Measure-Clients 'tagged'
foreach ($choice in 'opaque','glassy','transparent') {
    Menu-Choice $choice
    Measure-Clients $choice
    if ($choice -eq 'glassy') {
        # The two numbers in Omarchy's rule leave full screen at one.
        $h = $subjects['plain-fixture']
        Must 'the test tile has the keyboard' (Pick-Client $h)
        Press 'Super+F'
        $full = Until 5 { (Find-Client $h).fullscreen -eq 2 -and [GlassRead]::Alpha($h) -eq 255 -and ![GlassRead]::Layered($h) }
        Check 'a full-screen tile is solid' ($full -ge 0) ([GlassRead]::Alpha($h))
        Press 'Super+F'
        Must 'the tile fades again' ((Until 5 { (Find-Client $h).fullscreen -eq 0 -and [GlassRead]::Alpha($h) -eq 191 }) -ge 0)
        $screen = [Windows.Forms.Screen]::PrimaryScreen.Bounds
        $game = Open-App 'plays' "bare active at=0,0,$($screen.Width),$($screen.Height)"
        Bring-Up 'noren-try plays'
        Check 'a window born covering the monitor keeps its own style' ([GlassRead]::Alpha($game.Handle) -eq 255 -and ![GlassRead]::Layered($game.Handle)) ([GlassRead]::Alpha($game.Handle))
        $null = $game.Process.CloseMainWindow()
        Must 'the monitor is free again' ($game.Process.WaitForExit(5000))
    }
}
$null = Pick-Client $subjects['plain-fixture']
Note 'remove per-window choice' (Bash 'omarchy-hyprland-window-transparency-toggle')
Check 'back to the default drawing style on an ordinary tile' ((Until 5 { ![GlassRead]::Layered($subjects['plain-fixture']) }) -ge 0)
