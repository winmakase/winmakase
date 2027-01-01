# The two receiving windows and how both picker scenarios judge their contents.
$env:WINMAKASE_MOUNT = 'C:/t'
Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition ([IO.File]::ReadAllText('C:\t\cmds\clip\Clip.cs'))
Add-Type -OutputAssembly C:\t\run\box.exe -OutputType WindowsApplication -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition ([IO.File]::ReadAllText('C:\t\cmds\clip\Box.cs'))
$pickState = 'C:\t\home\.local\state\omarchy'
$pickWords = 'typed where it was meant'
$pickCard = 'Nothing was typed'
$script:made = 0
function Read-It([string]$Path) { try { Still $Path } catch { '' } }
function On-Screen {
  (Read-It "$pickState\notifications\live.json") -match ('"summary": ?"' + [regex]::Escape($pickCard) + '"')
}
function New-Box {
  $script:made++
  $name = "box-$PID-$made"
  $f = "C:\t\run\$name.txt"
  $up = New-Object Threading.EventWaitHandle($false, 'AutoReset', $name)
  try {
    $p = Start-Process C:\t\run\box.exe $f, $name -PassThru
    if (-not $up.WaitOne(20000) -or (Until 5 { $p.Refresh(); $p.MainWindowHandle -ne [IntPtr]::Zero }) -lt 0) {
      throw 'NOT A RESULT: a window of the test did not come'
    }
  } finally { $up.Dispose() }
  [pscustomobject]@{ P = $p; File = $f; Hwnd = '0x{0:x}' -f $p.MainWindowHandle.ToInt64(); Address = 'address:0x{0:x}' -f $p.MainWindowHandle.ToInt64() }
}
function Is-In-Front($Box) { (Front).Process -eq $Box.P.Id }
function Ask([string]$What) { [Desk]::Request($hyprPipe, "dispatch $What") | Out-Null }
function Ask-For($Box) { Ask "hl.dsp.focus({ window = '$($Box.Address)' })" }
function End-Box($Box) {
  if (!$Box.P.HasExited) { $Box.P.Kill() }
  if (!$Box.P.WaitForExit(5000)) { throw 'NOT A RESULT: a receiving window did not close' }
}
function Open-Picker($Meant, $Panel) {
  Ask-For $Meant
  if ((Until 5 { Is-In-Front $Meant }) -lt 0) { throw 'NOT A RESULT: intended box never took focus' }
  $ms = Once { Ipc shell summon $Panel '{}' } $shellOpened
  if ($ms -lt 0 -or (Until 5 { (Front).Process -eq $shell.Id }) -lt 0) {
    throw "NOT A RESULT: $Panel did not open with the keyboard"
  }
}
function Clear-Pick($Meant, $Other) {
  End-Box $Meant
  End-Box $Other
  $Meant.P.Dispose()
  $Other.P.Dispose()
  if (On-Screen) {
    $null = Ipc notifications dismiss $pickCard
    if ((Until 5 { !(On-Screen) }) -lt 0) { throw 'NOT A RESULT: refusal from a previous pick still visible' }
  }
}
function Start-Pickers {
  Check-Omarchy 'before'
  Limit 'the shell answers' (Start-Shell) 30000
  Plain-Wallpaper
  $ms = Until 30 {
    [Clip]::Text($pickWords, '', 0, 0)
    (Until 3 { (Read-It "$pickState\clipboard-history.json").Contains($pickWords) }) -ge 0
  }
  Must 'set-up: the test text is in history' ($ms -ge 0) "$ms ms"
  Must 'set-up: no old refusal card' (!(On-Screen))
}
# With an empty filter Enter picks the first entry in the shipped grid.
$grid = [IO.File]::ReadAllText('C:\t\omarchy\shell\plugins\emojis\emojis.json') | ConvertFrom-Json
$pickers = [ordered]@{ 'omarchy.emojis' = $grid[0].e; 'omarchy.clipboard' = $pickWords }
if (!$grid[0].e) { throw 'NOT A RESULT: empty emoji grid' }

# Box.cs writes on every text change. A lone surrogate becomes U+FFFD.
# Give the second unit a chance to arrive, then read both files afresh.
function Pick-Result($Meant, $Other, [string]$Expected) {
  $ms = Until 15 { (Read-It $Meant.File) -or (Read-It $Other.File) -or (On-Screen) }
  $null = Until 2 {
    $a = Read-It $Meant.File
    $b = Read-It $Other.File
    ($a -and $b) -or "$a$b" -notmatch [char]0xFFFD
  }
  $a = if ([IO.File]::Exists($Meant.File)) { [IO.File]::ReadAllText($Meant.File) } else { '' }
  $b = if ([IO.File]::Exists($Other.File)) { [IO.File]::ReadAllText($Other.File) } else { '' }
  $card = On-Screen
  $kind = if ($a -and $b) { 'split' }
          elseif (!$a -and $Expected.Equals($b)) { 'whole wrong' }
          elseif (!$card -and !$b -and $Expected.Equals($a)) { 'right' }
          elseif ($card -and !$a -and !$b) { 'refused with card' }
          else { 'unexplained' }
  [pscustomobject]@{ Kind = $kind; Detail = "$ms ms, UTF-16 units $($a.Length) intended and $($b.Length) other, card $card" }
}
