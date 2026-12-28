# Red means: an emoji that is picked, or a text pasted from the history, goes into another window than the one the user was in when he opened the list.
# Runs once: who has the keyboard when the list closes is settled before the pick, and of the round where it isn't either end is right.
# Must have run: quickshell, winmakase-hypr, wl-paste
# Omarchy types into whatever has the keyboard once its panel has gone. Ours names the window that was meant, and types there or not at all (docs/plans/v2/owners.md).
$env:WINMAKASE_MOUNT = 'C:/t'
Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition ([IO.File]::ReadAllText('C:\t\cmds\clip\Clip.cs'))
Add-Type -OutputAssembly C:\t\run\box.exe -OutputType WindowsApplication -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition ([IO.File]::ReadAllText('C:\t\cmds\clip\Box.cs'))
$state = 'C:\t\home\.local\state\omarchy'; $words = 'typed where it was meant'; $title = 'Nothing was typed'
function Read-It([string]$Path) { try { Still $Path } catch { '' } }
function On-Screen { [regex]::Matches((Read-It "$state\notifications\live.json"), '"summary": ?"' + [regex]::Escape($title)).Count }
function Is-In-Front($Box) { "$((Front).Process)" -eq "$($Box.P.Id)" }
$script:made = 0
# A window of the test's own with a box to type in, and the file it keeps of what is in there. It says itself when it has come to the front: in a machine that has just started it did so after the test had gone
# back to the first one, and the emoji went where the test did not know it was (cmds-type-this-1226-064709 and -074738).
function New-Box { $script:made++; $f = "C:\t\run\box-$made.txt"; Remove-Item $f -ErrorAction SilentlyContinue; $up = New-Object Threading.EventWaitHandle($false, 'AutoReset', "box-$PID-$made"); $p = Start-Process C:\t\run\box.exe $f, "box-$PID-$made" -PassThru; if (-not $up.WaitOne(20000) -or (Until 5 { $p.Refresh(); $p.MainWindowHandle -ne [IntPtr]::Zero }) -lt 0) { throw 'NOT A RESULT: a window of the test did not come' }; [pscustomobject]@{ P = $p; File = $f; Hwnd = '0x{0:x}' -f $p.MainWindowHandle.ToInt64(); Address = 'address:0x{0:x}' -f $p.MainWindowHandle.ToInt64() } }
function Ask([string]$What) { [Desk]::Request($hyprPipe, "dispatch $What") | Out-Null }
function Ask-For($Box) { Ask "hl.dsp.focus({ window = '$($Box.Address)' })" }
function Go-To($Box) { Ask-For $Box; if ((Until 5 { Is-In-Front $Box }) -lt 0) { throw "NOT A RESULT: the test's own window did not get the keyboard, $(Say-Front (Front)) has it" } }
function End-Box($Box) { if (-not $Box.P.HasExited) { $Box.P.Kill(); [void]$Box.P.WaitForExit(5000) } }
function Opens([string]$Panel) { $ms = Once { Ipc shell summon $Panel '{}' } $shellOpened; Must "$Panel opens, with the keyboard" ($ms -ge 0 -and (Until 5 { (Front).Process -eq $shell.Id }) -ge 0) "$ms ms, in front $(Say-Front (Front))" }
function Pick { Pause 300 'somebody who sees the first one and wants it'; Keys '{ENTER}' }
# What can come of a pick: it is in one of the boxes, or a card says that it is in none. An emoji comes in two halves, and a box with only one has U+FFFD in its file.
function Came-Of($Meant, $Other) {
  $ms = Until 15 { (Read-It $Meant.File) -or (Read-It $Other.File) -or (On-Screen) }; $whole = (Until 2 { "$(Read-It $Meant.File)$(Read-It $Other.File)" -notmatch [char]0xFFFD }) -ge 0
  [pscustomobject]@{ Ms = $ms; Text = (Read-It $Meant.File); Meant = (Read-It $Meant.File).Length; Other = (Read-It $Other.File).Length; Whole = $whole; Card = (On-Screen) -gt 0 }
}
function Say-It($Got) { "after $($Got.Ms) ms: $($Got.Meant) letters where it was meant, $($Got.Other) in the other window, whole: $($Got.Whole), a card: $($Got.Card)" }
function Away { $null = Ipc notifications dismiss $title; $null = Until 5 { -not (On-Screen) } }

