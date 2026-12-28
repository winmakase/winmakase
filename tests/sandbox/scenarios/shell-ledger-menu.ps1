# The ledger, part two: every entry of Omarchy's menu, to the leaves. An entry is run by the menu's own code; what it would start
# is written down instead of started. What installs, removes, updates, locks or switches off isn't run at all.
# Not in the gate, as the whole walk takes an evening. The rig's builder runs it once on kit seven; then it is a test of the keyboard's owner, or it goes.
. C:\kit\rig\ledger.ps1
Check-Omarchy 'before'
Open-Ledger; & C:\t\cmds\omarchy-theme-set.exe tokyo-night 2>&1 | Out-Null; Plain-Wallpaper
$born = Get-Date; Limit 'the shell answers' (Start-Shell) 30000
Check 'the ledger sees into the shell' (@((See).bar).Count -ge 10); Rest $born 15 -Quiet

# What the menu shows, worked out by its own code in a second, windowless Quickshell, and what Omarchy has in all.
New-Item -ItemType Directory -Force C:\t\run\tree | Out-Null; Copy-Item C:\t\omarchy\shell\plugins\menu\MenuModel.js C:\t\run\tree\
[IO.File]::WriteAllText('C:\t\run\tree\shell.qml', @'
import QtQuick
import Quickshell
import Quickshell.Io
import "MenuModel.js" as MenuModel
ShellRoot {
  FileView { id: shipped; path: Quickshell.env("OMARCHY_PATH") + "/default/omarchy/omarchy-menu.jsonc"; blockLoading: true }
  FileView { id: own; path: Quickshell.env("HOME") + "/.config/omarchy/extensions/omarchy-menu.jsonc"; blockLoading: true }
  Component.onCompleted: {
    var m = MenuModel.mergeMenuSources(MenuModel.parseMenuJsonc(shipped.text()), MenuModel.parseMenuJsonc(own.text()), "Go"), all = MenuModel.mergeMenuSources(MenuModel.parseMenuJsonc(shipped.text()), MenuModel.parseMenuJsonc("{}"), "Go")
    function say(what, e, id) { console.log(what + "|" + JSON.stringify({ id: id, parent: e.parent, label: e.label, action: e.action || "", provider: e.provider || "", when: e.when || "" }) + "|") }
    function walk(parent) {
      for (var i = 0; i < m.itemOrder.length; i++) {
        var id = m.itemOrder[i], e = m.items[id]
        if (!e || id === "root" || e.parent !== parent || !MenuModel.isVisible(m.items, m.itemOrder, {}, e, 0)) continue
        say("ROW", e, id); walk(id)
      }
    }
    walk("root"); for (var i = 0; i < all.itemOrder.length; i++) if (all.itemOrder[i] !== "root") say("ALL", all.items[all.itemOrder[i]], all.itemOrder[i])
    console.log("TREE-END")
  }
}
'@)
$p = Start-Process C:\t\qs\bin\quickshell.exe -ArgumentList '--no-color -p /t/run/tree/shell.qml' -PassThru -NoNewWindow -RedirectStandardOutput "$Out\tree.txt" -RedirectStandardError "$Out\tree.err.txt"
Until 40 { $p.HasExited -or (Select-String -Path "$Out\tree.txt" -Pattern 'TREE-END' -Quiet) } | Out-Null; if (-not $p.HasExited) { $p.Kill(); $p.WaitForExit(5000) | Out-Null }
$tree = @(Get-Content "$Out\tree.txt" -Encoding UTF8); $read1 = { param($what) foreach ($l in $tree) { if ($l -match "$what\|(\{.*\})\|") { $Matches[1] | ConvertFrom-Json } } }
$rows = @(& $read1 'ROW'); $all = @(& $read1 'ALL')
Check 'the menu could be read' ($rows.Count -gt 50 -and $all.Count -gt 200) "$($rows.Count) entries shown on Windows, $($all.Count) in Omarchy"
foreach ($e in $all | Where-Object { $_.id -notin $rows.id }) { Record "menu $($e.id)" $e.label 'not there' $(if ($e.when) { "not in the menu now. Omarchy shows it when: $($e.when). Windows may leave it out for good" } else { 'left out on Windows' }) @{ behind = @($(if ($e.action) { $e.action } else { 'a menu' })) } }

$parents = @($rows | ForEach-Object { $_.parent } | Select-Object -Unique)
# The same entry as in Omarchy, or one that does something else here?
function Kind($Row) { $o = $all | Where-Object { $_.id -eq $Row.id } | Select-Object -First 1; if (-not $o) { ', added for Windows' } elseif ($o.action -ne $Row.action -and -not ($Row.id -in $parents)) { ', changed for Windows' } else { '' } }
foreach ($m in @([pscustomobject]@{ id = 'root'; label = 'Go'; action = ''; provider = '' }) + @($rows | Where-Object { $_.id -in $parents -or ($_.provider -and -not $_.action) })) {
  $kids = @($rows | Where-Object { $_.parent -eq $m.id })
  Step "menu $($m.id)" 'opens' { & C:\t\cmds\omarchy-menu.exe summon $m.id 2>&1 | Out-Null } 1.5 { param($b, $a) $t = Texts $a.windows; if (-not $t) { return 'wrong: no menu opened' }; $s = $t -join '|'; $lost = @($kids | Where-Object { -not $s.Contains($_.label) }); if ($kids.Count -and $lost.Count -eq $kids.Count) { "wrong: none of its $($kids.Count) entries shows" } elseif (-not $kids.Count -and $t.Count -lt 3) { 'empty: a menu with nothing in it' } else { "works: $(if ($kids) { "$($kids.Count - $lost.Count) of $($kids.Count) entries in view" } else { "$($t.Count) texts" })" } }
  Close-All
}
$never = '^(install|remove|update|system)(\.|$)|reset|reinstall|uninstall|delete'
foreach ($r in $rows | Where-Object { $_.action }) {
  $item = "menu $($r.id)"
  if ($r.id -match $never) { Record $item $r.label 'not run' "it would run: $($r.action)" @{ behind = @($r.action) }; continue }
  $was = Settings
  Step $item "$($r.label)$(Kind $r)" { & C:\t\cmds\omarchy-menu.exe summon $r.id 2>&1 | Out-Null } 2.5 $(if ($r.label -match [char]0x2713) { { param($b, $a) 'works: it is the setting already' } } else { $null }); $items[$items.Count - 1].behind = @($r.action) + @($items[$items.Count - 1].behind); Close-All
  # Omarchy leaves the clock's formats out while the bar stands upright, so it goes back up before their turn.
  if ($r.id -match 'top-bar\.position\.(left|right|bottom)$') { & C:\t\cmds\omarchy-bar.exe position top 2>&1 | Out-Null; Start-Sleep 2 }
  if ($r.id -eq 'appearance.dock.visibility.off') { & C:\t\cmds\omarchy-dock.exe visibility always 2>&1 | Out-Null; Start-Sleep 2 }
  if ($r.id -eq 'appearance.top-bar.hide') { & C:\t\cmds\omarchy-toggle-bar.exe 2>&1 | Out-Null; Start-Sleep 2 }
}
Close-Ledger
