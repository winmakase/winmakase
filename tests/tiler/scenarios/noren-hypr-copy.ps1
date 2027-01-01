# A folder tiles. Its file transfer must leave that tile alone.
# Must have run: winmakase-hypr
# Wants a new Windows: own temporary folder and clipboard, Explorer with ordinary rights
# Takes long: -Person signs in again, then Explorer copies a large file and 3000 small ones.
if (!(Test-Path C:\box\winmakase-test-machine.txt) -or !$rigPerson) { throw 'NOT A RESULT: guest with -Person only' }
. C:\t\tiler\behind.ps1
. C:\t\hypr\tools.ps1
. $asNoren
Add-Type -AssemblyName System.Windows.Forms

function By-Handle([long]$H) {
    Hyprctl clients | ForEach-Object { $_ } | Where-Object { $_.address -eq ('0x' + $H.ToString('x')) } | Select-Object -First 1
}
$bench = Join-Path 'C:\t\run' ('transfer-' + [guid]::NewGuid().ToString('N'))
$fromDir = "$bench\from"; $toDir = "$bench\to"
$null = New-Item -ItemType Directory -Path $fromDir,$toDir -Force
$buf = New-Object byte[] 1MB
(New-Object Random).NextBytes($buf)
$large = [IO.File]::Create("$fromDir\large.bin")
try { for ($i = 0; $i -lt 256; ++$i) { $large.Write($buf,0,$buf.Length) } } finally { $large.Dispose() }
# A single file can finish before Explorer shows progress.
for ($i = 1; $i -le 3000; ++$i) { [IO.File]::WriteAllText("$fromDir\$i.txt",'fixture') }
Start-Hypr
$browser = New-Object -ComObject Shell.Application
$browser.Open($toDir)
$ready = Until 12 {
    $script:folderView = @($browser.Windows() | Where-Object { $_.Document.Folder.Self.Path -eq $toDir })[0]
    $folderView -and (Front).Handle -eq $folderView.HWND -and (By-Handle $folderView.HWND)
}
Must 'set-up: the empty destination is in front' ($ready -ge 0)
$folder = Front
Check 'the folder tiles' ($folder.Class -eq 'CabinetWClass' -and !(By-Handle $folder.Handle).floating)
$files = New-Object Collections.Specialized.StringCollection
$files.AddRange([IO.Directory]::GetFiles($fromDir))
[Windows.Forms.Clipboard]::SetFileDropList($files)
Must 'set-up: paste goes to the destination' ((Front).Handle -eq $folder.Handle -and $folderView.Document.Folder.Self.Path -eq $toDir)
Chord @(0x11,0x56)
$shown = Until 30 {
    $script:transfer = [Desk]::Visible() | Where-Object { $_.Class -eq 'OperationStatusWindow' -and $_.Process -eq $folder.Process } | Select-Object -First 1
    if ($transfer) { $script:progressClient = By-Handle $transfer.Handle; $progressClient }
}
Must 'set-up: Explorer showed the transfer as a separate client' ($shown -ge 0)
Check 'the transfer floats' $progressClient.floating "OperationStatusWindow, floating=$($progressClient.floating)"
$finished = Until 65 { [Desk]::Visible().Handle -notcontains $transfer.Handle }
Check 'the large file arrived intact' ($finished -ge 0 -and (Test-Path "$toDir\large.bin") -and (Get-FileHash "$fromDir\large.bin").Hash -eq (Get-FileHash "$toDir\large.bin").Hash)