Check-Omarchy 'before'
Limit 'the shell answers' (Start-Shell) 30000; Plain-Wallpaper
$ms = Until 30 { [Clip]::Text($words, '', 0, 0); (Until 3 { (Read-It "$state\clipboard-history.json").Contains($words) }) -ge 0 }; Must 'set-up: there is a text in the history' ($ms -ge 0) "$ms ms"
foreach ($c in @('an emoji', 'omarchy.emojis'), @('a text from the history', 'omarchy.clipboard')) {
  $what, $panel = $c
  # Nobody comes in between.
  $meant = New-Box; $other = New-Box; Go-To $meant; Opens $panel; Pick; $got = Came-Of $meant $other; Shot "$panel-plain"
  Check "$what goes into the window he was in" ($got.Meant -gt 0 -and $got.Whole -and ($panel -eq 'omarchy.emojis' -or $got.Text -ceq $words) -and $got.Other -eq 0 -and -not $got.Card) (Say-It $got); End-Box $meant; End-Box $other; Away

  # Another window has the keyboard once the list has closed. While a list is open Noren leaves the window he was in the active one for as long as it can be seen, so he goes to the workspace of the other one first.
  # That is settled before the pick, and the test has not to be quicker than the typing, which takes 30 ms.
  $meant = New-Box; $other = New-Box; Ask "hl.dsp.window.move({ workspace = '2', follow = false, window = '$($other.Address)' })"; Go-To $meant; Opens $panel; Ask "hl.dsp.focus({ workspace = '2' })"
  if ((Until 5 { (Hyprctl activewindow).address -eq $other.Hwnd }) -lt 0 -or (Front).Process -ne $shell.Id) { throw "NOT A RESULT: with $panel open the active window is $((Hyprctl activewindow).address) and not $($other.Hwnd), and $(Say-Front (Front)) is in front" }
  Pick; $got = Came-Of $meant $other; Shot "$panel-other"
  # With neither a letter nor a card nobody knows where it went, and that is no pass.
  Check "$what does not go into another window that came in between" ($got.Ms -ge 0 -and $got.Other -eq 0) (Say-It $got)
  Check 'and a card says that nothing was typed' $got.Card (Say-It $got); End-Box $meant; End-Box $other; Away; Ask "hl.dsp.focus({ workspace = '1' })"

  # And one that comes right behind the pick. Mostly it has been typed by then, and either is right.
  $meant = New-Box; $other = New-Box; Go-To $meant; Opens $panel; Pick; $null = Until 5 { (Front).Process -ne $shell.Id }; Ask-For $other; $got = Came-Of $meant $other; Shot "$panel-behind"
  Check "$what is where it was meant or nowhere when another window comes right behind the pick" ($got.Ms -ge 0 -and $got.Other -eq 0 -and ($got.Meant -gt 0) -ne $got.Card) (Say-It $got); End-Box $meant; End-Box $other; Away

  # The window he was in has gone meanwhile, and the next one has the keyboard when the panel closes.
  $other = New-Box; $meant = New-Box; Go-To $meant; Opens $panel; End-Box $meant; Pick; $got = Came-Of $meant $other; Shot "$panel-gone"
  Check "$what goes into no other window when the one he was in has gone" ($got.Ms -ge 0 -and $got.Other -eq 0) (Say-It $got); Check 'and a card says so then too' $got.Card (Say-It $got); End-Box $other; Away
}
Check 'the shell is still running' (Shell-Alive)
Check-Omarchy 'after'
