# Makes a kit's one-button installer out of its zip, for installer/v2/setup.ps1: Inno Setup is not installed on the PC that signs, and nothing in here can sign.
# Red means: there is no installer for this kit.
# Not in the gate, as it makes a file for the gate and asks nothing of the kit. installer/v2/setup.ps1 runs it.
. C:\kit\rig\session-tools.ps1
. C:\t\install\session.ps1
. C:\t\install\installer.ps1
# Inno's own uninstaller, once it has been signed. Without one Inno writes it out, unsigned, and makes nothing yet.
New-Item -ItemType Directory -Force C:\signed | Out-Null; Copy-Item C:\t\install\inno\signed\*.e32 C:\signed -ErrorAction SilentlyContinue
$said = Compile 'C:\signed'; $made = if ($said -match '^SIGN (.+)$') { $Matches[1] } else { $said }; $there = [bool]$made -and (Test-Path -LiteralPath $made)
if ($there) { Copy-Item -LiteralPath $made $Out }
Check 'Inno Setup made the installer, or its uninstaller for somebody to sign' $there $said
