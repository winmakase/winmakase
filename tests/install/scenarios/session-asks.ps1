# What docs/PRIVACY.md says about the internet, in an installed Winmakase: whom its programs ask, and what they tell them. As it ships, and with the weather and the clipboard history off, for
# 20 s each: all they ever asked at a start, they asked in the first 15 (session-asks-1225-044012, -045436). The weather comes round every 15 minutes, which is longer than a turn. This sees
# names and what is asked, not real traffic, and not somebody who is asked by number.
# Red means: a program of ours asks a server that docs/PRIVACY.md doesn't name, or any at all with the weather off.
# Must have run: winmakase-session, winmakase-hypr, quickshell
. C:\kit\rig\session-tools.ps1
. C:\t\install\session.ps1
. C:\t\install\asked.ps1
try {
  Lay-Out; Open-Mine; Start-Asking "$data\home"; Prove-Lookups

  $began = Get-Date; Start-It 'as it ships'; Check-Up 'as it ships'; $r = Say-To 'weather'; $r2 = Say-To 'clipboard'; Note 'the weather and the clipboard history' "$($r.said.Trim()), $($r2.said.Trim())"; Wait-Awake 20; $a = @(Asked $began 'as-it-ships.tsv'); $all = @(Requests $began); $hers = Hers $a; Shot 'weather'
  Must 'the answers in here lead the shell to the end of its questions' (-not @($page | Where-Object { $_ -notin $all.name })) "answered: $(@($all.name | Sort-Object -Unique) -join ' ')"
  Check 'as it ships: they ask for the names on the page and no other' ("$hers" -eq "$page") "asked for: $hers"
  Say-Requests 'as it ships' $all; Say-Others 'meanwhile' $a; Note 'the rest of what each request says' (@($all | ForEach-Object more | Sort-Object -Unique) -join ' | ')

  End-It 'as it ships'
  $r = Say-To 'weather off'; $r2 = Say-To 'clipboard off'; Check 'both are off' ($r.code -eq 0 -and $r2.code -eq 0) "$($r.said) $($r2.said)"; $began = Get-Date; Start-It 'with both off'; Wait-Awake 20; $a = @(Asked $began 'both-off.tsv'); $hers = Hers $a
  Check 'with both off they ask nobody' (-not $hers -and -not (Requests $began)) "asked for: $hers"; Say-Others 'meanwhile, with both off' $a
  # Whom the world clock asks is Omarchy's own and changes with it alone. So it is asked on an Omarchy that this line has not seen: write its commit here once it was green.
  if ("$($Kit.omarchy)" -like 'd7fd1fb6*') { Note 'the world clock' "was asked on this Omarchy before (session-asks-1226-161534)" } else {
  $began = Get-Date; Run-It 'omarchy-shell shell summon omarchy.elsewhen'; Wait-Awake 10; Shot 'world-clock-both-off'; $a = @(Asked $began 'world-clock-both-off.tsv'); $hers = Hers $a; Check 'then the world clock asks for its cities, and for nobody else' ($hers -and -not @($hers | Where-Object { $_ -notin $clock })) "asked for: $hers"; Say-Requests 'with the world clock open and both off' (Requests $began) }
  End-It 'at the end'
} finally { Stop-Asking; Clean-Up }
