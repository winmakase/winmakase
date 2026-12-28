# Plugins that somebody has added, for the scenarios that try bad ones.
$config = "$data\home\.config\omarchy"; $settings = "$config\shell.json"
# A service, which is loaded when it is switched on. $Of names the part of Omarchy's that it says it replaces: the background is loaded first of all.
function Make-Plugin([string]$Id, [string]$Name, [string]$Does, [string]$Of = '') {
  New-Item -ItemType Directory -Force "$config\plugins\$Id" | Out-Null; $m = [ordered]@{ schemaVersion = 1; id = $Id; name = $Name; version = '1.0.0'; author = 'test'; description = 'For a test'; kinds = @('service'); entryPoints = @{ service = 'Service.qml' } }; if ($Of) { $m.omarchy = @{ clonedFrom = $Of } }
  [IO.File]::WriteAllText("$config\plugins\$Id\manifest.json", (ConvertTo-Json $m -Depth 5)); [IO.File]::WriteAllText("$config\plugins\$Id\Service.qml", "import QtQuick`nItem {`n  property var shell: null`n  property var manifest: null`n  $Does`n}`n")
}
# Omarchy's own settings with these switched on, and one that somebody has changed.
function Switch-On([string[]]$Ids) { $j = Get-Content "$app\omarchy\config\omarchy\shell.json" -Raw | ConvertFrom-Json; $j.idle.screensaver = 151; $j | Add-Member -Force plugins @($Ids | ForEach-Object { @{ id = $_ } }); [IO.File]::WriteAllText($settings, (ConvertTo-Json $j -Depth 20)) }
function Are-On { $j = Get-Content $settings -Raw | ConvertFrom-Json; @($j.plugins | ForEach-Object { if ($_.id) { $_.id } else { $_ } } | Where-Object { $_ -like 'test.*' }) -join ' ' }
function Check-Off([string]$When) {
  $j = Get-Content $settings -Raw | ConvertFrom-Json; $on = Are-On; $all = (Get-Content $settings -Raw) -match 'test\.'; Check "they are off $When, and the rest of the settings is as it was" (-not $on -and -not $all -and $j.idle.screensaver -eq 151 -and @($j.bar.layout.right).Count -gt 5) "on: '$on'; the screensaver after $($j.idle.screensaver) s, $(@($j.bar.layout.right).Count) things on the right"
  $k = "$settings.with-plugins"; Check "and a copy with them is kept $When" ((Test-Path $k) -and (Get-Content $k -Raw) -match 'test\.') $k
}
