# Windows' own notification banners, hidden while Winmakase runs. It is done with Windows' Do Not Disturb, which outlives every program of ours.
# Wants a new Windows: dismissing Shut Down Windows in an earlier test can silence banners even without Winmakase.
# Red means: somebody sees each notification twice, or the first one after a start not at all, or somebody whose session has ended, by whatever way, sees none at all any more, or somebody who set Do Not Disturb by hand finds it changed.
# Must have run: winmakase-session, winmakase-hypr, quickshell
. C:\kit\rig\session-tools.ps1
. C:\t\install\session.ps1
. C:\t\install\banners.ps1
$off = 'Unrestricted'; $ours = 'AlarmsOnly'; $theirs = 'PriorityOnly'
function Hides([string]$When, [double]$Within = 20) { $ms = Until $Within { [Quiet]::Is() -eq $ours }; Check "the banners are away $When" ($ms -ge 0) "after $ms ms, Do Not Disturb $([Quiet]::Is())" }
function Is-Off([string]$When) { Check "Do Not Disturb is off again $When" ([Quiet]::Is() -eq $off) ([Quiet]::Is()) }
try {
  Lay-Out; Open-Mine; $null = [Quiet]::Set($off); Must 'set-up: Windows is not in Do Not Disturb' ([Quiet]::EndMoment() -eq $off) ([Quiet]::Is())

  # As it ships: a home in which nobody has said a word about it, at its first start, the slowest. The shell reads Windows' list some time after it answers.
  # Red here: what comes in that time is seen by nobody, as no banner shows it and no card.
  Case 'the first ones after a start' {
    foreach ($i in 1..3) {
      $history.Clear($sender); $null = In-Background 'start'; $r = Send-From-Then-On; Check "with nothing chosen the banners go, and every notice from that moment on has its card, start $i" $r.All $r.Said
      $ms = Until 60 { (Phase) -eq 'running' }; Check "it is up, start $i" ($ms -ge 0) (Phase); End-It "after the first notices, start $i"
    }
  }

  $r = Say-To 'banners leave'; Check 'winmakase banners leave says what it does' ($r.code -eq 0 -and $r.said -match 'come beside') $r.said
  Case 'left alone' {
    Start-It 'with the banners left alone'; foreach ($i in 1..4) { $one = Send-One 'left alone'; Note "notice $i after the start" $one.Said; if ($one.Banner -and $one.Card) { break } }; Must 'set-up: Windows'' banner and our card both come' ($one.Banner -and $one.Card) $one.Said
    Check 'and Do Not Disturb is as the user has it' ([Quiet]::Is() -eq $off) ([Quiet]::Is()); End-It 'with the banners left alone'
  }
  $r = Say-To 'banners hide'; Check 'winmakase banners hide says what it does, and that programs may read notifications here' ($r.code -eq 0 -and $r.said -match 'Do Not Disturb' -and $r.said -notmatch 'Note:') $r.said
  # Red here: the switch does nothing, or our card goes with the banner, or it stays on with nothing of ours there.
  Case 'hidden' {
    Start-It 'with the banners hidden'; Hides 'once it runs'; $one = Send-One 'hidden'; Check 'only our card comes' ($one.Card -and -not $one.Banner) $one.Said; $r = Say-To 'status'; Check 'and status says so' ($r.said -match "notification banners: away") $r.said
    $said = @(Logged 'notification banners').Count; $id = (Rec).shell.id; Stop-Process -Id $id -Force; $ms = Until 5 { [Quiet]::Is() -eq $off }; Check 'with our shell gone Windows shows them again' ($ms -ge 0) "after $ms ms, $([Quiet]::Is())"
    $r = Send-From-Then-On; Check 'and once they are away again every notice from that moment on has its card' $r.All $r.Said
    $null = Until 40 { Logged 'the bar and menu are back' }; Hides 'with the next shell'; $one = Send-One 'the next shell'; Check 'and again only our card comes' ($one.Card -and -not $one.Banner) "$($one.Said); the log has $(@(Logged 'notification banners').Count) lines of it, $said before"
    End-It 'with the banners hidden'; Is-Off 'after a stop'; $one = Send-One 'after a stop'; Check 'and Windows'' banner comes' $one.Banner $one.Said
  }

  # Red here: somebody whose Windows keeps notifications from programs loses both the banner and the card, or reads in status that the log says why, and it does not (it had no line of it in session-banners-1227-002753).
  Case 'programs may not read them' {
    # Windows' own policy for it, by its documented name. The switches in its Settings, set in the registry, changed nothing for programs without a package (tmp-consent-1227-005158).
    $policy = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\AppPrivacy'
    try {
      if (-not (Test-Path $policy)) { $null = New-Item $policy -Force }; Set-ItemProperty $policy LetAppsAccessNotifications 2 -Type DWord; $ms = Until 10 { (May-Read) -eq 'Denied' }; Must 'set-up: Windows lets no program read notifications' ($ms -ge 0) (May-Read)
      Start-It 'with notifications kept from programs'; Check 'then Windows'' banners stay' ([Quiet]::Is() -eq $off) ([Quiet]::Is())
      $r = Say-To 'status'; $why = @(Logged 'notification banners stay for now: Windows lets no program'); Check 'status sends to the log for the reason, and it is there, once' ($r.said -match 'the log says why' -and $why.Count -eq 1) "$($why.Count) lines of it; status says $(($r.said -split "`n" -match 'notification banners') -join ' ')"
    } finally { Remove-ItemProperty $policy LetAppsAccessNotifications -ErrorAction SilentlyContinue }
    # Windows tells nobody of it: the shell looks every 30 s, and then says that its cards come.
    Hides 'once programs may read them' 45
    End-It 'after programs may read them'; Is-Off 'after that'
  }

  # Red here: after a crash of everything somebody gets no notification at all, today and after every restart of the PC.
  Case 'all of ours crash, and the next sign-in' {
    Start-It 'to crash'; Hides 'before the crash'; Kill-Ours; Must 'set-up: after the crash Windows is still in Do Not Disturb' ([Quiet]::Is() -eq $ours) ([Quiet]::Is())
    $line = (Get-ItemProperty $once -ErrorAction SilentlyContinue).WinmakaseBanners; Remove-ItemProperty $once WinmakaseBanners -ErrorAction SilentlyContinue; Check 'Windows has a line of ours for the next sign-in' ([bool]$line) "$line"; if ($line) { Run-Line $line }; $ms = Until 30 { [Quiet]::Is() -eq $off }; Check 'and that line turns it off' ($ms -ge 0) "after $ms ms, $([Quiet]::Is())"
    Say-To 'stop' | Out-Null; Check-Back 'after a crash and that line'
  }
  Case 'all of ours crash, and a stop' { Start-It 'to crash again'; Hides 'before the second crash'; Kill-Ours; Must 'set-up: it is on after the second crash' ([Quiet]::Is() -eq $ours) ([Quiet]::Is()); End-It 'after a crash'; Is-Off 'after a crash and a stop' }
  Case 'all of ours crash, and a start that no longer hides them' {
    Start-It 'to crash once more'; Hides 'before the third crash'; Kill-Ours; Must 'set-up: it is on after the third crash' ([Quiet]::Is() -eq $ours) ([Quiet]::Is()); $r = Say-To 'banners leave'; Start-It 'after a crash, with the banners left'; Is-Off 'after a crash and a start'; End-It 'with the banners left'; $r = Say-To 'banners hide'
  }
  # Red here: Windows once kept rubbish of our start, and whoever has it then has no Do Not Disturb of their own any more, and both our card and Windows' banner, after every start to come.
  Case 'Windows has kept rubbish' {
    Plant-Rubbish; Start-It 'with rubbish from before'; Hides 'although there was rubbish'; $n = @(Logged 'no setting of it').Count; Check 'and the log says so, once' ($n -eq 1) "$n lines"
    Plant-Rubbish; End-It 'with rubbish that came while it ran'; Is-Off 'after rubbish'; Check 'and Windows'' own record is whole' ((Quiet-Record) -eq $off) (Quiet-Record)
  }
  Case 'the keeper alone crashes' { Start-It 'to end the keeper'; Hides 'before the keeper ends'; Kill-Keeper | Out-Null; Come-Back 'after the keeper was ended'; Is-Off 'after the keeper was ended' }

  # Red here: we undo what somebody has set themselves.
  Case 'somebody sets it by hand' {
    Start-It 'to set it by hand'; Hides 'before somebody sets it'; $null = [Quiet]::Set($theirs); End-It 'after somebody set it'; Check 'what somebody set while it ran stays' ([Quiet]::Is() -eq $theirs) ([Quiet]::Is())
    Start-It 'with it set before'; Pause 12000 'the keeper has looked a second time'; Check 'what somebody set before stays while it runs' ([Quiet]::Is() -eq $theirs) ([Quiet]::Is()); End-It 'with it set before'; Check 'and after it' ([Quiet]::Is() -eq $theirs) ([Quiet]::Is()); $null = [Quiet]::Set($off)
  }
} finally { $null = [Quiet]::Set($off); $history.Clear($sender); Clean-Up }